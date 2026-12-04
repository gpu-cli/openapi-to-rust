use openapi_to_rust::analysis::SchemaType;
use openapi_to_rust::config::ConfigFile;
use openapi_to_rust::{CodeGenerator, GeneratorConfig, SchemaAnalyzer};
use serde_json::{Value, json};
use std::{fs, process::Command};

fn structural_fallback_spec() -> Value {
    json!({
        "openapi": "3.1.0",
        "info": { "title": "discriminator structural fallback", "version": "1" },
        "paths": {},
        "components": { "schemas": {
            "MappedPrimary": {
                "type": "object",
                "additionalProperties": false,
                "required": ["kind", "primary"],
                "properties": {
                    "kind": { "type": "string", "enum": ["mapped"] },
                    "primary": { "type": "string" }
                }
            },
            "TaglessFallback": {
                "type": "object",
                "additionalProperties": true,
                "required": ["fallback"],
                "properties": { "fallback": { "type": "string" } }
            },
            "MappedUnion": {
                "oneOf": [
                    { "$ref": "#/components/schemas/MappedPrimary" },
                    { "$ref": "#/components/schemas/TaglessFallback" }
                ],
                "discriminator": {
                    "propertyName": "kind",
                    "mapping": {
                        "mapped": "#/components/schemas/MappedPrimary"
                    }
                }
            },
            "OptionalTagged": {
                "type": "object",
                "additionalProperties": false,
                "required": ["track"],
                "properties": {
                    "kind": { "type": "string", "enum": ["track"] },
                    "track": { "type": "string" }
                }
            },
            "RequiredTagged": {
                "type": "object",
                "additionalProperties": false,
                "required": ["kind", "episode"],
                "properties": {
                    "kind": { "type": "string", "enum": ["episode"] },
                    "episode": { "type": "string" }
                }
            },
            "OptionalTagUnion": {
                "oneOf": [
                    { "$ref": "#/components/schemas/OptionalTagged" },
                    { "$ref": "#/components/schemas/RequiredTagged" }
                ],
                "discriminator": { "propertyName": "kind" }
            },
            "TaglessOnly": {
                "type": "object",
                "additionalProperties": false,
                "required": ["raw"],
                "properties": { "raw": { "type": "string" } }
            },
            "TaglessUnion": {
                "oneOf": [
                    { "$ref": "#/components/schemas/TaglessOnly" },
                    { "$ref": "#/components/schemas/RequiredTagged" }
                ],
                "discriminator": { "propertyName": "kind" }
            },
            "TaglessTwin": {
                "type": "object",
                "additionalProperties": false,
                "required": ["raw"],
                "properties": { "raw": { "type": "string" } }
            },
            "AmbiguousTaglessUnion": {
                "oneOf": [
                    { "$ref": "#/components/schemas/TaglessOnly" },
                    { "$ref": "#/components/schemas/TaglessTwin" }
                ],
                "discriminator": { "propertyName": "kind" }
            },
            "AmbiguousTaglessAnyUnion": {
                "anyOf": [
                    { "$ref": "#/components/schemas/TaglessOnly" },
                    { "$ref": "#/components/schemas/TaglessTwin" }
                ],
                "discriminator": { "propertyName": "kind" }
            },
            "OptionalRed": {
                "type": "object",
                "additionalProperties": false,
                "required": ["red"],
                "properties": {
                    "kind": { "type": "string", "const": "red" },
                    "red": { "type": "string" }
                }
            },
            "OptionalBlue": {
                "type": "object",
                "additionalProperties": false,
                "required": ["blue"],
                "properties": {
                    "kind": { "type": "string", "const": "blue" },
                    "blue": { "type": "string" }
                }
            },
            "OptionalPaint": {
                "anyOf": [
                    { "$ref": "#/components/schemas/OptionalRed" },
                    { "$ref": "#/components/schemas/OptionalBlue" }
                ],
                "discriminator": { "propertyName": "kind" }
            },
            "PaintWrapper": {
                "type": "object",
                "additionalProperties": false,
                "required": ["paint"],
                "properties": {
                    "paint": { "$ref": "#/components/schemas/OptionalPaint" }
                }
            },
            "OtherWrapper": {
                "type": "object",
                "additionalProperties": false,
                "required": ["other"],
                "properties": { "other": { "type": "string" } }
            },
            "CanonicalizingAnyUnion": {
                "anyOf": [
                    { "$ref": "#/components/schemas/PaintWrapper" },
                    { "$ref": "#/components/schemas/OtherWrapper" }
                ]
            },
            "NumberWrapper": {
                "type": "object",
                "additionalProperties": false,
                "required": ["ttl"],
                "properties": { "ttl": { "type": "number" } }
            },
            "NumericAnyUnion": {
                "anyOf": [
                    { "$ref": "#/components/schemas/NumberWrapper" },
                    { "$ref": "#/components/schemas/OtherWrapper" }
                ]
            }
        } }
    })
}

