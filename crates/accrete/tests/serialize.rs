//! A `None` that the node has no meaning for must not ride the wire as `null` (the
//! sibling `Option` fields already skip). Decoders already tolerate a missing field.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::{Button, Input, Link, Upload};
use serde_json::json;

#[test]
fn a_none_id_or_strength_is_absent_from_the_wire() {
    assert!(
        !serde_json::to_string(&Button::default())
            .unwrap()
            .contains("\"id\""),
        "Button id should not serialize as null"
    );
    assert!(
        !serde_json::to_string(&Input::default())
            .unwrap()
            .contains("\"id\""),
        "Input id should not serialize as null"
    );
}

#[test]
fn a_present_value_still_rides_the_wire() {
    let b = Button {
        id: Some("x".into()),
        ..Default::default()
    };
    assert!(serde_json::to_string(&b).unwrap().contains("\"id\":\"x\""));
}

#[test]
fn the_sparse_forms_still_decode() {
    assert!(serde_json::from_value::<Button>(json!({})).is_ok());
    assert!(serde_json::from_value::<Input>(json!({})).is_ok());
}

#[test]
fn label_controls_carry_children_and_omit_the_absent_field() {
    let tree = json!([{"type": "text", "source": {"default": "label"}}]);
    let button: Button = serde_json::from_value(json!({"children": tree})).unwrap();
    let link: Link = serde_json::from_value(json!({"children": tree})).unwrap();
    let upload: Upload = serde_json::from_value(json!({"children": tree})).unwrap();
    assert_eq!(button.children.as_ref().map(Vec::len), Some(1));
    assert_eq!(link.children.as_ref().map(Vec::len), Some(1));
    assert_eq!(upload.children.as_ref().map(Vec::len), Some(1));
    assert!(
        !serde_json::to_string(&Button::default())
            .unwrap()
            .contains("children")
    );
    assert!(
        !serde_json::to_string(&Link::default())
            .unwrap()
            .contains("children")
    );
    assert!(
        !serde_json::to_string(&Upload::default())
            .unwrap()
            .contains("children")
    );
}
