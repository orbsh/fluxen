//! A `None` that the node has no meaning for must not ride the wire as `null` (the
//! sibling `Option` fields already skip). Decoders already tolerate a missing field.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::{Accrete, Button, Input, Link, Upload};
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

/// ADR 0082: an input carries inline content inside its box; the field is `deny_unknown_fields`, so
/// the wire shape is the only way in, and an absent `children` stays off the wire.
#[test]
fn an_input_carries_inline_children_and_omits_the_absent_field() {
    let tree = json!([{"type": "text", "source": {"default": "tag"}}]);
    let input: Input = serde_json::from_value(json!({"children": tree})).unwrap();
    assert_eq!(input.children.as_ref().map(Vec::len), Some(1));
    assert!(
        !serde_json::to_string(&Input::default())
            .unwrap()
            .contains("children")
    );
}

/// ADR 0082: the dead `children` field on `Picker` is gone — a picker frame that still carries one
/// is refused instead of being decoded and drawn as nothing.
#[test]
fn a_picker_no_longer_takes_children() {
    for wire in [
        json!({"type": "picker", "children": []}),
        json!({"type": "picker", "children": [{"type": "text", "source": {"default": "x"}}]}),
    ] {
        let err = serde_json::from_value::<Accrete>(wire).unwrap_err();
        assert!(
            err.to_string().contains("unknown field `children`"),
            "{err}"
        );
    }
}