#[test]
fn analysis_marks_declared_and_required_discriminator_fields() {
    let analysis = SchemaAnalyzer::new(structural_fallback_spec())
        .expect("spec should parse")
        .analyze()
        .expect("spec should analyze");
    let SchemaType::DiscriminatedUnion { variants, .. } =
        &analysis.schemas["OptionalTagUnion"].schema_type
    else {
        panic!("OptionalTagUnion should be discriminated");
    };
    assert!(variants[0].discriminator_field_declared);
    assert!(!variants[0].discriminator_field_required);
    assert!(variants[1].discriminator_field_declared);
    assert!(variants[1].discriminator_field_required);

    let SchemaType::DiscriminatedUnion { variants, .. } =
        &analysis.schemas["TaglessUnion"].schema_type
    else {
        panic!("TaglessUnion should be discriminated");
    };
    assert!(!variants[0].discriminator_field_declared);
    assert!(!variants[0].discriminator_field_required);

    let SchemaType::DiscriminatedUnion { exclusive, .. } =
        &analysis.schemas["AmbiguousTaglessAnyUnion"].schema_type
    else {
        panic!("AmbiguousTaglessAnyUnion should be discriminated");
    };
    assert!(!exclusive);
}

#[test]
fn generated_discriminator_dispatch_uses_unique_structural_fallbacks() {
    let mut analysis = SchemaAnalyzer::new(structural_fallback_spec())
        .expect("spec should parse")
        .analyze()
        .expect("spec should analyze");
    let mut generated = CodeGenerator::new(GeneratorConfig::default())
        .generate(&mut analysis)
        .expect("spec should generate");
    generated.push_str(
        r#"
#[cfg(test)]
mod structural_fallback_runtime {
    use super::{
        AmbiguousTaglessAnyUnion, AmbiguousTaglessUnion, CanonicalizingAnyUnion, MappedUnion,
        NumericAnyUnion, OptionalTagUnion, TaglessUnion,
    };

    #[test]
    fn mapped_fast_path_and_unique_fallback_both_round_trip() {
        let direct = serde_json::json!({"kind": "mapped", "primary": "p"});
        let hydrated: MappedUnion = serde_json::from_value(direct.clone()).unwrap();
        assert_eq!(serde_json::to_value(hydrated).unwrap(), direct);

        let fallback = serde_json::json!({"kind": "mapped", "fallback": "f"});
        let hydrated: MappedUnion = serde_json::from_value(fallback.clone()).unwrap();
        assert_eq!(serde_json::to_value(hydrated).unwrap(), fallback);
    }

    #[test]
    fn missing_tags_only_try_branches_that_do_not_require_them() {
        let optional = serde_json::json!({"track": "t"});
        let hydrated: OptionalTagUnion = serde_json::from_value(optional).unwrap();
        assert_eq!(
            serde_json::to_value(hydrated).unwrap(),
            serde_json::json!({"kind": "track", "track": "t"})
        );

        let tagless = serde_json::json!({"raw": "wire"});
        let hydrated: TaglessUnion = serde_json::from_value(tagless.clone()).unwrap();
        assert_eq!(serde_json::to_value(hydrated).unwrap(), tagless);

        let ambiguous_any = serde_json::json!({"raw": "matches-both"});
        let hydrated: AmbiguousTaglessAnyUnion =
            serde_json::from_value(ambiguous_any.clone()).unwrap();
        assert_eq!(serde_json::to_value(hydrated).unwrap(), ambiguous_any);
    }

    #[test]
    fn object_anyof_preserves_input_while_allowing_nested_canonical_tags() {
        let input = serde_json::json!({"paint": {"red": "warm"}});
        let hydrated: CanonicalizingAnyUnion = serde_json::from_value(input).unwrap();
        let canonical = serde_json::to_value(hydrated).unwrap();
        assert_eq!(canonical, serde_json::json!({
            "paint": {"kind": "red", "red": "warm"}
        }));

        let hydrated_again: CanonicalizingAnyUnion =
            serde_json::from_value(canonical.clone()).unwrap();
        assert_eq!(serde_json::to_value(hydrated_again).unwrap(), canonical);
    }

    #[test]
    fn object_anyof_treats_integer_and_float_number_encodings_as_equal() {
        let input = serde_json::json!({"ttl": 1});
        let hydrated: NumericAnyUnion = serde_json::from_value(input).unwrap();
        let canonical = serde_json::to_value(hydrated).unwrap();
        assert_eq!(canonical, serde_json::json!({"ttl": 1.0}));

        let hydrated_again: NumericAnyUnion =
            serde_json::from_value(canonical.clone()).unwrap();
        assert_eq!(serde_json::to_value(hydrated_again).unwrap(), canonical);
    }

    #[test]
    fn unknown_non_string_ambiguous_and_no_match_inputs_are_errors() {
        assert!(serde_json::from_value::<MappedUnion>(serde_json::json!({
            "kind": "unknown", "fallback": "f"
        })).unwrap_err().to_string().contains("unknown discriminator"));
        assert!(serde_json::from_value::<MappedUnion>(serde_json::json!({
            "kind": 7, "fallback": "f"
        })).unwrap_err().to_string().contains("non-string discriminator"));
        assert!(serde_json::from_value::<AmbiguousTaglessUnion>(serde_json::json!({
            "raw": "matches-both"
        })).unwrap_err().to_string().contains("structurally matched both"));
        assert!(serde_json::from_value::<TaglessUnion>(serde_json::json!({
            "unrelated": true
        })).unwrap_err().to_string().contains("no tagless branch matched"));
    }
}
"#,
    );

    run_generated_tests("discriminator-structural-fallback-smoke", &generated);
}

