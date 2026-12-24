//! Component class tokens: `--<wire name>--` marks the component root, `__` marks the boundary
//! where consumer classes start (ADR 0091).
//!
//! A root class list reads `--frame-- frame flex col __ page-class`: marker first (which component
//! this DOM element is), then the component's own classes, then the separator, then external
//! classes. The separator is emitted on every element that accepts external classes, even when the
//! external list is empty, so the extension point is visible in the class attribute.

use accrete::AccreteOps;
use accrete::classify::Classify;

/// The separator token between component-generated and consumer-supplied classes.
pub const SEP: &str = "__";

fn push_classes(out: &mut String, classes: &[String]) {
    for class in classes {
        if !class.is_empty() {
            out.push(' ');
            out.push_str(class);
        }
    }
}

/// A component root class list with the marker first: `--name-- internal __ external`.
pub fn component_class(component: &str, internal: &str, external: &[String]) -> String {
    let mut out = format!("--{component}--");
    if !internal.is_empty() {
        out.push(' ');
        out.push_str(internal);
    }
    out.push(' ');
    out.push_str(SEP);
    push_classes(&mut out, external);
    out
}

/// A component root that does not accept external classes: marker first, internal classes after.
pub fn root_class(component: &str, internal: &str) -> String {
    let mut out = format!("--{component}--");
    if !internal.is_empty() {
        out.push(' ');
        out.push_str(internal);
    }
    out
}

/// An element inside a component that accepts external classes (a hole's control, a field box):
/// internal classes, the separator, external classes; no component marker.
pub fn inner_class(internal: &str, external: &[String]) -> String {
    let mut out = String::new();
    if !internal.is_empty() {
        out.push_str(internal);
    }
    if !out.is_empty() {
        out.push(' ');
    }
    out.push_str(SEP);
    push_classes(&mut out, external);
    out
}

/// The consumer classes on a node's `attrs.class`.
pub fn external_classes(accrete: &impl AccreteOps) -> Vec<String> {
    accrete
        .borrow_attrs()
        .and_then(|attrs| attrs.get_class().clone())
        .unwrap_or_default()
}

/// The shared vertical-cell class (`col`): the component's declared default orientation, unless
/// its attrs carry `horizontal: true`. The declaration lives on the component type
/// (`AccreteOps::default_col`), not in a renderer-side list of type names.
pub fn common_internal<T: Classify + AccreteOps>(accrete: &T, internal: &mut Vec<String>) {
    let mut vertical = accrete.default_col();
    if let Some(attrs) = accrete.borrow_attrs() {
        if attrs.is_horizontal() {
            vertical = false;
        }
    }
    if vertical {
        internal.push("col".to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use accrete::Accrete;

    #[test]
    fn col_follows_the_component_metadata_and_horizontal_override() {
        let frame: Accrete = serde_json::from_value(serde_json::json!({"type":"frame"})).unwrap();
        let mut internal = vec![];
        common_internal(&frame, &mut internal);
        assert!(internal.iter().any(|c| c == "col"));

        let row: Accrete = serde_json::from_value(serde_json::json!({
            "type": "frame", "attrs": {"horizontal": true}
        }))
        .unwrap();
        let mut internal = vec![];
        common_internal(&row, &mut internal);
        assert!(!internal.iter().any(|c| c == "col"));

        let tiles: Accrete = serde_json::from_value(serde_json::json!({"type":"tiles"})).unwrap();
        let mut internal = vec![];
        common_internal(&tiles, &mut internal);
        assert!(!internal.iter().any(|c| c == "col"));
    }

    #[test]
    fn marker_internal_separator_external() {
        assert_eq!(
            component_class("frame", "frame flex col", &["page".into()]),
            "--frame-- frame flex col __ page"
        );
        assert_eq!(component_class("frame", "frame flex", &[]), "--frame-- frame flex __");
        assert_eq!(root_class("input", "rough-host"), "--input-- rough-host");
        assert_eq!(inner_class("input-inner", &["hole".into()]), "input-inner __ hole");
        assert_eq!(inner_class("input-inner", &[]), "input-inner __");
    }
}
