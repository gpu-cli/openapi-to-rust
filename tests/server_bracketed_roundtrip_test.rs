//! `style=deepObject` forms and query parameters, as Stripe declares them,
//! from the generated client through the generated server.

use openapi_to_rust::config::{ServerSection, ServerValidationSection};
use openapi_to_rust::server::codegen::ServerCodegen;
use openapi_to_rust::type_mapping::FloatPrecision;
use openapi_to_rust::{CodeGenerator, GeneratorConfig, SchemaAnalyzer};
use serde_json::{Value, json};
use std::process::Command;

fn deep() -> Value {
    json!({ "style": "deepObject", "explode": true })
}

fn order_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["currency"],
        "properties": {
            "currency": { "type": "string" },
            "trial_end": { "anyOf": [
                { "type": "string", "enum": ["now"] },
                { "type": "integer" }
            ] },
            "expand": { "type": "array", "items": { "type": "string" } },
            "metadata": { "anyOf": [
                { "type": "object", "additionalProperties": { "type": "string" } },
                { "type": "string", "enum": [""] }
            ] },
            "items": { "type": "array", "items": { "$ref": "#/components/schemas/OrderItem" } },
            "seats": { "type": "integer", "format": "int32" },
            "pay": { "anyOf": [
                { "type": "object", "properties": { "card": { "type": "string" } } },
                { "type": "object", "properties": { "iban": { "type": "integer" } } }
            ] }
        }
    })
}

fn spec() -> Value {
    json!({
        "openapi": "3.0.0",
        "info": { "title": "bracketed", "version": "1" },
        "paths": { "/orders": {
            "post": {
                "operationId": "createOrder",
                "requestBody": { "required": true, "content": {
                    "application/x-www-form-urlencoded": {
                        "schema": order_schema(),
                        "encoding": { "expand": deep(), "metadata": deep(), "items": deep(), "pay": deep() }
                    }
                } },
                "responses": { "204": { "description": "ok" } }
            },
            "get": {
                "operationId": "listOrders",
                "parameters": [
                    { "name": "expand", "in": "query", "style": "deepObject", "explode": true,
                      "schema": { "type": "array", "items": { "type": "string" } } },
                    { "name": "created", "in": "query", "style": "deepObject", "explode": true,
                      "schema": { "anyOf": [
                          { "type": "object", "properties": {
                              "gte": { "type": "integer" }, "lt": { "type": "integer" } } },
                          { "type": "integer" }
                      ] } },
                    { "name": "lines", "in": "query", "style": "deepObject", "explode": true,
                      "schema": { "type": "array",
                                  "items": { "$ref": "#/components/schemas/OrderItem" } } }
                ],
                "responses": { "204": { "description": "ok" } }
            }
        } },
        "components": { "schemas": { "OrderItem": {
            "type": "object",
            "required": ["price"],
            "properties": {
                "price": { "type": "string" },
                "quantity": { "type": "integer", "minimum": 1 }
            }
        } } }
    })
}

fn server_section(validation_enabled: bool, operation: &[&str]) -> ServerSection {
    ServerSection {
        framework: "axum".into(),
        raw_response_operations: vec![],
        operations: operation.iter().map(ToString::to_string).collect(),
        prune_models: true,
        validation: ServerValidationSection {
            enabled: validation_enabled,
            ..Default::default()
        },
    }
}

fn server_error(spec: Value, validation_enabled: bool, operation: &str) -> String {
    let analysis = SchemaAnalyzer::new(spec).unwrap().analyze().unwrap();
    ServerCodegen::new(
        &GeneratorConfig::default(),
        &analysis,
        &server_section(validation_enabled, &[operation]),
    )
    .generate()
    .expect_err("server generation must refuse this shape")
    .to_string()
}

#[test]
fn a_nested_form_field_without_deep_object_encoding_is_refused() {
    let mut spec = spec();
    spec["paths"]["/orders"]["post"]["requestBody"]["content"]["application/x-www-form-urlencoded"]
        ["encoding"]
        .as_object_mut()
        .unwrap()
        .remove("items");
    let error = server_error(spec, true, "createOrder");
    assert!(error.contains("field `items`"), "{error}");
    assert!(error.contains("style: deepObject"), "{error}");
}

