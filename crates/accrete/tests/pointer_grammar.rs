//! RFC 6901 pointer grammar (ADR 0005): an array index is `0` or `[1-9][0-9]*`, `~` must be followed by
//! `0` or `1`, and the empty pointer is the whole document on read while a write has no segment to land on.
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
            {"type": "text", "source": {"default": "a"}},
            {"type": "text", "source": {"default": "b"}},
            {"type": "text", "source": {"default": "c"}},
            {"type": "text", "source": {"default": "d"}}
        ]
    }))
    .unwrap()
}

#[test]
fn the_empty_pointer_reads_the_whole_node() {
    let a = four_children();
    let whole = a.get_at("").unwrap();
    assert_eq!(whole["children"][3]["source"]["default"], json!("d"));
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
fn an_index_with_a_leading_zero_is_a_parse_error_not_index_three() {
    let a = four_children();
    assert_eq!(a.get_at("/children/3/source/default").unwrap(), json!("d"));
    assert!(
        a.get_at("/children/03/source/default").is_err(),
        "`03` is a producer typo, not index 3"
    );
    assert!(a.get_at("/children/+1/source/default").is_err());
    assert!(a.get_at("/children/-1/source/default").is_err());
}

#[test]
fn a_tilde_must_be_followed_by_0_or_1() {
    let a = four_children();
    assert!(
        a.get_at("/children/~2").is_err(),
        "a stray escape is a parse error"
    );
}
