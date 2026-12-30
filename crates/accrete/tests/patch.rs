//! Patch semantics: JSON Pointer (RFC 6901) addressing in the Value domain.
//!
//! Locks the ADR 0005 contract: patches address wire field names (the shape
//! external producers see), `replace_at` swaps the pointed value, `append_at`
//! extends strings / pushes into arrays, and any write that violates the
//! Accrete wire type is rejected atomically (node unchanged).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::{Accrete, AccreteOps};
use serde_json::{Value, json};

fn accrete(js: Value) -> Accrete {
    serde_json::from_value(js).expect("valid accrete json")
}

fn row() -> Accrete {
    accrete(json!({
        "type": "text", "id": "a1",
        "slot": { "value": { "default": "hello" } }
    }))
}

fn default_of(b: &Accrete) -> Value {
    accrete::json::to_value(
        &b.value_source()
            .and_then(|x| x.default)
            .unwrap(),
    )
}

#[test]
fn replace_deep_value() {
    let mut b = row();
    b.replace_at("/slot/value/default", json!("bye"))
        .expect("patch");
    assert_eq!(default_of(&b), json!("bye"));
}

#[test]
fn replace_attrs_field() {
    let mut b = accrete(json!({
        "type": "frame",
        "attrs": { "class": ["a"], "horizontal": false },
        "children": [ { "type": "text", "attrs": { "format": "md" } } ]
    }));
    // attrs class swap — impossible under the old positional merge
    b.replace_at("/attrs/class", json!(["x", "y"]))
        .expect("patch attrs");
    let v = serde_json::to_value(&b).unwrap();
    assert_eq!(v["attrs"]["class"], json!(["x", "y"]), "class replaced");
    // deep child path: address into a child subtree
    b.replace_at("/children/0/attrs/format", json!("html"))
        .expect("patch deep");
    let v = serde_json::to_value(&b).unwrap();
    assert_eq!(v["children"][0]["attrs"]["format"], json!("html"));
}

#[test]
fn append_string_value() {
    let mut b = row();
    b.append_at("/slot/value/default", json!(", world"))
        .expect("append token");
    assert_eq!(default_of(&b), json!("hello, world"));
}

#[test]
fn append_non_string_to_string_is_refused() {
    // A token stream accumulates strings; a non-string token is a producer error.
    // It must not silently replace what was accumulated (ADR 0005's Concat lineage):
    // appending 42 to "hello" used to yield "42", losing the stream.
    let mut b = row();
    assert!(b.append_at("/slot/value/default", json!(42)).is_err());
    assert_eq!(
        default_of(&b),
        json!("hello"),
        "the accumulated string survives a refused token"
    );
}

#[test]
fn append_array_value() {
    // A literal list channel: no slot, `default` is the array itself.
    let mut b = accrete(json!({
        "type": "picker",
        "slot": { "options": { "default": ["a"] } }
    }));
    b.append_at("/slot/options/default", json!("b"))
        .expect("append into array");
    assert_eq!(b.get_at("$.slot.options.default").unwrap(), json!(["a", "b"]));
}

#[test]
fn path_miss_is_error() {
    let mut b = row();
    assert!(b.replace_at("/slot/value/nope/default", json!(1)).is_err());
    assert!(b.replace_at("/children/0", json!(1)).is_err());
    // node untouched after misses
    assert_eq!(default_of(&b), json!("hello"));
}

#[test]
fn type_violation_rolls_back() {
    // attrs.class is Vec<String> — a non-array must fail deserialize and
    // leave the node exactly as it was (atomicity via the type system).
    let mut b = accrete(json!({
        "type": "frame",
        "attrs": { "class": ["keep"] },
    }));
    assert!(b.replace_at("/attrs/class", json!("not-an-array")).is_err());
    let v = serde_json::to_value(&b).unwrap();
    assert_eq!(v["attrs"]["class"], json!(["keep"]));
}

#[test]
fn patching_the_row_id() {
    let mut b = row();
    b.replace_at("/id", json!("a2")).expect("id patch");
    assert_eq!(b.get_id().as_deref(), Some("a2"));
}
