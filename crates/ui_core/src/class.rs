//! Component class tokens (ADR 0091, ADR 0093).
//!
//! `--<wire name>--` marks the component root, `_` separates the component's own words (base
//! noun, node id, semantic tokens) from the shared trait vocabulary, and `__` separates the
//! component-generated classes from consumer classes.
//!
//! An element's class list reads `--frame-- frame f1 _ flex col __ page-class`: marker first
//! (which component this DOM element is), then the component's own words (state — dimension,
//! direction, sub-widget kind), then `_`, then the trait words a page could write itself, then
//! `__`, then external classes. `_` and `__` are emitted even when their region is empty, so
//! the shape is stable and a parser splits at the first `_` and the first `__`.

use accrete::AccreteOps;
use accrete::classify::Classify;

/// The separator token between the component's own words and the shared trait vocabulary.
pub const STATE_SEP: &str = "_";

/// The separator token between component-generated and consumer-supplied classes.
pub const SEP: &str = "__";

fn push_words(out: &mut String, words: &str) {
    for word in words.split_whitespace() {
        out.push(' ');
        out.push_str(word);
    }
}

fn push_external(out: &mut String, classes: &[String]) {
    for class in classes {
        if !class.is_empty() {
            out.push(' ');
            out.push_str(class);
        }
    }
}

/// A component root class list: `--name-- own _ traits __ external`.
pub fn component_class(component: &str, own: &str, traits: &str, external: &[String]) -> String {
    let mut out = format!("--{component}--");
    push_words(&mut out, own);
    out.push(' ');
    out.push_str(STATE_SEP);
    push_words(&mut out, traits);
    out.push(' ');
    out.push_str(SEP);
    push_external(&mut out, external);
    out
}

/// A component root that does not accept external classes: `--name-- own _ traits`.
pub fn root_class(component: &str, own: &str, traits: &str) -> String {
    let mut out = format!("--{component}--");
    push_words(&mut out, own);
    out.push(' ');
    out.push_str(STATE_SEP);
    push_words(&mut out, traits);
    out
}

/// An element inside a component that accepts external classes (a hole's control, a field box):
/// `own _ traits __ external`; no component marker.
pub fn inner_class(own: &str, traits: &str, external: &[String]) -> String {
    let mut out = own.split_whitespace().collect::<Vec<_>>().join(" ");
    if !out.is_empty() {
        out.push(' ');
    }
    out.push_str(STATE_SEP);
    push_words(&mut out, traits);
    out.push(' ');
    out.push_str(SEP);
    push_external(&mut out, external);
    out
}

/// The consumer classes on a node's `attrs.class`.
pub fn external_classes(accrete: &impl AccreteOps) -> Vec<String> {
    accrete
        .borrow_attrs()
        .and_then(|attrs| attrs.get_class().clone())
        .unwrap_or_default()
}

/// The shared vertical-cell trait (`col`): the component's declared default orientation, unless
/// its attrs carry `horizontal: true`. The declaration lives on the component type
/// (`AccreteOps::default_col`), not in a renderer-side list of type names.
pub fn common_traits<T: Classify + AccreteOps>(accrete: &T, traits: &mut Vec<String>) {
    let mut vertical = accrete.default_col();
    if let Some(attrs) = accrete.borrow_attrs() {
        if attrs.is_horizontal() {
            vertical = false;
        }
    }
    if vertical {
        traits.push("col".to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use accrete::Accrete;

    #[test]
    fn col_follows_the_component_metadata_and_horizontal_override() {
        let frame: Accrete = serde_json::from_value(serde_json::json!({"type":"frame"})).unwrap();
        let mut traits = vec![];
        common_traits(&frame, &mut traits);
        assert!(traits.iter().any(|c| c == "col"));

        let row: Accrete = serde_json::from_value(serde_json::json!({
            "type": "frame", "attrs": {"horizontal": true}
        }))
        .unwrap();
        let mut traits = vec![];
        common_traits(&row, &mut traits);
        assert!(!traits.iter().any(|c| c == "col"));

        let tiles: Accrete = serde_json::from_value(serde_json::json!({"type":"tiles"})).unwrap();
        let mut traits = vec![];
        common_traits(&tiles, &mut traits);
        assert!(!traits.iter().any(|c| c == "col"));
    }

    #[test]
    fn marker_own_state_separator_traits_external() {
        assert_eq!(
            component_class("frame", "frame f1", "flex col", &["page".into()]),
            "--frame-- frame f1 _ flex col __ page"
        );
        assert_eq!(
            component_class("tiles", "tiles d2", "grid", &[]),
            "--tiles-- tiles d2 _ grid __"
        );
        // Empty regions keep both separators, so the shape is stable.
        assert_eq!(
            component_class("image", "image", "", &[]),
            "--image-- image _ __"
        );
        assert_eq!(root_class("input", "input rough-host", ""), "--input-- input rough-host _");
        assert_eq!(
            inner_class("input", "is-shadow flex", &["hole".into()]),
            "input _ is-shadow flex __ hole"
        );
        assert_eq!(inner_class("input-inner", "", &[]), "input-inner _ __");
    }
}
