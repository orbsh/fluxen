//! ADR 0089: one container `frame` with optional head, explicit open state and place.
//! Every shape goes through the real codec round trip — the wire is the contract.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::Accrete;

fn roundtrip(src: &str) -> Accrete {
    let a: Accrete = serde_json::from_str(src).expect("decode");
    let back = serde_json::to_string(&a).expect("encode");
    let b: Accrete = serde_json::from_str(&back).expect("re-decode");
    assert_eq!(a, b, "round-trip changed the node: {back}");
    b
}

#[test]
fn viewport_bound_roundtrip() {
    roundtrip(
        r##"{"type":"frame","id":"login_layer","attrs":{"place":"viewport","dismiss":true},
             "open":{"slot":"login_modal","scope":"local"},
             "children":[{"type":"text","slot": {"value": {"default":"hi"}}}]}"##,
    );
    roundtrip(
        r#"{"type":"frame","id":"modal","attrs":{"place":"viewport"},
            "open":{"slot":"notice"},"children":[]}"#,
    );
    // Head is separate from body and never replaced by source.
    roundtrip(
        r#"{"type":"frame","head":{"type":"text","slot": {"value": {"default":"Advanced"}}},
            "open":{"toggle":false},
            "children":[{"type":"text","slot": {"value": {"default":"body"}}}]}"#,
    );
    // A headed always-open frame is the field shell; open: true is fixed like absent.
    roundtrip(
        r#"{"type":"frame","head":{"type":"text","slot": {"value": {"default":"Email"}}},
            "children":[{"type":"input","tag":"email"}]}"#,
    );
    roundtrip(
        r#"{"type":"frame","open":true,"children":[{"type":"text","slot": {"value": {"default":"x"}}}]}"#,
    );
}

#[test]
fn panel_is_not_a_word_any_more() {
    let err = serde_json::from_str::<Accrete>(r#"{"type":"panel","attrs":{"place":"viewport"}}"#)
        .expect_err("panel 应当解码失败");
    assert!(err.to_string().contains("unknown variant"), "{err}");

    let err = serde_json::from_str::<Accrete>(r#"{"type":"float","attrs":{"top":"1rem"}}"#)
        .expect_err("float 应当解码失败");
    assert!(err.to_string().contains("unknown variant"), "{err}");

    let p = roundtrip(
        r#"{"type":"frame","attrs":{"place":"viewport","right":"1rem","top":"1rem"},
            "open":{"slot":"notice"},"children":[]}"#,
    );
    let back = serde_json::to_value(&p).expect("to_value").to_string();
    assert!(
        back.contains("\"right\"") && back.contains("\"top\""),
        "{back}"
    );
}
