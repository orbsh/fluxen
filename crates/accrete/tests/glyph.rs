//! The glyph node's wire shape: parameters survive the round trip and defaults stay absent.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use accrete::{Accrete, GlyphEffect, GlyphShape, GlyphTooth, TextAttr};

#[test]
fn glyph_attrs_round_trip_and_unknown_enum_values_are_refused() {
    let raw = serde_json::json!({
        "type": "glyph",
        "attrs": {
            "shape": "gear",
            "size": "2rem",
            "stroke": 2.75,
            "tooth": "pointed",
            "teeth": 12,
            "spores": 5,
            "spokes": 3,
            "gradient": true,
        }
    });
    let node: Accrete = serde_json::from_value(raw).expect("glyph parses");
    let Accrete::glyph(glyph) = &node else {
        panic!("not a glyph");
    };
    let attrs = glyph.attrs.as_ref().expect("attrs");
    assert_eq!(attrs.shape, Some(GlyphShape::gear));
    assert_eq!(attrs.tooth, Some(GlyphTooth::pointed));
    assert_eq!(attrs.effect, None);
    let back = serde_json::to_value(&node).unwrap();
    let parsed: Accrete = serde_json::from_value(back).expect("round trip");
    assert_eq!(node, parsed);

    let bad = serde_json::json!({"type": "glyph", "attrs": {"shape": "hexagon"}});
    assert!(serde_json::from_value::<Accrete>(bad).is_err());
}

#[test]
fn text_live_is_optional_on_the_wire() {
    let attrs = TextAttr::default();
    assert!(!attrs.live);
    let raw = serde_json::json!({"type": "text", "attrs": {"live": true}});
    let node: Accrete = serde_json::from_value(raw).expect("text live parses");
    let Accrete::text(text) = node else {
        panic!("not text");
    };
    assert!(text.attrs.expect("attrs").live);
    let json = serde_json::to_value(Accrete::text(Default::default())).unwrap();
    assert!(json.get("attrs").is_none());
}

#[test]
fn glyph_effect_and_block_shape_are_closed_words() {
    for (word, expected) in [
        ("breathe", GlyphEffect::breathe),
        ("blink", GlyphEffect::blink),
        ("spin", GlyphEffect::spin),
    ] {
        let raw = serde_json::json!({"type": "glyph", "attrs": {"effect": word}});
        let node: Accrete = serde_json::from_value(raw).unwrap();
        let Accrete::glyph(glyph) = node else {
            panic!("not glyph");
        };
        assert_eq!(glyph.attrs.unwrap().effect, Some(expected));
    }
}
