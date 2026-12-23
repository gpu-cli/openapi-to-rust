use super::bracketed_runtime::{decode_field, decode_object};
use serde_json::{Value, json};

fn decode(query: &str, schema: Value) -> Result<Value, ()> {
    decode_in(query, &json!({}), &schema)
}

fn decode_in(query: &str, document: &Value, schema: &Value) -> Result<Value, ()> {
    decode_object(&pairs(query), document, schema).map_err(|_| ())
}

fn pairs(query: &str) -> Vec<(String, String)> {
    url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect()
}

fn object(properties: Value) -> Value {
    json!({ "type": "object", "properties": properties })
}

#[test]
fn values_take_the_type_the_schema_declares() {
    let schema = object(json!({
        "count": { "type": "integer" },
        "code": { "type": "string" },
        "rate": { "type": "number" },
        "live": { "type": "boolean" }
    }));
    assert_eq!(
        decode("count=5&code=5&rate=1.5&live=true", schema),
        Ok(json!({ "count": 5, "code": "5", "rate": 1.5, "live": true }))
    );
}

#[test]
fn undecodable_scalars_stay_strings_for_validation_to_report() {
    let schema = || object(json!({ "count": { "type": "integer" } }));
    for text in [
        "abc",
        "",
        "5.0",
        "1e3",
        "05",
        "%205",
        "99999999999999999999",
    ] {
        let decoded = decode(&format!("count={text}"), schema()).unwrap();
        assert!(decoded["count"].is_string(), "{text}: {decoded}");
    }
}

#[test]
fn nested_objects_and_arrays_follow_brackets() {
    let schema = object(json!({
        "items": { "type": "array", "items": object(json!({
            "price": { "type": "string" },
            "quantity": { "type": "integer" },
            "tags": { "type": "array", "items": { "type": "integer" } }
        })) }
    }));
    assert_eq!(
        decode(
            "items[1][price]=b&items[0][price]=a&items[0][quantity]=2&items[0][tags][]=7&items[0][tags][]=8",
            schema
        ),
        Ok(json!({ "items": [
            { "price": "a", "quantity": 2, "tags": [7, 8] },
            { "price": "b" }
        ] }))
    );
}

#[test]
fn array_order_is_numeric_and_huge_indices_do_not_allocate() {
    let schema = object(json!({ "a": { "type": "array", "items": { "type": "string" } } }));
    assert_eq!(
        decode("a[10]=c&a[9]=b&a[18446744073709551615]=d&a[0]=a", schema),
        Ok(json!({ "a": ["a", "b", "c", "d"] }))
    );
}

#[test]
fn numeric_map_keys_stay_keys() {
    let schema = object(json!({
        "metadata": { "type": "object", "additionalProperties": { "type": "string" } }
    }));
    assert_eq!(
        decode("metadata[0]=x&metadata[order_id]=6735", schema),
        Ok(json!({ "metadata": { "0": "x", "order_id": "6735" } }))
    );
}

#[test]
fn a_lone_empty_append_is_an_empty_container() {
    let schema = object(json!({
        "list": { "type": "array", "items": { "type": "string" } },
        "map": { "type": "object", "additionalProperties": { "type": "string" } }
    }));
    assert_eq!(
        decode("list[]=&map[]=", schema),
        Ok(json!({ "list": [], "map": {} }))
    );
}

#[test]
fn unions_pick_the_first_branch_that_fits() {
    let schema = || {
        object(json!({ "value": { "anyOf": [
            { "type": "object", "required": ["gte"], "additionalProperties": false,
              "properties": { "gte": { "type": "integer" } } },
            { "type": "object", "properties": { "name": { "type": "string" } } },
            { "type": "integer" },
            { "type": "string", "enum": [""] }
        ] } }))
    };
    for (query, expected) in [
        ("value[gte]=5", json!({ "gte": 5 })),
        ("value[name]=x", json!({ "name": "x" })),
        ("value=5", json!(5)),
        ("value=", json!("")),
    ] {
        assert_eq!(decode(query, schema()), Ok(json!({ "value": expected })));
    }
}

