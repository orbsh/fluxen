//! ADR 0092: a component declares its default orientation on its own type; the renderer queries
//! `AccreteOps::default_col` instead of keeping a list of component type names.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_in_result,
    clippy::panic_in_result_fn
)]

use accrete::{
    Accrete, AccreteOps, Button, Entry, Frame, Input, Link, Loom, Path, Picker, Svg, Text, Tiles,
    TreeView, Upload,
};

#[test]
fn default_col_is_declared_on_the_component_types() {
    assert!(Frame::default().default_col());
    assert!(Entry::default().default_col());
    assert!(Text::default().default_col());
    assert!(Picker::default().default_col());
    assert!(TreeView::default().default_col());

    assert!(!Tiles::default().default_col());
    assert!(!Loom::default().default_col());
    assert!(!Input::default().default_col());
    assert!(!Button::default().default_col());
    assert!(!Link::default().default_col());
    assert!(!Svg::default().default_col());
    assert!(!Path::default().default_col());
    assert!(!Upload::default().default_col());
}

#[test]
fn accrete_enum_forwards_the_metadata() {
    let frame: Accrete = serde_json::from_value(serde_json::json!({"type": "frame"})).unwrap();
    let tiles: Accrete = serde_json::from_value(serde_json::json!({"type": "tiles"})).unwrap();
    let picker: Accrete = serde_json::from_value(serde_json::json!({"type": "picker"})).unwrap();
    assert!(frame.default_col());
    assert!(!tiles.default_col());
    assert!(picker.default_col());
}
