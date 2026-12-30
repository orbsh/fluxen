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
fn picker_roles_roundtrip() {
    let src = r#"{
        "type": "picker",
        "tag": "cmd",
        "slot": {
            "value": {"name": "cmd.value"},
            "options": {"name": "cmd.rows"}
        },
        "roles": [
            {"type": "frame", "attrs": {"class": ["menu-row"]}, "children": [
                {"type": "picker", "attrs": {"class": ["menu-main"]}},
                {"type": "text", "slot": {"value": {"default": "..."}}}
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
    assert_eq!(p.roles.as_ref().map(Vec::len), Some(1));
    let items = serde_json::to_value(&a).expect("to_value");
    assert!(items["roles"][0]["children"][0]["type"] == "picker");
}

#[test]
fn picker_without_roles_keeps_the_old_wire_shape() {
    let src = r#"{"type":"picker","tag":"cmd","slot":{"options":{"name":"rows"}}}"#;
    let a: Accrete = serde_json::from_str(src).expect("decode");
    let v = serde_json::to_value(&a).expect("to_value");
    assert!(v.get("roles").is_none(), "absent roles must stay absent: {v}");
}
