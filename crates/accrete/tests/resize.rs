//! ADR 0113: frame edge resize is declared on the frame and stays a wire shape with defaults.

use accrete::Accrete;
use serde_json::json;

fn frame(node: serde_json::Value) -> accrete::Frame {
    match serde_json::from_value::<Accrete>(node).expect("decode frame") {
        Accrete::frame(f) => f,
        other => panic!("expected frame, got {other:?}"),
    }
}

#[test]
fn a_resize_edge_round_trips_with_bounds() {
    let node = json!({
        "type": "frame",
        "attrs": { "resize": { "edge": "top", "min": 120, "max": 700 } },
        "children": []
    });
    let f = frame(node.clone());
    let resize = f.attrs.as_ref().and_then(|a| a.resize.as_ref()).expect("resize");
    assert_eq!(resize.edge, accrete::ResizeEdge::Top);
    assert_eq!(resize.min, Some(120.0));
    assert_eq!(resize.max, Some(700.0));
    let back = serde_json::to_value(Accrete::frame(f)).unwrap();
    assert_eq!(back["attrs"]["resize"]["edge"], "top");
    assert_eq!(back["attrs"]["resize"]["min"], 120.0);
}

#[test]
fn resize_defaults_to_the_top_edge_and_omits_absent_bounds() {
    let f = frame(json!({ "type": "frame", "attrs": { "resize": {} }, "children": [] }));
    let resize = f.attrs.as_ref().and_then(|a| a.resize.as_ref()).expect("resize");
    assert_eq!(resize.edge, accrete::ResizeEdge::Top);
    let back = serde_json::to_value(Accrete::frame(f)).unwrap();
    assert_eq!(back["attrs"]["resize"], json!({ "edge": "top" }));
}

#[test]
fn a_frame_without_resize_keeps_the_field_off_the_wire() {
    let f = frame(json!({ "type": "frame", "children": [] }));
    assert!(f.attrs.as_ref().and_then(|a| a.resize.as_ref()).is_none());
    let back = serde_json::to_value(Accrete::frame(f)).unwrap();
    assert!(back.get("attrs").and_then(|a| a.get("resize")).is_none());
}
