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

fn tree(node: Accrete) -> accrete::Tree {
    match node {
        Accrete::tree(t) => t,
        other => panic!("expected tree, got {other:?}"),
    }
}

fn sample() -> serde_json::Value {
    json!({
        "type": "tree",
        "id": "org",
        "attrs": {
            "selector": "row",
            "indent": "1.5rem",
            "guides": true,
            "draggable": true,
            "deletable": true,
            "check": "$.bind.value.default",
            "collapsed": ["acme/old"]
        },
        "source": { "slot": "org.rows" },
        "sink": { "dest": "org.ops" },
        "children": [
            { "type": "entry", "attrs": { "selector": "row" }, "children": [
                { "type": "text", "source": { "default": "节点" } }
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
        t.source.as_ref().and_then(|s| s.slot.as_deref()),
        Some("org.rows")
    );
    assert_eq!(
        t.sink.as_ref().and_then(|s| s.dest.as_deref()),
        Some("org.ops")
    );
    let attrs = t.attrs.as_ref().unwrap();
    assert_eq!(attrs.indent.as_deref(), Some("1.5rem"));
    assert_eq!(attrs.check.as_deref(), Some("$.bind.value.default"));
    assert_eq!(attrs.collapsed.as_ref().map(Vec::len), Some(1));
    assert_eq!(t.children.as_ref().map(Vec::len), Some(1));
    assert_eq!(serde_json::to_value(&node).unwrap(), wire);
}

#[test]
fn a_bare_tree_serializes_without_the_optional_keys() {
    let wire = json!({ "type": "tree", "id": "t1", "source": { "slot": "rows" } });
    let node: Accrete = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(serde_json::to_value(&node).unwrap(), wire);
}

#[test]
fn the_tree_carries_its_own_identity() {
    // A tree is a node the world addresses (the uplink's `id`), so identity is on the node.
    let node: Accrete = serde_json::from_value(json!({
        "type": "tree", "id": "org", "source": { "slot": "rows" }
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
