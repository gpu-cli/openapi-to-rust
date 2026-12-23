//! Regression tests that compile and run generated code in a scratch crate.

use openapi_to_rust::config::{ServerSection, ServerValidationSection};
use openapi_to_rust::http_config::{HttpClientConfig, RetryConfig};
use openapi_to_rust::type_mapping::{DateStrategy, TypeMappingConfig};
use openapi_to_rust::{CodeGenerator, GeneratorConfig, SchemaAnalyzer, TypeMapper};
use serde_json::{Value, json};
use std::process::Command;

fn check(name: &str, spec: Value, config: GeneratorConfig, dev_deps: &str, tests: &str) -> String {
    let temp = tempfile::TempDir::new().unwrap();
    let output_dir = temp.path().join("src/generated");
    let config = GeneratorConfig {
        output_dir: output_dir.clone(),
        module_name: name.replace('-', "_"),
        enable_sse_client: false,
        ..config
    };
    let mapper = TypeMapper::new(config.types.clone());
    let mut analysis = SchemaAnalyzer::with_type_mapper(spec, mapper)
        .unwrap()
        .analyze()
        .unwrap();
    let generator = CodeGenerator::new(config);
    let result = generator.generate_all(&mut analysis).unwrap();
    generator.write_files(&result).unwrap();
    let deps = std::fs::read_to_string(output_dir.join("REQUIRED_DEPS.toml")).unwrap();
    std::fs::write(
        temp.path().join("Cargo.toml"),
        format!(
            "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n{deps}\n[dev-dependencies]\n{dev_deps}\n"
        ),
    )
    .unwrap();
    std::fs::write(
        temp.path().join("src/lib.rs"),
        format!("pub mod generated;\n#[cfg(test)]\nmod tests {{\n{tests}\n}}\n"),
    )
    .unwrap();
    let output = Command::new("cargo")
        .args(["test", "--quiet", "--all-features"])
        .current_dir(temp.path())
        .env("CARGO_TARGET_DIR", temp.path().join("cargo-target"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{name} failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let mut files: Vec<_> = result.files.iter().map(|f| f.content.as_str()).collect();
    files.push(&deps);
    files.join("\n")
}

fn server(operation: &str) -> GeneratorConfig {
    GeneratorConfig {
        enable_async_client: false,
        tracing_enabled: false,
        server: Some(ServerSection {
            framework: "axum".into(),
            raw_response_operations: vec![],
            operations: vec![operation.into()],
            prune_models: true,
            validation: ServerValidationSection::default(),
        }),
        ..Default::default()
    }
}

const SERVER_DEV_DEPS: &str = r#"http-body-util = "0.1"
tokio = { version = "1", features = ["macros", "rt"] }
tower = { version = "0.5", features = ["util"] }"#;

/// GH #134
#[test]
fn jiff_strategy_round_trips_models_and_unions() {
    let spec = json!({
        "openapi": "3.1.0", "info": { "title": "t", "version": "1" },
        "paths": { "/events": { "get": {
            "operationId": "listEvents",
            "parameters": [
                { "name": "since", "in": "query", "schema": { "type": "string", "format": "date-time" } },
                { "name": "day", "in": "query", "schema": { "type": "string", "format": "date" } }
            ],
            "responses": { "200": { "description": "ok", "content": { "application/json": {
                "schema": { "$ref": "#/components/schemas/Event" } } } } }
        } } },
        "components": { "schemas": { "Event": {
            "type": "object", "required": ["created_at", "day", "at"],
            "properties": {
                "created_at": { "type": "string", "format": "date-time" },
                "day": { "type": "string", "format": "date" },
                "at": { "type": "string", "format": "time" },
                "ended_at": { "type": ["string", "null"], "format": "date-time" }
            }
        } } }
    });
    let config = GeneratorConfig {
        tracing_enabled: false,
        types: TypeMappingConfig {
            date_time: DateStrategy::Jiff,
            date: DateStrategy::Jiff,
            time: DateStrategy::Jiff,
            ..Default::default()
        },
        ..Default::default()
    };
    let generated = check(
        "jiff-strategy",
        spec,
        config,
        "",
        r##"
    use super::generated::*;
    #[test]
    fn round_trip() {
        let event: Event = serde_json::from_str(
            r#"{"created_at":"2024-01-02T03:04:05.5+02:00","day":"2024-01-02","at":"03:04:05Z"}"#,
        ).unwrap();
        let day: jiff::civil::Date = event.day;
        assert_eq!(day, jiff::civil::date(2024, 1, 2));
        let value = serde_json::to_value(&event).unwrap();
        assert_eq!(value["created_at"], "2024-01-02T01:04:05.5Z");
        assert_eq!(value["day"], "2024-01-02");
        assert_eq!(value["at"], "03:04:05Z");
    }"##,
    );
    assert!(generated.contains(r#"jiff = { version = "1", features = ["serde"] }"#));
    assert!(!generated.contains("chrono"));
}

/// specta's support for jiff 1.x comes with renamed features.
#[test]
fn jiff_strategy_compiles_with_specta() {
    let spec = json!({
        "openapi": "3.1.0", "info": { "title": "t", "version": "1" }, "paths": {},
        "components": { "schemas": { "Event": {
            "type": "object", "required": ["at", "day", "clock", "id", "link", "extra"],
            "properties": {
                "at": { "type": "string", "format": "date-time" },
                "day": { "type": "string", "format": "date" },
                "clock": { "type": "string", "format": "time" },
                "id": { "type": "string", "format": "uuid" },
                "link": { "type": "string", "format": "uri" },
                "extra": {}
            }
        } } }
    });
    let config = GeneratorConfig {
        enable_specta: true,
        enable_async_client: false,
        tracing_enabled: false,
        types: TypeMappingConfig {
            date_time: DateStrategy::Jiff,
            date: DateStrategy::Chrono,
            time: DateStrategy::Time,
            ..Default::default()
        },
        ..Default::default()
    };
    let generated = check(
        "jiff-specta",
        spec,
        config,
        "",
        r##"
    #[test]
    fn exports() {
        fn assert_type<T: specta::Type>() {}
        assert_type::<super::generated::types::Event>();
    }"##,
    );
    assert!(generated.contains("2.0.0-rc.29"), "{generated}");
}

/// GH #137
#[test]
fn descriptions_never_become_doctests() {
    let text = "Values:\n\n    * RFC 7231: HTTP\n\n```\nnot rust {\n```\n\nEnd.";
    let spec = json!({
        "openapi": "3.1.0", "info": { "title": "t", "version": "1" },
        "paths": { "/a": { "get": {
            "operationId": "getA", "summary": "S", "description": text,
            "responses": { "200": { "description": text, "content": { "application/json": {
                "schema": { "$ref": "#/components/schemas/Model" } } } } }
        } } },
        "components": { "schemas": {
            "Status": { "type": "string", "enum": ["ok", "failed"], "description": text },
            "Names": { "type": "array", "items": { "type": "string" }, "description": text },
            "Name": { "type": "string", "description": text },
            "Either": { "oneOf": [{ "type": "string" }, { "type": "integer" }], "description": text },
            "Model": { "type": "object", "description": text, "properties": {
                "status": { "$ref": "#/components/schemas/Status" },
                "field": { "type": "string", "description": text }
            } }
        } }
    });
    let config = GeneratorConfig {
        tracing_enabled: false,
        ..Default::default()
    };
    // `cargo test` runs the crate's doctests too.
    let generated = check("doc-safe", spec, config, "", "");
    assert!(generated.contains("RFC 7231: HTTP"));
}

/// GH #140
#[test]
fn responses_use_spec_models_whose_names_the_server_also_defines() {
    let error = |name: &str| {
        json!({ "description": "e", "content": { "application/problem+json": {
            "schema": { "$ref": format!("#/components/schemas/{name}") } } } })
    };
    let model = json!({ "type": "object", "required": ["detail"],
        "properties": { "detail": { "type": "string" } } });
    let spec = json!({
        "openapi": "3.0.3", "info": { "title": "t", "version": "1" },
        "paths": { "/things": { "post": {
            "operationId": "makeThing",
            "requestBody": { "required": true, "content": { "application/json": {
                "schema": { "$ref": "#/components/schemas/InvalidParameter" } } } },
            "responses": {
                "204": { "description": "ok" },
                "404": error("ProblemDetails"),
                "409": error("StatusCode"),
                "410": error("Json")
            }
        } } },
        "components": { "schemas": {
            "ProblemDetails": model, "StatusCode": model, "Json": model, "InvalidParameter": model
        } }
    });
    check(
        "shadowed-models",
        spec,
        server("makeThing"),
        SERVER_DEV_DEPS,
        r##"
    use super::generated::{server::*, types};
    use axum::http::{Request, header::CONTENT_TYPE};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[derive(Clone)]
    struct Api;
    #[async_trait::async_trait]
    impl ServerApi for Api {
        async fn make_thing(&self, body: types::InvalidParameter) -> MakeThingResponse {
            let detail = body.detail;
            match detail.as_str() {
                "status" => MakeThingResponse::Conflict(types::StatusCode { detail }),
                "json" => MakeThingResponse::Gone(types::Json { detail }),
                _ => MakeThingResponse::NotFound(types::ProblemDetails { detail }),
            }
        }
    }

    #[tokio::test]
    async fn spec_models_reach_the_wire() {
        for (detail, status) in [("x", 404), ("status", 409), ("json", 410)] {
            let body = format!(r#"{{"detail":"{detail}"}}"#);
            let request = Request::post("/things").header(CONTENT_TYPE, "application/json")
                .body(axum::body::Body::from(body.clone())).unwrap();
            let response = server_api_router(Api).oneshot(request).await.unwrap();
            assert_eq!(response.status().as_u16(), status);
            let bytes = response.into_body().collect().await.unwrap().to_bytes();
            assert_eq!(bytes, body.as_bytes());
        }
    }"##,
    );
}

/// GH #140: names derived from the operation and tag, not only fixed ones.
#[test]
fn models_may_share_names_with_traits_query_structs_and_parameter_enums() {
    let model = json!({ "type": "object", "required": ["detail"],
        "properties": { "detail": { "type": "string" } } });
    let reference = |name: &str| json!({ "$ref": format!("#/components/schemas/{name}") });
    let spec = json!({
        "openapi": "3.0.3", "info": { "title": "t", "version": "1" },
        "paths": { "/search": { "post": {
            "operationId": "search", "tags": ["things"],
            "parameters": [
                { "name": "limit", "in": "query", "schema": { "type": "integer" } },
                { "name": "kind", "in": "query", "required": true,
                  "schema": { "type": "string", "enum": ["a", "b"] } }
            ],
            "requestBody": { "required": true, "content": { "application/json": {
                "schema": reference("SearchQuery") } } },
            "responses": {
                "200": { "description": "ok", "content": { "application/json": {
                    "schema": reference("ThingsApi") } } },
                "404": { "description": "no", "content": { "application/json": {
                    "schema": reference("SearchKind") } } }
            }
        } } },
        "components": { "schemas": {
            "SearchQuery": model, "ThingsApi": model, "SearchKind": model
        } }
    });
    check(
        "derived-names",
        spec,
        server("search"),
        SERVER_DEV_DEPS,
        r##"
    use super::generated::{server::{api, router::things_api_router, SearchResponse}, types};
    use axum::http::{Request, header::CONTENT_TYPE};
    use tower::ServiceExt;

    #[derive(Clone)]
    struct Api;
    #[async_trait::async_trait]
    impl api::ThingsApi for Api {
        async fn search(
            &self, limit: Option<i64>, kind: api::SearchKind, body: types::SearchQuery,
        ) -> SearchResponse {
            assert_eq!(limit, Some(3));
            match kind {
                api::SearchKind::A => SearchResponse::Ok(types::ThingsApi { detail: body.detail }),
                _ => SearchResponse::NotFound(types::SearchKind { detail: body.detail }),
            }
        }
    }

    #[tokio::test]
    async fn each_name_keeps_its_own_meaning() {
        for (kind, status) in [("a", 200), ("b", 404)] {
            let request = Request::post(format!("/search?limit=3&kind={kind}"))
                .header(CONTENT_TYPE, "application/json")
                .body(axum::body::Body::from(r#"{"detail":"x"}"#)).unwrap();
            let response = things_api_router(Api).oneshot(request).await.unwrap();
            assert_eq!(response.status().as_u16(), status);
        }
    }"##,
    );
}

/// GH #142
#[test]
fn nullable_fields_report_the_constraint_they_broke() {
    let spec = json!({
        "openapi": "3.0.3", "info": { "title": "t", "version": "1" },
        "paths": { "/lists": { "post": {
            "operationId": "createList",
            "requestBody": { "required": true, "content": { "application/json": {
                "schema": { "$ref": "#/components/schemas/CreateList" } } } },
            "responses": { "204": { "description": "ok" } }
        } } },
        "components": { "schemas": { "CreateList": {
            "type": "object",
            "properties": {
                "description": { "type": "string", "nullable": true, "minLength": 1 },
                "kind": { "type": "string", "nullable": true, "enum": ["a", "b"] },
                "owner": { "type": "object", "nullable": true, "required": ["id"], "properties": {
                    "id": { "type": "string" },
                    "nick": { "type": "string", "nullable": true, "maxLength": 2 }
                } },
                "either": { "anyOf": [
                    { "type": "string", "minLength": 3 }, { "type": "integer" }
                ] }
            }
        } } }
    });
    check(
        "nullable-violations",
        spec,
        server("createList"),
        SERVER_DEV_DEPS,
        r##"
    use super::generated::{server::*, types};
    use axum::http::{Request, header::CONTENT_TYPE};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    #[derive(Clone)]
    struct Api;
    #[async_trait::async_trait]
    impl ServerApi for Api {
        async fn create_list(&self, _body: types::CreateList) -> CreateListResponse {
            CreateListResponse::NoContent
        }
    }

    async fn violations(body: &str) -> Vec<(String, String)> {
        let request = Request::post("/lists").header(CONTENT_TYPE, "application/json")
            .body(axum::body::Body::from(body.to_string())).unwrap();
        let response = server_api_router(Api).oneshot(request).await.unwrap();
        if response.status() == 204 { return vec![]; }
        assert_eq!(response.status(), 422);
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let problem: ProblemDetails = serde_json::from_slice(&bytes).unwrap();
        problem.errors.into_iter().map(|e| (e.code, e.location)).collect()
    }

    #[tokio::test]
    async fn codes() {
        assert!(violations(r#"{"description":null,"kind":null,"owner":null}"#).await.is_empty());
        for (body, code, location) in [
            (r#"{"description":""}"#, "min_length", "/body/description"),
            (r#"{"description":5}"#, "type", "/body/description"),
            (r#"{"kind":"z"}"#, "enum", "/body/kind"),
            (r#"{"owner":{}}"#, "required", "/body/owner/id"),
            (r#"{"owner":{"id":"1","nick":"long"}}"#, "max_length", "/body/owner/nick"),
            (r#"{"either":"x"}"#, "any_of", "/body/either"),
        ] {
            assert_eq!(violations(body).await, [(code.to_string(), location.to_string())], "{body}");
        }
    }"##,
    );
}

/// GH #138 and #139
#[test]
fn timeouts_and_multipart_with_retries() {
    check_client_limits(false);
}

/// GH #138 and #139
#[test]
fn timeouts_and_multipart_with_retries_and_tracing() {
    check_client_limits(true);
}

fn check_client_limits(tracing_enabled: bool) {
    let ok = json!({ "200": { "description": "ok", "content": { "application/json": {
        "schema": { "type": "object", "properties": { "ok": { "type": "boolean" } } } } } } });
    let spec = json!({
        "openapi": "3.1.0", "info": { "title": "t", "version": "1" },
        "paths": {
            "/files": { "post": {
                "operationId": "uploadFile",
                "requestBody": { "required": true, "content": { "multipart/form-data": { "schema": {
                    "type": "object", "required": ["file"],
                    "properties": { "file": { "type": "string", "format": "binary" } }
                } } } },
                "responses": ok
            } },
            "/slow": { "get": { "operationId": "getSlow", "responses": ok } }
        }
    });
    let config = GeneratorConfig {
        tracing_enabled,
        http_client_config: Some(HttpClientConfig {
            base_url: None,
            timeout_seconds: Some(1),
            max_response_body_bytes: None,
            default_headers: Default::default(),
        }),
        retry_config: Some(RetryConfig {
            max_retries: 1,
            initial_delay_ms: 1,
            max_delay_ms: 2,
        }),
        ..Default::default()
    };
    let argument = if tracing_enabled { ", true" } else { "" };
    let tests = r##"
    use super::generated::*;
    use std::io::{Read, Write};
    use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
    use std::time::{Duration, Instant};

    // Answers uploads with `status`; never answers `/slow`.
    fn serve(status: &'static str) -> (String, Arc<AtomicUsize>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let seen = hits.clone();
        std::thread::spawn(move || {
            let mut open = Vec::new();
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                seen.fetch_add(1, Ordering::SeqCst);
                let mut data = Vec::new();
                let mut buffer = [0; 4096];
                loop {
                    let n = stream.read(&mut buffer).unwrap();
                    data.extend_from_slice(&buffer[..n]);
                    let text = String::from_utf8_lossy(&data);
                    if text.starts_with("GET") || text.trim_end().ends_with("--") || n == 0 { break; }
                }
                if !data.starts_with(b"GET") {
                    assert!(String::from_utf8_lossy(&data).contains("hello"));
                    write!(stream, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{{}}").unwrap();
                }
                open.push(stream);
            }
        });
        (url, hits)
    }

    fn upload() -> UploadFileRequest {
        UploadFileRequest { file: MultipartFile::new("hello".as_bytes().to_vec()) }
    }

    #[tokio::test]
    async fn multipart_is_sent_once_with_retries_enabled() {
        let (url, _) = serve("200 OK");
        let client = HttpClient::with_config(Some(RetryConfig::default())ARG).with_base_url(url);
        client.upload_file(upload()).await.unwrap();

        let (url, hits) = serve("503 Service Unavailable");
        let client = HttpClient::with_config(Some(RetryConfig::default())ARG).with_base_url(url);
        client.upload_file(upload()).await.unwrap_err();
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn configured_timeout_covers_only_clients_the_generator_builds() {
        let (url, _) = serve("200 OK");
        let started = Instant::now();
        HttpClient::new().with_base_url(url.clone()).get_slow().await.unwrap_err();
        assert!((1..5).contains(&started.elapsed().as_secs()));

        let supplied = HttpClient::with_client(reqwest::Client::new()).with_base_url(url);
        assert!(tokio::time::timeout(Duration::from_millis(1500), supplied.get_slow()).await.is_err());
    }"##
            .replace("ARG", argument);
    check(
        &format!("client-limits-{tracing_enabled}"),
        spec,
        config,
        "tokio = { version = \"1\", features = [\"macros\", \"rt\", \"time\"] }",
        &tests,
    );
}

/// GH #141
#[test]
fn union_variants_convert_from_unambiguous_payloads() {
    let spec = json!({
        "openapi": "3.1.0", "info": { "title": "t", "version": "1" }, "paths": {},
        "components": { "schemas": {
            "User": { "type": "object", "required": ["role"], "properties": {
                "role": { "type": "string", "const": "user" }, "text": { "type": "string" } } },
            "Bot": { "type": "object", "required": ["role"], "properties": {
                "role": { "type": "string", "const": "bot" } } },
            "Message": {
                "oneOf": [{ "$ref": "#/components/schemas/User" }, { "$ref": "#/components/schemas/Bot" }],
                "discriminator": { "propertyName": "role" }
            },
            "Content": { "anyOf": [
                { "type": "string" }, { "type": "integer" },
                { "type": "array", "items": { "$ref": "#/components/schemas/User" } }
            ] },
            "Id": { "type": "string" },
            "Slug": { "type": "string" },
            "Ambiguous": { "anyOf": [
                { "$ref": "#/components/schemas/Id" }, { "$ref": "#/components/schemas/Slug" },
                { "type": "boolean" }
            ] },
            "Tree": { "anyOf": [
                { "type": "string" },
                { "$ref": "#/components/schemas/Branch" }
            ] },
            "Branch": { "type": "object", "required": ["left"], "properties": {
                "left": { "$ref": "#/components/schemas/Tree" } } },
            "Level": { "type": "string", "enum": ["low", "high"] }
        } }
    });
    let config = |union_from_impls| GeneratorConfig {
        enable_async_client: false,
        extensible_unions: true,
        extensible_enums: true,
        union_from_impls,
        ..Default::default()
    };
    let generated = check(
        "union-from",
        spec.clone(),
        config(true),
        "",
        r##"
    use super::generated::*;
    #[test]
    fn conversions() {
        assert!(matches!("hi".into(), Content::String(text) if text == "hi"));
        assert!(matches!(5i64.into(), Content::Integer(5)));
        assert!(matches!(Vec::<User>::new().into(), Content::UserArray(_)));
        assert!(matches!(true.into(), Ambiguous::Boolean(true)));
        let user: User = serde_json::from_str(r#"{"role":"user"}"#).unwrap();
        assert!(matches!(user.into(), Message::User(_)));
        let tree: Tree = Branch { left: Box::new("leaf".into()) }.into();
        assert_eq!(serde_json::to_string(&tree).unwrap(), r#"{"left":"leaf"}"#);
    }"##,
    );
    assert!(!generated.contains("impl From<Id> for Ambiguous"));
    assert!(!generated.contains("From<serde_json::Value> for Message"));
    assert!(!generated.contains("for Level {\n    fn from"));

    let mut analysis = SchemaAnalyzer::new(spec).unwrap().analyze().unwrap();
    let default = CodeGenerator::new(config(false))
        .generate_all(&mut analysis)
        .unwrap();
    assert!(
        default
            .files
            .iter()
            .all(|f| !f.content.contains("impl From<"))
    );
}