#[test]
fn names_that_look_like_nested_keys_are_refused() {
    let mut form = spec();
    form["paths"]["/orders"]["post"]["requestBody"]["content"]["application/x-www-form-urlencoded"]
        ["schema"]["properties"]["a[b]"] = json!({ "type": "string" });
    let error = server_error(form, true, "createOrder");
    assert!(error.contains("field `a[b]`"), "{error}");

    let mut query = spec();
    query["paths"]["/orders"]["get"]["parameters"][1]["name"] = json!("created[x]");
    let error = server_error(query, true, "listOrders");
    assert!(error.contains("created[x]"), "{error}");

    let mut overlap = spec();
    overlap["paths"]["/orders"]["get"]["parameters"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "name": "created[gte]", "in": "query", "schema": { "type": "string" } }));
    let error = server_error(overlap, true, "listOrders");
    assert!(error.contains("created[gte]"), "{error}");
}

#[test]
fn a_client_never_brackets_a_field_that_is_not_deep_object() {
    let temp = tempfile::TempDir::new().unwrap();
    let mut spec = spec();
    spec["paths"]["/orders"]["post"]["requestBody"]["content"]["application/x-www-form-urlencoded"]
        ["encoding"]
        .as_object_mut()
        .unwrap()
        .remove("expand");
    let config = GeneratorConfig {
        output_dir: temp.path().to_path_buf(),
        enable_async_client: true,
        ..Default::default()
    };
    let mut analysis = SchemaAnalyzer::new(spec).unwrap().analyze().unwrap();
    let generated = CodeGenerator::new(config)
        .generate_all(&mut analysis)
        .unwrap();
    let client = &generated
        .files
        .iter()
        .find(|file| file.path.ends_with("client.rs"))
        .unwrap()
        .content;
    let call = client
        .split("__bracketed_form(&request, &[")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .unwrap();
    assert!(call.contains("\"items\""), "{call}");
    assert!(!call.contains("\"expand\""), "{call}");
    assert!(client.contains("is nested but not declared"));
}

#[test]
fn nested_deep_object_queries_need_validation_enabled() {
    let error = server_error(spec(), false, "listOrders");
    assert!(error.contains("server.validation.enabled=true"), "{error}");
}

