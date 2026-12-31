//! ADR 0115 §5: `chips` is a display-only string-array value; remove/add chrome belongs to the
//! shaped loom staging area.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::Accrete;
use serde_json::json;

fn chips(node: Accrete) -> accrete::Chips {
    match node {
        Accrete::chips(c) => c,
        other => panic!("expected chips, got {other:?}"),
    }
}

#[test]
fn chips_round_trips_its_string_array_value_and_part() {
    let wire = json!({
        "type": "chips",
        "id": "tags",
        "attrs": {"class": ["is-compact"], "role": "tag", "part": -1},
        "slot": {"value": {"name": "selected", "default": ["rust", "wasm"]}}
    });
    let node: Accrete = serde_json::from_value(wire.clone()).unwrap();
    let c = chips(node.clone());
    assert_eq!(c.id.as_deref(), Some("tags"));
    assert_eq!(c.part(), -1);
    assert_eq!(
        c.value_source().as_ref().and_then(|s| s.default.clone()),
        Some(accrete::Value::List(vec![
            accrete::Value::Str("rust".into()),
            accrete::Value::Str("wasm".into()),
        ]))
    );
    assert_eq!(serde_json::to_value(&node).unwrap(), wire);
}

#[test]
fn chips_defaults_part_to_zero_and_omits_absent_keys() {
    let wire = json!({"type": "chips", "slot": {"value": {"default": "solo"}}});
    let node: Accrete = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(chips(node.clone()).part(), 0);
    assert_eq!(serde_json::to_value(&node).unwrap(), wire);
}

#[test]
fn chips_refuses_a_part_outside_minus_one_to_one() {
    for bad in [-2, 2] {
        let r: Result<Accrete, _> = serde_json::from_value(json!({
            "type": "chips",
            "attrs": {"part": bad}
        }));
        assert!(r.is_err(), "part {bad} must be refused");
    }
    for good in [-1, 0, 1] {
        let r: Result<Accrete, _> = serde_json::from_value(json!({
            "type": "chips",
            "attrs": {"part": good}
        }));
        assert!(r.is_ok(), "part {good} must decode");
    }
}

#[test]
fn chips_refuses_an_unknown_attr_key() {
    let r: Result<Accrete, _> = serde_json::from_value(json!({
        "type": "chips",
        "attrs": {"dest": {"remove": {"name": "x"}}}
    }));
    assert!(r.is_err(), "chips attrs are closed");
}
