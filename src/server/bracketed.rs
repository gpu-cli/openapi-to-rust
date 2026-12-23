//! Decodes `style=deepObject` pairs such as `items[0][price]=p_1` into JSON.
//!
//! This file is emitted into generated servers and also compiled here for unit
//! tests, so it must build in edition 2021 without this crate's other modules.

use ::serde_json::{Map, Number, Value};
use ::std::collections::BTreeMap;
use ::std::collections::btree_map::Entry;

/// Deeper keys are refused, which bounds recursion on hostile input.
const MAX_DEPTH: usize = 32;
/// Unions nested directly inside unions, which a cyclic schema could repeat.
const MAX_UNION_DEPTH: usize = 32;
/// Nested unions can retry the same input once per branch at every level, so
/// total work, including copied text, is capped in proportion to the request.
const BASE_STEPS: usize = 262_144;
const STEPS_PER_PAIR: usize = 64;
const BYTES_PER_STEP: usize = 64;

/// The pairs do not describe one unambiguous value.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Malformed;

type Decoded<T> = ::std::result::Result<T, Malformed>;

#[derive(Debug)]
enum Node {
    Leaf(String),
    /// Values sent as `key[]=value`.
    Appended(Vec<Node>),
    Branch(BTreeMap<String, Node>),
}

/// The field a wire key belongs to: `items` for `items[0][price]`.
pub(crate) fn field_name(key: &str) -> &str {
    key.split_once('[').map_or(key, |(name, _)| name)
}

/// Decodes every pair as one object described by `schema`.
pub(crate) fn decode_object(
    pairs: &[(String, String)],
    document: &Value,
    schema: &Value,
) -> Decoded<Value> {
    let fields = parse(pairs)?;
    Decoder::new(document, pairs).decode(&Node::Branch(fields), schema)
}

/// Decodes the pairs that belong to `name`, or `None` when there are none.
pub(crate) fn decode_field(
    pairs: &[(String, String)],
    name: &str,
    document: &Value,
    schema: &Value,
) -> Decoded<Option<Value>> {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .filter(|(key, _)| field_name(key) == name)
        .cloned()
        .collect();
    match parse(&pairs)?.get(name) {
        Some(node) => Decoder::new(document, &pairs)
            .decode(node, schema)
            .map(Some),
        None => Ok(None),
    }
}

fn parse(pairs: &[(String, String)]) -> Decoded<BTreeMap<String, Node>> {
    let mut fields = BTreeMap::new();
    for (key, value) in pairs {
        insert(&mut fields, field_name(key), &segments(key)?, value)?;
    }
    Ok(fields)
}

fn segments(key: &str) -> Decoded<Vec<&str>> {
    let name = field_name(key);
    let mut rest = &key[name.len()..];
    let mut segments = Vec::new();
    while !rest.is_empty() {
        let inner = rest.strip_prefix('[').ok_or(Malformed)?;
        let (segment, tail) = inner.split_once(']').ok_or(Malformed)?;
        // `[]` names no index, so nothing nested can be attached to it.
        if segment.contains('[') || (segment.is_empty() && !tail.is_empty()) {
            return Err(Malformed);
        }
        segments.push(segment);
        if segments.len() > MAX_DEPTH {
            return Err(Malformed);
        }
        rest = tail;
    }
    if name.is_empty() && !segments.is_empty() {
        return Err(Malformed);
    }
    Ok(segments)
}

fn insert(
    mut children: &mut BTreeMap<String, Node>,
    name: &str,
    segments: &[&str],
    value: &str,
) -> Decoded<()> {
    let mut key = name;
    for segment in segments {
        let entry = children.entry(key.to_string());
        if segment.is_empty() {
            return match entry.or_insert_with(|| Node::Appended(Vec::new())) {
                Node::Appended(values) => {
                    values.push(Node::Leaf(value.to_string()));
                    Ok(())
                }
                _ => Err(Malformed),
            };
        }
        children = match entry.or_insert_with(|| Node::Branch(BTreeMap::new())) {
            Node::Branch(children) => children,
            _ => return Err(Malformed),
        };
        key = segment;
    }
    match children.entry(key.to_string()) {
        Entry::Vacant(entry) => {
            entry.insert(Node::Leaf(value.to_string()));
            Ok(())
        }
        Entry::Occupied(_) => Err(Malformed),
    }
}

/// Every schema that applies to one value, with `$ref` and `allOf` followed.
#[derive(Clone, Default)]
struct Facets<'a> {
    schemas: Vec<&'a Map<String, Value>>,
    unions: Vec<&'a Vec<Value>>,
    union_depth: usize,
}

