use openapi_to_rust::{CodeGenerator, GeneratorConfig, SchemaAnalyzer};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Runtime enums the generator emits for every client. They do not follow the
/// spec, so `non_exhaustive_enums` leaves them alone.
const RUNTIME_ENUMS: [&str; 3] = ["HttpError", "ApiOpError", "StreamingError"];

fn spec() -> Value {
    json!({
        "openapi": "3.1.0",
        "info": { "title": "enum evolution", "version": "1" },
        "paths": { "/todos": { "get": {
            "operationId": "listTodos",
            "parameters": [{
                "name": "status",
                "in": "query",
                "schema": { "type": "string", "enum": ["open", "done"] }
            }],
            "responses": {
                "200": {
                    "description": "todos",
                    "content": { "application/json": { "schema": {
                        "type": "array",
                        "items": { "$ref": "#/components/schemas/Todo" }
                    } } }
                },
                "404": {
                    "description": "missing",
                    "content": { "application/json": { "schema": {
                        "$ref": "#/components/schemas/Problem"
                    } } }
                }
            }
        } } },
        "components": { "schemas": {
            "Todo": {
                "type": "object",
                "required": ["state"],
                "properties": { "state": { "$ref": "#/components/schemas/TodoState" } }
            },
            "TodoState": { "type": "string", "enum": ["open", "done"] },
            "Problem": {
                "type": "object",
                "properties": { "detail": { "type": "string" } }
            }
        } }
    })
}

/// Records whether each spec-derived enum in `sources` is non-exhaustive.
fn enum_attrs<'a>(sources: impl IntoIterator<Item = &'a str>) -> BTreeMap<String, bool> {
    let mut enums = BTreeMap::new();
    for source in sources {
        for item in syn::parse_file(source).unwrap().items {
            if let syn::Item::Enum(item) = item {
                let name = item.ident.to_string();
                if RUNTIME_ENUMS.contains(&name.as_str()) {
                    continue;
                }
                let non_exhaustive = item
                    .attrs
                    .iter()
                    .any(|attr| attr.path().is_ident("non_exhaustive"));
                enums.insert(name, non_exhaustive);
            }
        }
    }
    enums
}

fn generated_enums(enabled: bool) -> BTreeMap<String, bool> {
    let mut analysis = SchemaAnalyzer::new(spec()).unwrap().analyze().unwrap();
    let generator = CodeGenerator::new(GeneratorConfig {
        enable_async_client: true,
        enable_sse_client: false,
        non_exhaustive_enums: enabled,
        ..Default::default()
    });
    let result = generator.generate_all(&mut analysis).unwrap();
    enum_attrs(result.files.iter().map(|file| file.content.as_str()))
}

const SPEC_ENUMS: [&str; 3] = ["TodoState", "ListTodosStatus", "ListTodosApiError"];

#[test]
fn option_covers_model_parameter_and_error_enums() {
    let enabled = generated_enums(true);
    for name in SPEC_ENUMS {
        assert_eq!(enabled.get(name), Some(&true), "{name} in {enabled:?}");
    }
    assert!(enabled.values().all(|&non_exhaustive| non_exhaustive));

    let disabled = generated_enums(false);
    assert_eq!(
        disabled.keys().collect::<Vec<_>>(),
        enabled.keys().collect::<Vec<_>>()
    );
    assert!(disabled.values().all(|&non_exhaustive| !non_exhaustive));
}
