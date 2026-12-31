//! ADR 0111: `tag` is a path-valued component with an options channel and add/delete sink.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::Accrete;
use serde_json::json;

fn tag(node: Accrete) -> accrete::Tag {
    match node {
        Accrete::tag(t) => t,
        other => panic!("expected tag, got {other:?}"),
    }
}

fn sample() -> serde_json::Value {
    json!({
        "type": "tag",
        "id": "task:t1:tag:tree1",
        "attrs": {
            "class": ["is-compact"],
            "placeholder": "＋",
            "leaf_only": true,
            "clearable": true
        },
        "slot": {
            "value": { "name": "jobs.tag.value.t1.tree1", "default": [[1, "团队"]] },
            "options": { "name": "jobs.tag.menu.t1.tree1" }
        },
        "dest": { "value": { "name": "jobs.ops" } }
    })
}

#[test]
fn the_whole_tag_shape_round_trips() {
    let wire = sample();
    let node: Accrete = serde_json::from_value(wire.clone()).unwrap();
    let t = tag(node.clone());
    assert_eq!(t.id.as_deref(), Some("task:t1:tag:tree1"));
    assert_eq!(
        t.value_sink().as_ref().and_then(|s| s.name.as_deref()),
        Some("jobs.ops")
    );
    assert_eq!(
        t.options_source().and_then(|s| s.name),
        Some("jobs.tag.menu.t1.tree1".into())
    );
    assert_eq!(serde_json::to_value(&node).unwrap(), wire);
}

#[test]
fn a_minimal_tag_omits_optional_keys() {
    let wire = json!({ "type": "tag", "id": "t1", "slot": { "value": { "default": [] } } });
    let node: Accrete = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(&node).unwrap(), wire);
}

#[test]
fn a_patch_lands_on_the_path_value() {
    let mut node: Accrete = serde_json::from_value(sample()).unwrap();
    node.replace_at("/slot/value/default", json!([[1, "团队"], [2, "设计"]]))
        .unwrap();
    let t = tag(node);
    let value = t
        .value_source()
        .and_then(|s| s.default)
        .map(|value: accrete::Value| accrete::json::to_value(&value))
        .unwrap();
    assert_eq!(value, json!([[1, "团队"], [2, "设计"]]));
}

#[test]
fn unknown_keys_are_refused() {
    let bad = json!({ "type": "tag", "id": "t1", "mode": "multi" });
    assert!(serde_json::from_value::<Accrete>(bad).is_err());
    assert_eq!(sample().get("type").and_then(|v| v.as_str()), Some("tag"));
}
