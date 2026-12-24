//! ADR 0090: picker menu rows can carry `items` row templates with a picker hole.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::Accrete;

#[test]
fn picker_items_roundtrip() {
    let src = r#"{
        "type": "picker",
        "tag": "cmd",
        "source": {"slot": "cmd.value"},
        "options": {"slot": "cmd.rows"},
        "items": [
            {"type": "frame", "attrs": {"class": ["menu-row"]}, "children": [
                {"type": "picker", "attrs": {"class": ["menu-main"]}},
                {"type": "text", "source": {"default": "..."}}
            ]}
        ]
    }"#;
    let a: Accrete = serde_json::from_str(src).expect("decode");
    let back = serde_json::to_string(&a).expect("encode");
    let b: Accrete = serde_json::from_str(&back).expect("re-decode");
    assert_eq!(a, b);
    let Accrete::picker(p) = &a else {
        panic!("expected a picker");
    };
    assert_eq!(p.items.as_ref().map(Vec::len), Some(1));
    let items = serde_json::to_value(&a).expect("to_value");
    assert!(items["items"][0]["children"][0]["type"] == "picker");
}

#[test]
fn picker_without_items_keeps_the_old_wire_shape() {
    let src = r#"{"type":"picker","tag":"cmd","options":{"slot":"rows"}}"#;
    let a: Accrete = serde_json::from_str(src).expect("decode");
    let v = serde_json::to_value(&a).expect("to_value");
    assert!(v.get("items").is_none(), "absent items must stay absent: {v}");
}
