//! RFC 6901 pointer grammar stays with `patch` writes (ADR 0005, ADR 0106): structural paths keep
//! `/`; an array index is `0` or `[1-9][0-9]*`, `~` must be followed by `0` or `1`, and a write has
//! no segment to land on for the empty pointer. Data paths (`get_at`) use `$.a.b` instead and are
//! covered in `bind_routing.rs` and the `path` unit tests.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::Accrete;
use serde_json::json;

fn four_children() -> Accrete {
    serde_json::from_value(json!({
        "type": "frame",
        "children": [
            {"type": "text", "slot": {"value": {"default": "a"}}},
            {"type": "text", "slot": {"value": {"default": "b"}}},
            {"type": "text", "slot": {"value": {"default": "c"}}},
            {"type": "text", "slot": {"value": {"default": "d"}}}
        ]
    }))
    .unwrap()
}

#[test]
fn an_empty_pointer_is_refused_on_write() {
    let mut a = four_children();
    assert!(
        a.replace_at("", json!({})).is_err(),
        "the whole-node write is `set`, not a pointer"
    );
}

#[test]
fn a_pointer_write_replaces_the_named_value() {
    let mut a = four_children();
    a.replace_at("/children/3/slot/value/default", json!("d2")).unwrap();
    assert_eq!(a.get_at("$.children.3.slot.value.default").unwrap(), json!("d2"));
}

#[test]
fn an_index_with_a_leading_zero_is_a_parse_error_not_index_three() {
    let mut a = four_children();
    a.replace_at("/children/3/slot/value/default", json!("d")).unwrap();
    assert!(
        a.replace_at("/children/03/slot/value/default", json!("x")).is_err(),
        "`03` is a producer typo, not index 3"
    );
    assert!(a.replace_at("/children/+1/slot/value/default", json!("x")).is_err());
    assert!(a.replace_at("/children/-1/slot/value/default", json!("x")).is_err());
}

#[test]
fn a_tilde_must_be_followed_by_0_or_1() {
    let mut a = four_children();
    assert!(
        a.replace_at("/children/~2", json!(1)).is_err(),
        "a stray escape is a parse error"
    );
}
