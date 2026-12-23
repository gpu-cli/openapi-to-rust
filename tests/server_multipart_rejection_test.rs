use openapi_to_rust::config::{ServerSection, ServerValidationSection};
use openapi_to_rust::{CodeGenerator, GeneratorConfig, SchemaAnalyzer};
use serde_json::json;
use std::process::Command;

fn generate(validation_enabled: bool) -> tempfile::TempDir {
    let spec = json!({
        "openapi": "3.1.0",
        "info": { "title": "multipart rejections", "version": "1" },
        "paths": { "/upload": { "post": {
            "operationId": "uploadFile",
            "requestBody": { "required": true, "content": {
                "multipart/form-data": { "schema": {
                    "type": "object",
                    "required": ["title"],
                    "properties": {
                        "title": { "type": "string" },
                        "count": { "type": "integer" },
                        "file": { "type": "string", "format": "binary" }
                    }
                }}
            }},
            "responses": { "204": { "description": "accepted" } }
        }}}
    });
    let temp = tempfile::TempDir::new().expect("temp crate");
    let output_dir = temp.path().join("src/generated");
    let config = GeneratorConfig {
        output_dir: output_dir.clone(),
        module_name: "multipart_rejections".into(),
        enable_async_client: false,
        tracing_enabled: false,
        server: Some(ServerSection {
            framework: "axum".into(),
            raw_response_operations: vec![],
            operations: vec!["uploadFile".into()],
            prune_models: true,
            validation: ServerValidationSection {
                enabled: validation_enabled,
                max_body_bytes: 1024,
                max_errors: 4,
            },
        }),
        ..Default::default()
    };
    let mut analysis = SchemaAnalyzer::new(spec).unwrap().analyze().unwrap();
    let generator = CodeGenerator::new(config);
    let result = generator.generate_all(&mut analysis).expect("generation");
    generator
        .write_files(&result)
        .expect("write generated files");

    temp
}

/// Bad multipart requests are rejected with the documented problem profile.
#[test]
fn multipart_transport_rejections_use_problem_details() {
    let temp = generate(true);
    let output_dir = temp.path().join("src/generated");
    let deps = std::fs::read_to_string(output_dir.join("REQUIRED_DEPS.toml")).unwrap();
    std::fs::write(
        temp.path().join("Cargo.toml"),
        format!(
            "[package]\nname = \"generated-multipart-rejections\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n{deps}\n[dev-dependencies]\nhttp-body-util = \"0.1\"\ntokio = {{ version = \"1\", features = [\"macros\", \"rt\"] }}\ntower = {{ version = \"0.5\", features = [\"util\"] }}\n"
        ),
    )
    .unwrap();
    std::fs::write(
        temp.path().join("src/lib.rs"),
        r##"pub mod generated;

#[cfg(test)]
mod tests {
    use super::generated::*;
    use axum::http::{header::CONTENT_TYPE, Request, StatusCode};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[derive(Clone)]
    struct Api;

    #[async_trait::async_trait]
    impl ServerApi for Api {
        async fn upload_file(&self, _body: UploadFileRequest) -> UploadFileResponse {
            UploadFileResponse::NoContent
        }
    }

    const MULTIPART: &str = "multipart/form-data; boundary=XBOUNDARY";

    fn part(name: &str, value: &str) -> String {
        format!("--XBOUNDARY\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n")
    }

    async fn post(content_type: &str, body: String) -> (StatusCode, String, String) {
        // No Content-Length, as with a chunked upload.
        let request = Request::post("/upload")
            .header(CONTENT_TYPE, content_type)
            .body(axum::body::Body::from(body))
            .unwrap();
        let response = server_api_router(Api).oneshot(request).await.unwrap();
        let status = response.status();
        let media_type = response
            .headers()
            .get(CONTENT_TYPE)
            .map(|value| value.to_str().unwrap().to_owned())
            .unwrap_or_default();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, media_type, String::from_utf8(body.to_vec()).unwrap())
    }

    async fn assert_problem(content_type: &str, body: String, status: StatusCode, code: &str) {
        let (actual, media_type, body) = post(content_type, body).await;
        assert_eq!(actual, status, "{body}");
        assert_eq!(media_type, "application/problem+json", "{body}");
        let problem: ProblemDetails = serde_json::from_str(&body).unwrap();
        assert_eq!(problem.code, code);
        assert_eq!(problem.status, status.as_u16());
    }

    #[tokio::test]
    async fn multipart_rejection_contract() {
        let (status, _, body) = post(MULTIPART, part("title", "ok") + "--XBOUNDARY--\r\n").await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

        assert_problem(
            MULTIPART,
            part("title", "ok") + &part("file", &"x".repeat(2048)) + "--XBOUNDARY--\r\n",
            StatusCode::PAYLOAD_TOO_LARGE,
            "request_body_too_large",
        )
        .await;
        assert_problem(
            MULTIPART,
            part("title", "ok") + "--XBOUNDARY\r\nContent-Disposition: form-data; name=\"file\"\r\n\r\ntruncated",
            StatusCode::BAD_REQUEST,
            "malformed_request",
        )
        .await;
        assert_problem(
            MULTIPART,
            part("title", "a") + &part("title", "b") + "--XBOUNDARY--\r\n",
            StatusCode::BAD_REQUEST,
            "malformed_request",
        )
        .await;
        assert_problem(
            MULTIPART,
            part("title", "ok") + &part("count", "many") + "--XBOUNDARY--\r\n",
            StatusCode::BAD_REQUEST,
            "malformed_request",
        )
        .await;
        assert_problem(
            "application/json",
            "{}".into(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported_media_type",
        )
        .await;
    }
}
"##,
    )
    .unwrap();

    let output = Command::new("cargo")
        .args(["test", "--quiet"])
        .current_dir(temp.path())
        .env("CARGO_TARGET_DIR", "target/generated-multipart-rejections")
        .output()
        .expect("scratch cargo test");
    assert!(
        output.status.success(),
        "multipart rejections failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Without validation the multipart handler keeps its plain rejections.
#[test]
fn multipart_rejections_stay_plain_without_validation() {
    let temp = generate(false);
    let generated = temp.path().join("src/generated");
    let router = std::fs::read_to_string(generated.join("server/router.rs")).unwrap();
    assert!(router.contains("\"malformed multipart request\""));
    assert!(!router.contains("super::validation::"));
    assert!(!generated.join("server/validation.rs").exists());
    let deps = std::fs::read_to_string(generated.join("REQUIRED_DEPS.toml")).unwrap();
    assert!(!deps.contains("mime"), "{deps}");
    assert!(!deps.contains("http-body-util"), "{deps}");
}