impl<'a> Facets<'a> {
    fn declared_types(&self) -> Option<Vec<&'a str>> {
        self.schemas
            .iter()
            .find_map(|schema| schema.get("type"))
            .map(|declared| match declared {
                Value::Array(types) => types.iter().filter_map(Value::as_str).collect(),
                other => other.as_str().into_iter().collect(),
            })
    }

    fn has_any(&self, keywords: &[&str]) -> bool {
        self.schemas
            .iter()
            .any(|schema| keywords.iter().any(|keyword| schema.contains_key(*keyword)))
    }

    fn is_array(&self) -> bool {
        match self.declared_types() {
            Some(types) => types.contains(&"array"),
            None => self.has_any(&["items", "prefixItems"]),
        }
    }

    fn is_object(&self) -> bool {
        match self.declared_types() {
            Some(types) => types.contains(&"object"),
            None => self.has_any(&["properties", "additionalProperties"]),
        }
    }

    fn is_unconstrained(&self) -> bool {
        self.declared_types().is_none() && !self.is_array() && !self.is_object()
    }

    fn allows(&self, value: &Value) -> bool {
        self.schemas.iter().all(|schema| {
            let listed = match schema.get("enum") {
                Some(Value::Array(values)) => values.contains(value),
                _ => true,
            };
            listed && schema.get("const").map_or(true, |only| only == value)
        })
    }

    fn has_required(&self, object: &Map<String, Value>) -> bool {
        self.schemas
            .iter()
            .filter_map(|schema| schema.get("required").and_then(Value::as_array))
            .flatten()
            .filter_map(Value::as_str)
            .all(|name| object.contains_key(name))
    }
}

/// `matches` is false when the schema cannot describe the value. Such a value
/// is still returned, so that validation can report what is wrong with it.
struct Coerced {
    value: Value,
    matches: bool,
    /// Keys that object schemas permit without naming them.
    undeclared_keys: usize,
}

struct Decoder<'a> {
    document: &'a Value,
    steps: usize,
}

impl<'a> Decoder<'a> {
    fn new(document: &'a Value, pairs: &[(String, String)]) -> Self {
        let bytes = pairs
            .iter()
            .fold(0_usize, |sum, (key, value)| sum + key.len() + value.len());
        Self {
            document,
            steps: BASE_STEPS
                .saturating_add(pairs.len().saturating_mul(STEPS_PER_PAIR))
                .saturating_add(bytes),
        }
    }

    fn decode(&mut self, node: &Node, schema: &'a Value) -> Decoded<Value> {
        let mut facets = Facets::default();
        self.expand(schema, &mut facets)?;
        Ok(self.coerce(node, facets)?.value)
    }

    fn spend(&mut self, copied_bytes: usize) -> Decoded<()> {
        let steps = 1 + copied_bytes / BYTES_PER_STEP;
        self.steps = self.steps.checked_sub(steps).ok_or(Malformed)?;
        Ok(())
    }

