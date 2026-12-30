//! ADR 0063: `tree` is a node editor, not a layout.
//!
//! Locks the wire shape: rows are list items whose `id` is a path, structure comes from that
//! prefix, and the structural gestures leave through `sink`. Expansion is browser state, so it has
//! no channel here.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::{Accrete, AccreteOps};
use serde_json::json;

fn tree(node: Accrete) -> accrete::Tiles {
    match node {
        Accrete::tiles(t) => t,
        other => panic!("expected tiles, got {other:?}"),
    }
}

fn sample() -> serde_json::Value {
    json!({
        "type": "tiles",
        "id": "org",
        "attrs": {
            "tree": true,
            "role": "row",
            "indent": "1.5rem",
            "guides": true,
            "draggable": true,
            "deletable": true,
            "check": "$.bind.value.default",
            "collapsed": ["acme/old"]
        },
        "slot": { "value": { "name": "org.rows" } },
        "dest": { "move": { "name": "org.ops" }, "delete": { "name": "org.ops" }, "check": { "name": "org.ops" } },
        "children": [
            { "type": "entry", "attrs": { "role": "row" }, "children": [
                { "type": "text", "slot": {"value": { "default": "节点" }} }
            ]}
        ]
    })
}

#[test]
fn the_whole_shape_decodes_and_round_trips() {
    let wire = sample();
    let node: Accrete = serde_json::from_value(wire.clone()).unwrap();
    let t = tree(node.clone());
    assert_eq!(t.id.as_deref(), Some("org"));
    assert_eq!(
        t.value_source().and_then(|s| s.slot),
        Some("org.rows".into())
    );
    for event in ["move", "delete", "check"] {
        assert_eq!(
            t.dest.as_ref().and_then(|m| m.to_sink(event)).and_then(|s| s.dest),
            Some("org.ops".into()),
            "missing dest key {event}"
        );
    }
    let attrs = t.attrs.as_ref().unwrap();
    assert_eq!(attrs.indent.as_deref(), Some("1.5rem"));
    assert_eq!(attrs.check.as_deref(), Some("$.bind.value.default"));
    assert_eq!(attrs.collapsed.as_ref().map(Vec::len), Some(1));
    assert_eq!(t.children.as_ref().map(Vec::len), Some(1));
    assert_eq!(serde_json::to_value(&node).unwrap(), wire);
}

#[test]
fn a_bare_tree_serializes_without_the_optional_keys() {
    let wire = json!({ "type": "tiles", "attrs": { "tree": true }, "id": "t1", "slot": { "value": { "name": "rows" } } });
    let node: Accrete = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(&node).unwrap(), wire);
}

#[test]
fn the_tree_carries_its_own_identity() {
    // A tree is a node the world addresses (the uplink's `id`), so identity is on the node.
    let node: Accrete = serde_json::from_value(json!({
        "type": "tiles", "attrs": { "tree": true }, "id": "org", "slot": { "value": { "name": "rows" } }
    }))
    .unwrap();
    assert_eq!(node.get_id().as_deref(), Some("org"));
}

#[test]
fn a_patch_lands_on_the_attributes() {
    let mut node: Accrete = serde_json::from_value(sample()).unwrap();
    node.replace_at("/attrs/indent", json!("2rem")).unwrap();
    assert_eq!(
        tree(node).attrs.and_then(|a| a.indent).as_deref(),
        Some("2rem")
    );
}

#[test]
fn a_patch_of_the_wrong_type_is_rejected() {
    let mut node: Accrete = serde_json::from_value(sample()).unwrap();
    assert!(node.replace_at("/attrs/indent", json!(3)).is_err());
}

#[test]
fn the_retired_tree_wire_type_is_refused() {
    let err = serde_json::from_value::<Accrete>(json!({ "type": "tree", "slot": { "value": { "name": "rows" } } }));
    assert!(err.is_err(), "ADR 0115: tree is a tiles mode, not a node type");
}