#[test]
fn unions_prefer_the_branch_that_names_every_key() {
    let schema = || {
        object(json!({ "pay": { "anyOf": [
            object(json!({ "card": { "type": "string" } })),
            object(json!({ "iban": { "type": "integer" } }))
        ] } }))
    };
    assert_eq!(
        decode("pay[iban]=5", schema()),
        Ok(json!({ "pay": { "iban": 5 } }))
    );
    // Free-form `meta` keys are unnamed in both branches, so they decide nothing.
    let meta = json!({ "type": "object" });
    let schema_with_meta = object(json!({ "pay": { "anyOf": [
        object(json!({ "meta": meta })),
        object(json!({ "meta": meta, "iban": { "type": "integer" } }))
    ] } }));
    assert_eq!(
        decode("pay[meta][a]=5&pay[iban]=5", schema_with_meta),
        Ok(json!({ "pay": { "meta": { "a": "5" }, "iban": 5 } }))
    );
    // No branch names `other`, so the first open one takes it.
    assert_eq!(
        decode("pay[other]=5", schema()),
        Ok(json!({ "pay": { "other": "5" } }))
    );
}

#[test]
fn references_and_all_of_contribute_property_types() {
    let document = json!({ "definitions": {
        "Base": object(json!({ "id": { "type": "integer" } }))
    } });
    let schema = json!({ "allOf": [
        { "$ref": "urn:x#/definitions/Base" },
        object(json!({ "live": { "type": "boolean" } }))
    ] });
    assert_eq!(
        decode_in("id=1&live=false", &document, &schema),
        Ok(json!({ "id": 1, "live": false }))
    );
}

#[test]
fn ambiguous_or_broken_keys_are_malformed() {
    let schema = object(json!({ "a": { "type": "array", "items": object(json!({})) } }));
    for query in [
        "a=1&a=2",
        "a=1&a[0]=2",
        "a[0]=1&a[]=2",
        "a[0]=1&a[0]=2",
        "a[0]=1&a[0][b]=2",
        "a[][b]=1",
        "a[0",
        "a[0]b=1",
        "a[b[c]]=1",
        "[a]=1",
    ] {
        assert_eq!(decode(query, schema.clone()), Err(()), "{query}");
    }
}

#[test]
fn a_field_ignores_neighbours_that_share_its_prefix() {
    let schema = json!({ "type": "array", "items": { "type": "integer" } });
    let pairs = pairs("ids[]=1&ids_other[]=x&idsx=2");
    assert_eq!(
        decode_field(&pairs, "ids", &json!({}), &schema),
        Ok(Some(json!([1])))
    );
    assert_eq!(
        decode_field(&pairs, "absent", &json!({}), &schema),
        Ok(None)
    );
}

#[test]
fn hostile_nesting_is_bounded() {
    let deep = format!("a{}=1", "[a]".repeat(5_000));
    assert_eq!(decode(&deep, json!({})), Err(()));

    let cycle = json!({ "definitions": { "A": { "anyOf": [{ "$ref": "#/definitions/A" }] } } });
    assert_eq!(
        decode_in("a=1", &cycle, &json!({ "$ref": "#/definitions/A" })),
        Err(())
    );

    // Retrying one long value costs its length each time, not one step.
    let node = json!({ "type": "object", "required": ["missing"], "properties": {
        "a": { "anyOf": [
            { "$ref": "#/definitions/N" }, { "$ref": "#/definitions/N" }, { "type": "string" }
        ] }
    } });
    let document = json!({ "definitions": { "N": node } });
    let query = format!("a{}={}", "[a]".repeat(9), "x".repeat(200_000));
    assert_eq!(
        decode_in(&query, &document, &json!({ "$ref": "#/definitions/N" })),
        Err(())
    );

    // Every level offers two branches that both fail, so unbounded retries
    // would cost 2^30 steps.
    let node = json!({ "type": "object", "required": ["missing"], "properties": {
        "a": { "anyOf": [{ "$ref": "#/definitions/N" }, { "$ref": "#/definitions/N" }] }
    } });
    let document = json!({ "definitions": { "N": node } });
    let query = format!("a{}=1", "[a]".repeat(30));
    assert_eq!(
        decode_in(&query, &document, &json!({ "$ref": "#/definitions/N" })),
        Err(())
    );
}
