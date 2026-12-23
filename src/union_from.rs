//! Opt-in `From` implementations for generated union enums.
//!
//! Works on the finished `types.rs` syntax tree rather than on the analysis, so
//! aliases are resolved exactly as they were emitted.

use quote::{ToTokens, quote};
use std::collections::{BTreeMap, BTreeSet};
use syn::{Fields, GenericArgument, Item, PathArguments, Type};

/// Append `impl From<Payload> for Union` after each enum named in `unions`.
/// `tagged` names the discriminated unions, whose only untyped payload is the
/// `extensible_unions` fallback.
pub(crate) fn add_union_from_impls(
    file: &mut syn::File,
    unions: &BTreeSet<String>,
    tagged: &BTreeSet<String>,
) {
    let aliases: BTreeMap<String, Type> = file
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Type(alias) if alias.generics.params.is_empty() => {
                Some((alias.ident.to_string(), (*alias.ty).clone()))
            }
            _ => None,
        })
        .collect();

    let mut items = Vec::with_capacity(file.items.len());
    for item in std::mem::take(&mut file.items) {
        let impls = match &item {
            Item::Enum(union) if unions.contains(&union.ident.to_string()) => {
                from_impls(union, tagged.contains(&union.ident.to_string()), &aliases)
            }
            _ => Vec::new(),
        };
        items.push(item);
        items.extend(impls);
    }
    file.items = items;
}

fn from_impls(union: &syn::ItemEnum, tagged: bool, aliases: &BTreeMap<String, Type>) -> Vec<Item> {
    let name = &union.ident;
    let mut payloads = Vec::new();
    for variant in &union.variants {
        let Fields::Unnamed(fields) = &variant.fields else {
            return Vec::new();
        };
        let (Some(field), 1) = (fields.unnamed.first(), fields.unnamed.len()) else {
            return Vec::new();
        };
        let boxed = generic_argument(&field.ty, "Box");
        let payload = boxed.unwrap_or(&field.ty).clone();
        let resolved = type_key(&payload, aliases);
        payloads.push((&variant.ident, payload, boxed.is_some(), resolved));
    }

    let mut occurrences: BTreeMap<&str, usize> = BTreeMap::new();
    for (.., resolved) in &payloads {
        *occurrences.entry(resolved).or_default() += 1;
    }

    let own_name = name.to_string();
    let mut impls = Vec::new();
    for (variant, payload, boxed, resolved) in &payloads {
        let is_fallback = tagged && payload.to_token_stream().to_string() == VALUE;
        // A type two variants hold is ambiguous, and `From<Self>` conflicts with
        // the blanket `impl From<T> for T`.
        if occurrences[resolved.as_str()] > 1 || *resolved == own_name || is_fallback {
            continue;
        }
        let value = if *boxed {
            quote! { Box::new(value) }
        } else {
            quote! { value }
        };
        impls.push(syn::parse_quote! {
            impl From<#payload> for #name {
                fn from(value: #payload) -> Self {
                    Self::#variant(#value)
                }
            }
        });
        if resolved == "String" && !*boxed {
            impls.push(syn::parse_quote! {
                impl From<&str> for #name {
                    fn from(value: &str) -> Self {
                        Self::#variant(value.to_owned())
                    }
                }
            });
        }
    }
    impls
}

const VALUE: &str = "serde_json :: Value";

/// The type's spelling with every generated alias expanded.
fn type_key(ty: &Type, aliases: &BTreeMap<String, Type>) -> String {
    let mut ty = ty.clone();
    // Alias chains are finite; the bound only guards a malformed cycle.
    expand(&mut ty, aliases, 32);
    ty.to_token_stream().to_string()
}

fn expand(ty: &mut Type, aliases: &BTreeMap<String, Type>, depth: usize) {
    if depth == 0 {
        return;
    }
    if let Type::Path(path) = &*ty
        && let Some(ident) = path.path.get_ident()
        && let Some(target) = aliases.get(&ident.to_string())
    {
        *ty = target.clone();
        return expand(ty, aliases, depth - 1);
    }
    match ty {
        Type::Path(path) => {
            for segment in &mut path.path.segments {
                if let PathArguments::AngleBracketed(arguments) = &mut segment.arguments {
                    for argument in &mut arguments.args {
                        if let GenericArgument::Type(inner) = argument {
                            expand(inner, aliases, depth - 1);
                        }
                    }
                }
            }
        }
        Type::Tuple(tuple) => {
            for inner in &mut tuple.elems {
                expand(inner, aliases, depth - 1);
            }
        }
        Type::Array(array) => expand(&mut array.elem, aliases, depth - 1),
        _ => {}
    }
}

fn generic_argument<'a>(ty: &'a Type, wrapper: &str) -> Option<&'a Type> {
    let Type::Path(path) = ty else { return None };
    let segment = path.path.segments.last()?;
    if segment.ident != wrapper {
        return None;
    }
    match &segment.arguments {
        PathArguments::AngleBracketed(arguments) => match arguments.args.first()? {
            GenericArgument::Type(inner) => Some(inner),
            _ => None,
        },
        _ => None,
    }
}