#[test]
fn extensible_discriminated_unions_preserve_only_unknown_string_tags() {
    let mut spec = structural_fallback_spec();
    let schemas = spec["components"]["schemas"].as_object_mut().unwrap();
    schemas.insert("Unknown".into(), schemas["MappedPrimary"].clone());
    let mut secondary = schemas["MappedPrimary"].clone();
    secondary["required"] = json!(["kind", "secondary"]);
    secondary["properties"] = json!({
        "kind": { "type": "string", "const": "mapped" },
        "secondary": { "type": "string" }
    });
    schemas.insert("MappedSecondary".into(), secondary);
    let mut shared = schemas["MappedUnion"].clone();
    shared["oneOf"][1]["$ref"] = json!("#/components/schemas/MappedSecondary");
    schemas.insert("SharedTagUnion".into(), shared);
    let mut output = schemas["MappedUnion"].clone();
    output["oneOf"][0]["$ref"] = json!("#/components/schemas/Unknown");
    output["discriminator"]["mapping"]["mapped"] = json!("#/components/schemas/Unknown");
    schemas.insert(
        "TaskResult".into(),
        json!({
            "type": "object",
            "required": ["output"],
            "properties": { "output": output }
        }),
    );

    let config = r#"
[generator]
spec_path = "openapi.json"
output_dir = "src/generated"
module_name = "api"
extensible_unions = true

[features]

[extensible_unions]
MappedUnion = false
"#;
    let config: ConfigFile = toml::from_str(config).unwrap();
    let serialized = toml::to_string(&config).unwrap();
    let config: ConfigFile = toml::from_str(&serialized).unwrap();
    let generate = |config| {
        let mut analysis = SchemaAnalyzer::new(spec.clone())
            .unwrap()
            .analyze()
            .unwrap();
        CodeGenerator::new(config).generate(&mut analysis).unwrap()
    };
    let mut config = config.into_generator_config();
    let mut generated = generate(config.clone());
    config.extensible_unions = false;
    config
        .extensible_union_overrides
        .insert("TaskResultOutput".into(), true);
    let selective = generate(config);
    assert!(selective.contains("Unknown2(serde_json::Value)"));
    assert!(!selective.contains("Unknown(serde_json::Value)"));
    generated.push_str(
        r#"
#[test]
fn extensible_union_runtime() {
    let wire = serde_json::json!({
        "output": {"kind": "file", "url": "https://example.com/a.pdf", "extra": [null, 42]}
    });
    let result: TaskResult = serde_json::from_value(wire.clone()).unwrap();
    assert!(matches!(&result.output, TaskResultOutput::Unknown2(raw) if raw == &wire["output"]));
    assert_eq!(serde_json::to_value(result).unwrap(), wire);

    let known = serde_json::json!({"kind": "mapped", "primary": "p"});
    let result: TaskResultOutput = serde_json::from_value(known.clone()).unwrap();
    assert!(matches!(&result, TaskResultOutput::Unknown(_)));
    assert_eq!(serde_json::to_value(result).unwrap(), known);

    // The tagless branch accepts this shape, but "mapped" identifies the primary branch.
    assert!(serde_json::from_value::<TaskResultOutput>(serde_json::json!({
        "kind": "mapped", "fallback": "f"
    })).is_err());
    let tagless = serde_json::json!({"fallback": "f"});
    let result: TaskResultOutput = serde_json::from_value(tagless.clone()).unwrap();
    assert!(matches!(result, TaskResultOutput::TaglessFallback(_)));
    assert_eq!(serde_json::to_value(result).unwrap(), tagless);

    for invalid in [
        serde_json::json!({"kind": 7, "fallback": "f"}),
        serde_json::json!({"unrelated": true}),
    ] {
        assert!(serde_json::from_value::<TaskResultOutput>(invalid).is_err());
    }
    let future = serde_json::json!({"kind": "future"});
    assert!(serde_json::from_value::<OptionalTagUnion>(future.clone()).is_ok());
    assert!(serde_json::from_value::<MappedUnion>(future.clone()).is_err());
    assert!(serde_json::from_value::<CanonicalizingAnyUnion>(future).is_err());

    let shared = serde_json::json!({"kind": "mapped", "secondary": "s"});
    let result: SharedTagUnion = serde_json::from_value(shared.clone()).unwrap();
    assert!(matches!(result, SharedTagUnion::MappedSecondary(_)));
    assert_eq!(serde_json::to_value(result).unwrap(), shared);
}
"#,
    );
    run_generated_tests("extensible-discriminated-unions-smoke", &generated);
}

