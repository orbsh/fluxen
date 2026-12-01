//! A `None` that the node has no meaning for must not ride the wire as `null` (the
//! sibling `Option` fields already skip). Decoders already tolerate a missing field.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::{Button, ForceGraphStyle, Input};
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
    assert!(
        !serde_json::to_string(&ForceGraphStyle::default())
            .unwrap()
            .contains("link_strength"),
        "link_strength should not serialize as null"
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
    assert!(serde_json::from_value::<ForceGraphStyle>(json!({})).is_ok());
}