    fn expand(&mut self, schema: &'a Value, facets: &mut Facets<'a>) -> Decoded<()> {
        let document = self.document;
        let mut pending = vec![schema];
        while let Some(schema) = pending.pop() {
            self.spend(0)?;
            let Value::Object(schema) = schema else {
                continue;
            };
            let target = schema
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|reference| reference.split_once('#'))
                .and_then(|(_, pointer)| document.pointer(pointer));
            pending.extend(target);
            if let Some(Value::Array(members)) = schema.get("allOf") {
                pending.extend(members);
            }
            for keyword in ["anyOf", "oneOf"] {
                if let Some(Value::Array(branches)) = schema.get(keyword) {
                    facets.unions.push(branches);
                }
            }
            facets.schemas.push(schema);
        }
        Ok(())
    }

    fn coerce(&mut self, node: &Node, mut facets: Facets<'a>) -> Decoded<Coerced> {
        self.spend(match node {
            Node::Leaf(text) => text.len(),
            _ => 0,
        })?;
        if let Some(branches) = facets.unions.pop() {
            facets.union_depth += 1;
            if facets.union_depth > MAX_UNION_DEPTH {
                return Err(Malformed);
            }
            // Open objects accept any key, so the best match is the branch that
            // leaves the fewest keys unnamed, even when it comes later.
            let mut best: Option<Coerced> = None;
            let mut closest = None;
            for branch in branches {
                let mut facets = facets.clone();
                self.expand(branch, &mut facets)?;
                let coerced = self.coerce(node, facets)?;
                if !coerced.matches {
                    closest.get_or_insert(coerced);
                    continue;
                }
                if coerced.undeclared_keys == 0 {
                    return Ok(coerced);
                }
                if best
                    .as_ref()
                    .map_or(true, |best| coerced.undeclared_keys < best.undeclared_keys)
                {
                    best = Some(coerced);
                }
            }
            return Ok(best.or(closest).unwrap_or_else(|| Coerced {
                value: raw(node),
                matches: false,
                undeclared_keys: 0,
            }));
        }
        match node {
            Node::Leaf(text) => Ok(leaf(text, &facets)),
            Node::Appended(values) => self.appended(values, &facets),
            Node::Branch(children) => self.branch(children, &facets),
        }
    }

    fn appended(&mut self, values: &[Node], facets: &Facets<'a>) -> Decoded<Coerced> {
        // `key[]=` is how the generated client sends an empty array or object.
        let empty = matches!(values, [Node::Leaf(text)] if text.is_empty());
        if empty && facets.is_object() && !facets.is_array() {
            return Ok(Coerced {
                matches: facets.has_required(&Map::new()),
                value: Value::Object(Map::new()),
                undeclared_keys: 0,
            });
        }
        if empty {
            return Ok(Coerced {
                value: Value::Array(Vec::new()),
                matches: facets.is_array() || facets.is_unconstrained(),
                undeclared_keys: 0,
            });
        }
        self.array(values.iter(), facets)
    }

    fn branch(
        &mut self,
        children: &BTreeMap<String, Node>,
        facets: &Facets<'a>,
    ) -> Decoded<Coerced> {
        if facets.is_array() {
            let mut items = BTreeMap::new();
            for (key, child) in children {
                match key.parse::<usize>() {
                    // `0` and `00` would otherwise claim the same position.
                    Ok(index) if index.to_string() == *key => items.insert(index, child),
                    _ => break,
                };
            }
            if items.len() == children.len() {
                return self.array(items.into_values(), facets);
            }
        }
        self.object(children, facets)
    }

    fn array<'n>(
        &mut self,
        nodes: impl Iterator<Item = &'n Node>,
        facets: &Facets<'a>,
    ) -> Decoded<Coerced> {
        let mut matches = facets.is_array() || facets.is_unconstrained();
        let mut undeclared_keys = 0;
        let mut values = Vec::new();
        for (position, node) in nodes.enumerate() {
            let mut item = Facets::default();
            for schema in &facets.schemas {
                let positional = [schema.get("prefixItems"), schema.get("items")]
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_array)
                    .find_map(|schemas| schemas.get(position));
                if let Some(schema) = positional.or_else(|| schema.get("items")) {
                    self.expand(schema, &mut item)?;
                }
            }
            let coerced = self.coerce(node, item)?;
            matches &= coerced.matches;
            undeclared_keys += coerced.undeclared_keys;
            values.push(coerced.value);
        }
        Ok(Coerced {
            value: Value::Array(values),
            matches,
            undeclared_keys,
        })
    }

    fn object(
        &mut self,
        children: &BTreeMap<String, Node>,
        facets: &Facets<'a>,
    ) -> Decoded<Coerced> {
        let mut matches = facets.is_object() || facets.is_unconstrained();
        let mut undeclared_keys = 0;
        let mut object = Map::new();
        for (name, node) in children {
            self.spend(name.len())?;
            let mut property = Facets::default();
            let mut is_declared = false;
            for schema in &facets.schemas {
                let declared = schema
                    .get("properties")
                    .and_then(|properties| properties.get(name))
                    .or_else(|| schema.get("additionalProperties"));
                is_declared |= matches!(declared, Some(Value::Object(_)));
                match declared {
                    Some(Value::Bool(false)) => matches = false,
                    Some(schema) => self.expand(schema, &mut property)?,
                    None => {}
                }
            }
            let coerced = self.coerce(node, property)?;
            matches &= coerced.matches;
            undeclared_keys += coerced.undeclared_keys + usize::from(!is_declared);
            object.insert(name.clone(), coerced.value);
        }
        matches &= facets.has_required(&object);
        Ok(Coerced {
            value: Value::Object(object),
            matches,
            undeclared_keys,
        })
    }
}

fn leaf(text: &str, facets: &Facets<'_>) -> Coerced {
    let kinds = match facets.declared_types() {
        Some(types) => types,
        None if facets.is_unconstrained() => vec!["string", "integer", "number", "boolean"],
        None => Vec::new(),
    };
    let mut closest = None;
    for kind in kinds {
        let Some(value) = scalar(text, kind) else {
            continue;
        };
        if facets.allows(&value) {
            return Coerced {
                value,
                matches: true,
                undeclared_keys: 0,
            };
        }
        closest.get_or_insert(value);
    }
    Coerced {
        value: closest.unwrap_or_else(|| Value::String(text.to_string())),
        matches: false,
        undeclared_keys: 0,
    }
}

fn scalar(text: &str, kind: &str) -> Option<Value> {
    match kind {
        "string" => Some(Value::String(text.to_string())),
        "integer" => number(text)
            .filter(|number| number.is_i64() || number.is_u64())
            .map(Value::Number),
        "number" => number(text).map(Value::Number),
        "boolean" => text.parse().ok().map(Value::Bool),
        _ => None,
    }
}

fn number(text: &str) -> Option<Number> {
    // The JSON parser would also accept surrounding whitespace.
    if text.bytes().any(|byte| byte.is_ascii_whitespace()) {
        return None;
    }
    ::serde_json::from_str(text).ok()
}

fn raw(node: &Node) -> Value {
    match node {
        Node::Leaf(text) => Value::String(text.clone()),
        Node::Appended(values) => values.iter().map(raw).collect(),
        Node::Branch(children) => Value::Object(
            children
                .iter()
                .map(|(name, child)| (name.clone(), raw(child)))
                .collect(),
        ),
    }
}