#[test]
fn enum_evolution_options_preserve_singleton_tags_and_known_string_values() {
    let spec = json!({
        "openapi": "3.1.0",
        "info": { "title": "enum evolution", "version": "1" },
        "paths": {},
        "components": { "schemas": {
            "Status": {
                "type": "string",
                "enum": ["custom", "queued", "running", "Running"],
                "default": "queued"
            },
            "closed_status": { "type": "string", "enum": ["queued", "running"] },
            "OtherTag": { "type": "string", "const": "other" },
            "OpenStatus": { "anyOf": [{ "const": "ready" }, { "type": "string" }] },
            "TextSchema": {
                "type": "object",
                "properties": { "type": { "type": "string", "enum": ["text"] } }
            },
            "AutoSchema": {
                "type": "object",
                "properties": { "type": { "type": "string", "enum": ["auto"] } }
            },
            "OutputSchema": {
                "anyOf": [
                    { "$ref": "#/components/schemas/TextSchema" },
                    { "$ref": "#/components/schemas/AutoSchema" },
                    { "type": "string" }
                ]
            },
            "ExclusiveOutput": {
                "oneOf": [
                    { "$ref": "#/components/schemas/TextSchema" },
                    { "type": "integer" }
                ]
            },
            "TaggedPrimary": {
                "type": "object",
                "required": ["kind"],
                "properties": { "kind": { "type": "string", "const": "primary" } }
            },
            "TaggedSecondary": {
                "type": "object",
                "required": ["kind"],
                "properties": { "kind": { "type": "string", "const": "secondary" } }
            },
            "TaggedOutput": {
                "oneOf": [
                    { "$ref": "#/components/schemas/TaggedPrimary" },
                    { "$ref": "#/components/schemas/TaggedSecondary" }
                ],
                "discriminator": { "propertyName": "kind", "mapping": {
                    "primary": "#/components/schemas/TaggedPrimary",
                    "secondary": "#/components/schemas/TaggedSecondary"
                } }
            }
        } }
    });
    let base = r#"[generator]
spec_path = "openapi.json"
output_dir = "src/generated"
module_name = "api"
"#;
    let generate = |config: &str| {
        let config: ConfigFile = toml::from_str(config).unwrap();
        let config: ConfigFile = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
        let mut analysis = SchemaAnalyzer::new(spec.clone())
            .unwrap()
            .analyze()
            .unwrap();
        CodeGenerator::new(config.into_generator_config())
            .generate(&mut analysis)
            .unwrap()
    };
    let baseline = generate(&format!("{base}[features]"));
    assert!(!baseline.contains("#[non_exhaustive]"));
    assert!(baseline.contains("#[serde(rename = \"custom\")]\n    Custom,"));
    let mut generated = generate(&format!(
        "{base}non_exhaustive_enums = true\nextensible_enums = true\n\
         [features]\n[extensible_enums]\nClosedStatus = false\nOtherTag = true\nOpenStatus = false"
    ));

    let file = syn::parse_file(&generated).unwrap();
    for item in file.items {
        match item {
            syn::Item::Enum(item) => assert!(
                item.attrs
                    .iter()
                    .any(|attr| attr.path().is_ident("non_exhaustive")),
                "{} is exhaustive",
                item.ident
            ),
            syn::Item::Struct(item) => assert!(
                !item
                    .attrs
                    .iter()
                    .any(|attr| attr.path().is_ident("non_exhaustive")),
                "{} is non-exhaustive",
                item.ident
            ),
            _ => {}
        }
    }
    assert!(generated.contains("pub enum TaggedOutput"));
    assert!(generated.contains("pub enum ExclusiveOutput"));
    generated.push_str(
        r#"
/// ```compile_fail
/// use enum_evolution_smoke::ClosedStatus;
/// fn is_queued(status: ClosedStatus) -> bool {
///     match status {
///         ClosedStatus::Queued => true,
///         ClosedStatus::Running => false,
///     }
/// }
/// ```
///
/// ```
/// use enum_evolution_smoke::ClosedStatus;
/// fn is_queued(status: ClosedStatus) -> bool {
///     match status {
///         ClosedStatus::Queued => true,
///         _ => false,
///     }
/// }
/// assert!(is_queued(ClosedStatus::Queued));
/// ```
pub struct DownstreamMatch;

#[test]
fn string_values_and_union_tags_round_trip() {
    use serde_json::{from_value, json, to_value};

    let wire = json!({"type": "auto"});
    let output: OutputSchema = from_value(wire.clone()).unwrap();
    assert!(matches!(output, OutputSchema::Auto(_)));
    assert_eq!(to_value(output).unwrap(), wire);
    assert!(from_value::<OutputSchema>(json!({"type": "unexpected"})).is_err());
    assert!(from_value::<TaggedPrimary>(json!({"kind": "unexpected"})).is_err());
    assert!(from_value::<ClosedStatus>(json!("paused")).is_err());

    assert_eq!(Status::default(), Status::Queued);
    for (wire, variant) in [
        ("custom", Status::Custom2),
        ("running", Status::Running),
        ("Running", Status::Running2),
        ("paused", Status::Custom("paused".into())),
    ] {
        assert_eq!(from_value::<Status>(json!(wire)).unwrap(), variant);
        assert_eq!(to_value(variant).unwrap(), json!(wire));
    }
    assert_eq!(from_value::<OtherTag>(json!("new")).unwrap(), OtherTag::Custom("new".into()));
    assert_eq!(from_value::<OpenStatus>(json!("new")).unwrap(), OpenStatus::Custom("new".into()));
}
"#,
    );
    run_generated_tests("enum-evolution-smoke", &generated);
}

fn run_generated_tests(name: &str, generated: &str) {
    let temp = tempfile::TempDir::new().expect("temporary scratch crate");
    fs::write(
        temp.path().join("Cargo.toml"),
        format!(
            r#"[package]
name = "{name}"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
"#
        ),
    )
    .expect("write scratch manifest");
    fs::create_dir(temp.path().join("src")).expect("create scratch source");
    fs::write(temp.path().join("src/lib.rs"), generated).expect("write generated source");

    let output = Command::new("cargo")
        .args(["test", "--quiet", "--offline"])
        .current_dir(temp.path())
        .env(
            "CARGO_TARGET_DIR",
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("target")
                .join(name),
        )
        .output()
        .expect("run generated structural fallback test");
    assert!(
        output.status.success(),
        "generated discriminator fallback failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
