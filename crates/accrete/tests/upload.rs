//! ADR 0074: `upload` is a field node — wire shape, defaults and refusal of unknown keys.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::Accrete;
use serde_json::json;

fn decode(v: serde_json::Value) -> Accrete {
    serde_json::from_value(v).expect("decode")
}

#[test]
fn an_upload_is_a_tagged_field_with_defaults() {
    let a = decode(json!({"type": "upload", "tag": "avatar"}));
    let Accrete::upload(u) = a else {
        panic!("expected upload")
    };
    assert_eq!(u.tag.as_deref(), Some("avatar"));
    assert!(!u.multiple);
    assert_eq!(u.accept, None);
    assert_eq!(u.source, None);
}

#[test]
fn multiple_and_accept_are_optional_on_the_wire() {
    let a = decode(json!({
        "type": "upload",
        "tag": "docs",
        "accept": "application/pdf",
        "multiple": true
    }));
    let Accrete::upload(u) = a else {
        panic!("expected upload")
    };
    assert!(u.multiple);
    assert_eq!(u.accept.as_deref(), Some("application/pdf"));
    let back = serde_json::to_value(u).expect("encode");
    assert_eq!(back["multiple"], true);
    assert_eq!(back["accept"], "application/pdf");
    let plain =
        serde_json::to_value(decode(json!({"type": "upload", "tag": "a"}))).expect("encode");
    assert!(plain.get("multiple").is_none(), "false stays off the wire");
}

#[test]
fn an_upload_field_refuses_unknown_keys_including_a_sink() {
    assert!(
        serde_json::from_value::<Accrete>(
            json!({"type": "upload", "tag": "a", "sink": {"dest": "x"}})
        )
        .is_err(),
        "a field has no exit of its own"
    );
}
