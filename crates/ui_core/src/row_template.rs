//! Row templates for `items`: a template is a node tree with an optional hole (ADR 0090).
//!
//! The hole is a nested node of the same host kind (a `{type: picker}` inside `picker.items`, a
//! `{type: tiles}` inside `tiles.items`, a `{type: tree}` inside `tree.items`). It is a position
//! token, not a second control. With no hole the template's own children render as written and the
//! row is appended after them (the implicit trailing hole), which reproduces the old shell result
//! for empty wrapper templates (ADR 0020).

use accrete::Accrete;
use accrete::AccreteOps;
use accrete::classify::Classify;
use std::collections::HashMap;

/// The row template table: role-indexed templates plus one default (ADR 0020).
#[derive(Debug, Clone, Default)]
pub struct RowLayout {
    default: Option<Accrete>,
    index: HashMap<String, Accrete>,
}

impl From<Vec<Accrete>> for RowLayout {
    fn from(data: Vec<Accrete>) -> Self {
        let mut default = None;
        let mut index = HashMap::new();
        for l in &data {
            if let Some(x) = l.get_role() {
                index.insert(x.to_owned(), l.clone());
            } else {
                default = Some(l.clone());
            }
        }
        RowLayout { default, index }
    }
}

impl RowLayout {
    /// The template for a row: its own `attrs.role` hit, else the default, else none.
    pub fn select(&self, row: &Accrete) -> Option<Accrete> {
        if let Some(s) = row.get_role()
            && let Some(i) = self.index.get(s)
        {
            return Some(i.clone());
        }
        self.default.clone()
    }

    pub fn is_empty(&self) -> bool {
        self.default.is_none() && self.index.is_empty()
    }
}

/// The host kind that owns an `items` list; a nested node of this kind is the hole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowHost {
    Tiles,
    Tree,
    Picker,
}

impl RowHost {
    fn name(self) -> &'static str {
        match self {
            RowHost::Tiles => "tiles",
            RowHost::Tree => "tree",
            RowHost::Picker => "picker",
        }
    }

    fn is_hole(self, node: &Accrete) -> bool {
        matches!(
            (self, node),
            (RowHost::Tiles, Accrete::tiles(_))
                | (RowHost::Tree, Accrete::tiles(_))
                | (RowHost::Picker, Accrete::picker(_))
        )
    }
}

fn count_holes(node: &Accrete, host: RowHost) -> usize {
    if host.is_hole(node) {
        return 1;
    }
    let head = match node {
        Accrete::frame(f) => f.head.as_deref().map(|h| count_holes(h, host)).unwrap_or(0),
        _ => 0,
    };
    head + node
        .borrow_children()
        .map(|kids| kids.iter().map(|k| count_holes(k, host)).sum())
        .unwrap_or(0)
}

fn find_hole(node: &Accrete, host: RowHost) -> Option<&Accrete> {
    if host.is_hole(node) {
        return Some(node);
    }
    if let Accrete::frame(f) = node
        && let Some(head) = f.head.as_deref()
        && let Some(found) = find_hole(head, host)
    {
        return Some(found);
    }
    if let Some(kids) = node.borrow_children() {
        for kid in kids {
            if let Some(found) = find_hole(kid, host) {
                return Some(found);
            }
        }
    }
    None
}

fn replace_hole(node: &Accrete, host: RowHost, row: &Accrete) -> Accrete {
    if host.is_hole(node) {
        return row.clone();
    }
    let mut out = node.clone();
    if let Accrete::frame(f) = &mut out
        && let Some(head) = f.head.as_deref()
    {
        let replaced = replace_hole(head, host, row);
        if let Some(slot) = f.head.as_mut() {
            **slot = replaced;
        }
    }
    if let Some(kids) = out.borrow_children_mut() {
        for kid in kids.iter_mut() {
            *kid = replace_hole(kid, host, row);
        }
    }
    out
}

