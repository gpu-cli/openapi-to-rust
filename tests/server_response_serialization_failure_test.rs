use openapi_to_rust::config::{ServerSection, ServerValidationSection};
use openapi_to_rust::{CodeGenerator, GeneratorConfig, SchemaAnalyzer};
use serde_json::json;
use std::process::Command;

/// A JSON body that fails to serialize is a 500, not the declared status.
#[test]
fn unserializable_json_body_is_a_500_not_the_declared_status() {
    let spec = json!({
        "openapi": "3.1.0",
        "info": { "title": "serialization failure", "version": "1" },
        "paths": { "/shape": { "get": {
            "operationId": "getShape",
            "responses": {
                "200": { "description": "a shape", "content": {
                    "application/json": { "schema": { "$ref": "#/components/schemas/Shape" } }
                }},
                "default": { "description": "anything else", "content": {
                    "application/json": { "schema": { "$ref": "#/components/schemas/Shape" } }
                }}
            }
        }}},
        "components": { "schemas": {
            "Shape": {
                "oneOf": [
                    { "$ref": "#/components/schemas/Circle" },
                    { "$ref": "#/components/schemas/Square" }
                ],
                "discriminator": { "propertyName": "kind", "mapping": {
                    "circle": "#/components/schemas/Circle",
                    "square": "#/components/schemas/Square"
                }}
            },
            "Circle": { "type": "object", "required": ["kind", "radius"], "properties": {
                "kind": { "type": "string" }, "radius": { "type": "number" }
            }},
            "Square": { "type": "object", "required": ["kind", "side"], "properties": {
                "kind": { "type": "string" }, "side": { "type": "number" }
            }}
        }}
    });
    let temp = tempfile::TempDir::new().expect("temp crate");
    let output_dir = temp.path().join("src/generated");
    let config = GeneratorConfig {
        output_dir: output_dir.clone(),
        module_name: "serialization_failure".into(),
        enable_async_client: false,
        tracing_enabled: false,
        server: Some(ServerSection {
            framework: "axum".into(),
            raw_response_operations: vec![],
            operations: vec!["getShape".into()],
            prune_models: true,
            validation: ServerValidationSection::default(),
        }),
        ..Default::default()
    };
    let mut analysis = SchemaAnalyzer::new(spec).unwrap().analyze().unwrap();
    let generator = CodeGenerator::new(config);
    let result = generator.generate_all(&mut analysis).expect("generation");
    generator
        .write_files(&result)
        .expect("write generated files");

    let deps = std::fs::read_to_string(output_dir.join("REQUIRED_DEPS.toml")).unwrap();
    std::fs::write(
        temp.path().join("Cargo.toml"),
        format!(
            "[package]\nname = \"generated-serialization-failure\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n{deps}\n[dev-dependencies]\ntokio = {{ version = \"1\", features = [\"macros\", \"rt\"] }}\ntower = {{ version = \"0.5\", features = [\"util\"] }}\n"
        ),
    )
    .unwrap();
    std::fs::write(
        temp.path().join("src/lib.rs"),
        r##"pub mod generated;

#[cfg(test)]
mod tests {
    use super::generated::*;
    use axum::http::{Request, StatusCode};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[derive(Clone)]
    struct Api {
        kind: &'static str,
        runtime_status: bool,
    }

    #[async_trait::async_trait]
    impl ServerApi for Api {
        async fn get_shape(&self) -> GetShapeResponse {
            let shape = Shape::Circle(Circle { kind: self.kind.into(), radius: 1.0 });
            if self.runtime_status {
                GetShapeResponse::Default(StatusCode::ACCEPTED, shape)
            } else {
                GetShapeResponse::Ok(shape)
            }
        }
    }

    async fn call(api: Api) -> (StatusCode, String) {
        let response = server_api_router(api)
            .oneshot(Request::get("/shape").body(axum::body::Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn serialization_failure_contract() {
        let (status, body) = call(Api { kind: "circle", runtime_status: false }).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, r#"{"kind":"circle","radius":1.0}"#);

        for runtime_status in [false, true] {
            let (status, body) = call(Api { kind: "triangle", runtime_status }).await;
            assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
            assert!(body.is_empty(), "serializer diagnostics leaked: {body}");
        }
    }
}
"##,
    )
    .unwrap();

    let output = Command::new("cargo")
        .args(["test", "--quiet"])
        .current_dir(temp.path())
        .env("CARGO_TARGET_DIR", temp.path().join("cargo-target"))
        .output()
        .expect("scratch cargo test");
    assert!(
        output.status.success(),
        "generated server mishandled a serialization failure:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