#[test]
fn bracketed_values_round_trip_between_generated_client_and_server() {
    let temp = tempfile::TempDir::new().unwrap();
    let config = GeneratorConfig {
        output_dir: temp.path().join("src/generated"),
        enable_async_client: true,
        tracing_enabled: false,
        server: Some(server_section(true, &["createOrder", "listOrders"])),
        ..Default::default()
    };
    let mut analysis = SchemaAnalyzer::new(spec()).unwrap().analyze().unwrap();
    let generator = CodeGenerator::new(config);
    let generated = generator.generate_all(&mut analysis).unwrap();
    generator.write_files(&generated).unwrap();
    std::fs::write(
        temp.path().join("Cargo.toml"),
        r#"[package]
name = "generated-bracketed-round-trip"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
async-trait = "0.1"
axum = "0.8"
http-body-util = "0.1"
jsonschema = { version = "0.49", default-features = false }
mime = "0.3"
reqwest = { version = "0.13", features = ["json", "multipart", "stream"] }
reqwest-middleware = { version = "0.5", features = ["multipart", "query"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
serde_urlencoded = "0.7"
thiserror = "2"
futures-util = "0.3"
tokio = { version = "1", features = ["macros", "rt-multi-thread", "net", "sync"] }
tower = { version = "0.5", features = ["util"] }
url = "2"
"#,
    )
    .unwrap();
    std::fs::write(
        temp.path().join("src/lib.rs"),
        r####"pub mod generated;

#[cfg(test)]
mod tests {
    use super::generated::{*, server::*};
    use axum::{body::{Body, to_bytes}, http::{Request, StatusCode, header::CONTENT_TYPE}};
    use serde_json::{Value, json};
    use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
    use tower::ServiceExt;

    #[derive(Clone)]
    struct Api(UnboundedSender<Value>);

    #[async_trait::async_trait]
    impl ServerApi for Api {
        async fn create_order(&self, body: CreateOrderRequest) -> CreateOrderResponse {
            self.0.send(serde_json::to_value(body).unwrap()).unwrap();
            CreateOrderResponse::NoContent
        }

        async fn list_orders(
            &self,
            expand: Option<Vec<String>>,
            created: Option<ListOrdersCreated>,
            lines: Option<ListOrdersLines>,
        ) -> ListOrdersResponse {
            self.0.send(json!({ "expand": expand, "created": created, "lines": lines })).unwrap();
            ListOrdersResponse::NoContent
        }
    }

    fn app() -> (axum::Router, UnboundedReceiver<Value>) {
        let (sender, receiver) = unbounded_channel();
        (server_api_router(Api(sender)), receiver)
    }

    fn form(body: &str) -> Request<Body> {
        Request::builder().method("POST").uri("/orders")
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body.to_string())).unwrap()
    }

    fn list(query: &str) -> Request<Body> {
        Request::builder().uri(format!("/orders?{query}")).body(Body::empty()).unwrap()
    }

    #[tokio::test]
    async fn the_client_and_server_agree() {
        let (app, mut received) = app();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = HttpClient::new().with_base_url(format!("http://{address}"));

        for order in [
            json!({ "currency": "usd", "trial_end": 5, "expand": ["a", "b[c]&d=e"],
                    "metadata": { "0": "zero", "order id": "é" },
                    "items": [{ "price": "p_1", "quantity": 2 }, { "price": "12" }] }),
            json!({ "currency": "usd", "trial_end": "now", "metadata": "", "items": [] }),
            json!({ "currency": "usd", "metadata": {} }),
            json!({ "currency": "usd", "seats": 3, "pay": { "iban": 5 } }),
        ] {
            client.create_order(serde_json::from_value(order.clone()).unwrap()).await.unwrap();
            assert_eq!(received.recv().await.unwrap(), order);
        }

        for key in ["", "a[b]"] {
            let order = json!({ "currency": "usd", "metadata": { key: "x" } });
            let error = client.create_order(serde_json::from_value(order).unwrap()).await;
            assert!(error.is_err(), "`{key}` cannot be sent as a bracketed key");
        }

        let lines = json!([{ "price": "p_1", "quantity": 3 }]);
        client
            .list_orders(
                Some(vec!["data.customer".to_string(), String::new()]),
                Some(serde_json::from_value(json!({ "gte": 5 })).unwrap()),
                Some(serde_json::from_value(lines.clone()).unwrap()),
            )
            .await
            .unwrap();
        let listed = received.recv().await.unwrap();
        assert_eq!(listed["expand"], json!(["data.customer", ""]));
        assert_eq!(listed["created"]["gte"], 5);
        assert_eq!(listed["lines"], lines);

        client.list_orders(Some(Vec::<String>::new()), None, None).await.unwrap();
        assert_eq!(received.recv().await.unwrap()["expand"], json!([]));
    }

    #[tokio::test]
    async fn appended_and_scalar_forms_are_accepted() {
        let (app, mut received) = app();
        let response = app.oneshot(list("expand[]=a&expand[]=b&created=5")).await.unwrap();
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert_eq!(
            received.recv().await.unwrap(),
            json!({ "expand": ["a", "b"], "created": 5, "lines": null })
        );
    }

    #[tokio::test]
    async fn rejections_name_the_field_and_never_reach_the_handler() {
        let (app, mut received) = app();
        for (request, status, location) in [
            (form("currency=usd&items[0][price]=p&items[0][quantity]=SECRET"), 422, "/body/items/0/quantity"),
            (form("currency=usd&items[0][price]=p&items[0][quantity]=0"), 422, "/body/items/0/quantity"),
            (form("currency=usd&items[0][quantity]=1"), 422, "/body/items/0/price"),
            (form("items[0][price]=p"), 422, "/body/currency"),
            (form("currency=usd&seats=3000000000"), 422, "/body"),
            (form("currency=usd&SECRET[a]=1"), 422, "/body"),
            (form("currency=usd&items[0]=SECRET&items[0][price]=p"), 400, "/body"),
            (form("currency=usd&items[][price]=SECRET"), 400, "/body"),
            (form(""), 422, "/body"),
            (list("lines[0][quantity]=1"), 422, "/query/lines/0/price"),
            (list("created[gte=SECRET"), 400, "/query/created"),
            (list("expand=SECRET"), 400, "/query"),
            (list("expand[0]=a&expand[]=SECRET"), 400, "/query"),
        ] {
            let request_line = format!("{request:?}");
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status().as_u16(), status, "{request_line}");
            let body = to_bytes(response.into_body(), 16 * 1024).await.unwrap();
            let text = String::from_utf8(body.to_vec()).unwrap();
            assert!(!text.contains("SECRET"), "{text}");
            let problem: Value = serde_json::from_str(&text).unwrap();
            assert_eq!(problem["errors"][0]["location"], location, "{text}");
        }
        assert!(received.try_recv().is_err());
    }
}
"####,
    )
    .unwrap();
    let output = Command::new("cargo")
        .args(["test", "--quiet"])
        .current_dir(temp.path())
        .env(
            "CARGO_TARGET_DIR",
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("target/server-bracketed-roundtrip"),
        )
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "generated bracketed round trip failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The bytes a client-only crate sends. A crate that also has the server gets
/// different `serde_json` features through `jsonschema`, which can hide a
/// number that lost its last digit.
fn form_sent_by_client_only_crate(float_precision: FloatPrecision, name: &str) {
    let temp = tempfile::TempDir::new().unwrap();
    let spec = json!({
        "openapi": "3.0.0",
        "info": { "title": "numbers", "version": "1" },
        "paths": { "/numbers": { "post": {
            "operationId": "sendNumbers",
            "requestBody": { "required": true, "content": {
                "application/x-www-form-urlencoded": {
                    "schema": { "type": "object", "properties": {
                        "single": { "type": "number", "format": "float" },
                        "wide": { "type": "number", "format": "double" },
                        "amount": { "type": "number", "format": "double" },
                        "tags": { "type": "array", "items": { "type": "string" } }
                    } },
                    "encoding": { "tags": deep() }
                }
            } },
            "responses": { "204": { "description": "ok" } }
        } } }
    });
    let mut config = GeneratorConfig {
        output_dir: temp.path().join("src/generated"),
        enable_async_client: true,
        tracing_enabled: false,
        ..Default::default()
    };
    config.types.float_precision = float_precision;
    let mut analysis = SchemaAnalyzer::new(spec).unwrap().analyze().unwrap();
    let generator = CodeGenerator::new(config);
    let generated = generator.generate_all(&mut analysis).unwrap();
    generator.write_files(&generated).unwrap();
    std::fs::write(
        temp.path().join("Cargo.toml"),
        format!(
            r#"[package]
name = "generated-bracketed-{name}"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
futures-util = "0.3"
reqwest = {{ version = "0.13", features = ["json", "multipart", "stream"] }}
reqwest-middleware = {{ version = "0.5", features = ["multipart", "query"] }}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
serde_urlencoded = "0.7"
thiserror = "2"
tokio = {{ version = "1", features = ["macros", "rt-multi-thread", "net", "io-util"] }}
url = "2"
"#
        ),
    )
    .unwrap();
    std::fs::write(
        temp.path().join("src/lib.rs"),
        r####"pub mod generated;

#[cfg(test)]
mod tests {
    use super::generated::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn numbers_keep_every_digit() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let received = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut text = String::new();
            while !text.contains("tags%5B0%5D=a") {
                let mut buffer = [0; 4096];
                let read = stream.read(&mut buffer).await.unwrap();
                assert!(read > 0, "{text}");
                text.push_str(std::str::from_utf8(&buffer[..read]).unwrap());
            }
            stream.write_all(b"HTTP/1.1 204 No Content\r\n\r\n").await.unwrap();
            text
        });
        let request = serde_json::from_str(r#"{"single":0.1,"tags":["a"]}"#).unwrap();
        let mut request: SendNumbersRequest = request;
        request.wide = Some(907.3038322028689);
        // An `f32` holds this exactly but prints it as 1234567.2.
        request.amount = Some(1234567.25);
        let client = HttpClient::new().with_base_url(format!("http://{address}"));
        client.send_numbers(request).await.unwrap();
        let text = received.await.unwrap();
        assert!(text.contains("single=0.1&"), "{text}");
        assert!(text.contains("wide=907.3038322028689"), "{text}");
        assert!(text.contains("amount=1234567.25&"), "{text}");
    }
}
"####,
    )
    .unwrap();
    let output = Command::new("cargo")
        .args(["test", "--quiet"])
        .current_dir(temp.path())
        .env(
            "CARGO_TARGET_DIR",
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(format!("target/bracketed-{name}")),
        )
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "client-only numbers failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn a_client_only_crate_sends_exact_f64_values() {
    form_sent_by_client_only_crate(FloatPrecision::default(), "f64-client");
}

#[test]
fn a_client_only_crate_sends_exact_f32_values() {
    form_sent_by_client_only_crate(FloatPrecision::F32, "f32-client");
}