/// Apply one template to one row. `None` means the template is unusable (more than one hole, or a
/// leaf root); the caller draws the row raw instead of swallowing it.
pub fn apply_row_template(template: &Accrete, row: &Accrete, host: RowHost) -> Option<Accrete> {
    let holes = count_holes(template, host);
    if holes > 1 {
        tracing::warn!(
            "{host:?} row template has {holes} holes (`type: {}`); using the row untemplated",
            host.name()
        );
        return None;
    }
    if holes == 1 {
        let mut row = row.clone();
        if let Some(hole) = find_hole(template, host)
            && let Some(attrs) = hole.borrow_attrs()
            && let Some(classes) = attrs.get_class().clone()
        {
            for class in classes {
                if !class.is_empty() {
                    row.add_class(&class);
                }
            }
        }
        return Some(replace_hole(template, host, &row));
    }

    // No hole: implicit trailing hole. The template root must accept children; a leaf root used
    // to swallow the row silently when the old shell called set_children on it.
    let mut probe = template.clone();
    probe.set_children(Vec::new());
    if probe.borrow_children().is_none() {
        tracing::warn!(
            "{host:?} row template root is a leaf (`{}`); using the row untemplated",
            template.get_type()
        );
        return None;
    }
    let mut out = template.clone();
    let mut kids = out.borrow_children().cloned().unwrap_or_default();
    kids.push(row.clone());
    out.set_children(kids);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use accrete::{Picker, Text, TextAttr};
    use serde_json::json;

    fn node(v: serde_json::Value) -> Accrete {
        serde_json::from_value(v).expect("node")
    }

    fn text(s: &str) -> Accrete {
        Accrete::text(Text {
            id: None,
            attrs: Some(TextAttr {
                class: None,
                role: None,
                format: Some("plain".into()),
                tail: None,
                live: false,
            }),
            slot: Some(accrete::SlotMap::from_source("value", &accrete::Source {
                default: Some(accrete::Value::Str(s.into())),
                ..Default::default()
            })),
        })
    }

    #[test]
    fn old_empty_shell_keeps_working() {
        let template = node(json!({"type":"frame","attrs":{"class":["row"]}}));
        let row = node(json!({"type":"text","slot": {"value": {"default":"x"}}}));
        let shell = apply_row_template(&template, &row, RowHost::Tiles).expect("shell");
        let kids = shell.borrow_children().expect("children");
        assert_eq!(kids.len(), 1);
        assert_eq!(kids[0], row);
    }

    #[test]
    fn hole_keeps_template_siblings_and_takes_the_class() {
        let template = node(json!({
            "type":"frame",
            "attrs":{"class":["row"]},
            "children":[
                {"type":"text","slot": {"value": {"default":"label"}}},
                {"type":"picker","attrs":{"class":["row-main"]}}
            ]
        }));
        let row = node(json!({"type":"text","id":"a","slot": {"value": {"default":"x"}}}));
        let shell = apply_row_template(&template, &row, RowHost::Picker).expect("shell");
        let kids = shell.borrow_children().expect("children");
        assert_eq!(kids.len(), 2);
        assert_eq!(kids[1].get_id().as_deref(), Some("a"));
        let classes = kids[1].borrow_attrs().and_then(|a| a.get_class().clone());
        assert!(classes.unwrap_or_default().contains(&"row-main".to_string()));
    }

    #[test]
    fn template_own_children_are_kept_when_no_hole() {
        let template = node(json!({
            "type":"frame","children":[{"type":"text","slot": {"value": {"default":"fixed"}}}]
        }));
        let row = node(json!({"type":"text","slot": {"value": {"default":"x"}}}));
        let shell = apply_row_template(&template, &row, RowHost::Picker).expect("shell");
        assert_eq!(shell.borrow_children().expect("children").len(), 2);
    }

    #[test]
    fn two_holes_and_leaf_roots_are_refused() {
        let two = node(json!({
            "type":"frame","children":[{"type":"picker"},{"type":"picker"}]
        }));
        let row = node(json!({"type":"text","slot": {"value": {"default":"x"}}}));
        assert!(apply_row_template(&two, &row, RowHost::Picker).is_none());

        let leaf = text("x");
        assert!(apply_row_template(&leaf, &row, RowHost::Picker).is_none());
    }

    #[test]
    fn row_layout_matches_selector_then_default() {
        let layout: RowLayout = vec![
            node(json!({"type":"frame","attrs":{"role":"special"}})),
            node(json!({"type":"frame","attrs":{"class":["default"]}})),
        ]
        .into();
        let special = node(json!({"type":"text","attrs":{"role":"special"}}));
        let plain = node(json!({"type":"text","slot": {"value": {"default":"x"}}}));
        assert!(layout.select(&special).expect("special").get_role().as_deref() == Some("special"));
        assert_eq!(
            layout.select(&plain).expect("default").borrow_attrs().and_then(|a| a.get_class().clone()),
            Some(vec!["default".to_string()])
        );
        let picker = Picker::default();
        assert!(matches!(Accrete::picker(picker), Accrete::picker(_)));
    }
}
