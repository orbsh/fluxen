use crate::Ctx;
use crate::ctx::render_children;
use crate::hooks::{Field, LoomState, loom_key, node_id, refresh, use_common_css};
use crate::rough;
use accrete::{Accrete, AccreteOps, Loom};
use leptos::html::*;
use leptos::prelude::*;
use serde_json::Value;
use std::sync::Arc;

/// A field's initial value: `source.default` (what it shows), in the shape the field's own `kind` names.
fn field_default(node: &Accrete) -> Value {
    // The packing initial follows the node's own kind: an input's `InputKind`, or a picker's
    // `PickerKind` (ADR 0050 — the same node is the slider and the switch). A slider that
    // declared a number packs `null` when nothing is written; a switch packs `false`.
    let (is_number, is_bool) = match node {
        Accrete::input(i) => (
            i.kind.as_ref().is_some_and(|k| k.is_number()),
            i.kind.as_ref().is_some_and(|k| k.is_bool()),
        ),
        Accrete::picker(p) => (
            p.kind.as_ref().is_some_and(|k| k.is_number()),
            p.kind.as_ref().is_some_and(|k| k.is_bool()),
        ),
        _ => (false, false),
    };
    let default = node.get_source().and_then(|b| b.default.clone());
    // serde_json has an infallible constructor for every JSON scalar, so the
    // default never needs a `to_value(..).unwrap()` round trip.
    if is_number {
        // A number field with nothing written is *unset*, not zero: packing a zero nobody typed is how a
        // page switches a feature off on its first frame.
        default
            .as_ref()
            .and_then(|x| match x {
                Value::Number(n) => Some(Value::Number(n.clone())),
                Value::String(s) => s.trim().parse::<f64>().ok().map(Value::from),
                _ => None,
            })
            .unwrap_or(Value::Null)
    } else if is_bool {
        Value::Bool(default.as_ref().and_then(|x| x.as_bool()).unwrap_or(false))
    } else {
        Value::String(
            default
                .as_ref()
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
        )
    }
}

/// What this loom packs: one key per tagged field, and one key per nested
/// loom. The walk STOPS at a nested loom (ADR 0032 §4) — its fields belong
/// to it, and the outer object sees only its packed value. That is what makes
/// `outer(submit: [enter]) > inner(submit: [change], tag: mention) > input(tag: q)`
/// a single `mention` key instead of a flattened `q`.
fn collect(node: &Accrete, out: &mut Vec<Field>) {
    match node {
        Accrete::loom(b) => {
            if let Some(name) = loom_key(&b.tag)
                && !out.iter().any(|f| f.name == name)
            {
                // The value arrives from the child's own pack, through the
                // shared `mirror` signal — not from a field here.
                out.push(Field::new(
                    name,
                    RwSignal::new(Value::Object(serde_json::Map::new())),
                    Value::Object(serde_json::Map::new()),
                ));
            }
        }
        Accrete::input(i) => {
            if let Some(tag) = i.tag.as_ref().filter(|t| !t.is_empty())
                && !out.iter().any(|f| &f.name == tag)
            {
                let initial = field_default(node);
                out.push(Field::new(
                    tag.clone(),
                    RwSignal::new(initial.clone()),
                    initial,
                ));
            }
        }
        Accrete::picker(s) => {
            if let Some(tag) = s.tag.as_ref().filter(|t| !t.is_empty())
                && !out.iter().any(|f| &f.name == tag)
            {
                let initial = field_default(node);
                out.push(Field::new(
                    tag.clone(),
                    RwSignal::new(initial.clone()),
                    initial,
                ));
            }
        }

        _ => {
            if let Some(subs) = node.borrow_children() {
                for c in subs {
                    collect(c, out);
                }
            }
        }
    }
}

/// One loom's share of a source object (ADR 0064): the loom that declared the source takes the
/// object whole; a nested loom takes the sub-object under its own `tag`.
fn share(state: &LoomState, value: &Value) -> Option<Value> {
    if state.source.is_some() {
        return Some(value.clone());
    }
    let key = state.key.as_deref()?;
    value.get(key).cloned()
}

/// Push an object into a loom's fields, key by key: a field takes the value under its own `tag`, a
/// nested loom takes the sub-object under its `tag` and pushes it down in turn.
fn distribute(state: &Arc<LoomState>, value: &Value) {
    let Some(map) = value.as_object() else {
        return;
    };
    for field in &state.fields {
        if let Some(v) = map.get(&field.name) {
            field.sig.set(v.clone());
        }
    }
    for child in state.children.get_value() {
        // A loom that declared its own source reads that address, not this object.
        if child.source.is_some() {
            continue;
        }
        if let Some(sub) = share(&child, value) {
            distribute(&child, &sub);
        }
    }
    refresh(state);
}

/// The nearest loom above this one that declared a `source`: a nested loom reads the same address
/// its enclosing loom reads, cut by tags on the way down (ADR 0064).
fn inherited_source(state: &Arc<LoomState>) -> Option<crate::ctx::ValueSlot> {
    let mut cur = state.parent.clone();
    while let Some(s) = cur {
        if let Some(slot) = s.source {
            return Some(slot);
        }
        cur = s.parent.clone();
    }
    None
}

/// A loom packs a group of fields into one object and sends it (ADR 0032).
/// It owns two things: where the packed object goes (`sink`) and when it leaves
/// (`attrs.submit`). Fields are named by their own `tag`; the loom's `id` is
/// this submission's instance, not a field name.
pub fn loom_(accrete: Loom, ctx: &Ctx) -> AnyView {
    let ctx = ctx.clone();
    let node_id = node_id(&accrete);
    // An `id` is a class token for CSS and a DOM id for addressing (tiles and panel do both);
    // a reserved id (`reflux:*`) is read back with `getElementById`.
    let dom_id = node_id.clone();
    let mut css = vec!["case", "flex"];
    if let Some(id) = &accrete.id {
        css.push(id.as_str());
    }
    use_common_css(&mut css, &accrete);
    let css = css.join(" ");

    let mut fields = Vec::new();
    if let Some(subs) = accrete.children.as_deref() {
        for c in subs {
            collect(c, &mut fields);
        }
    }

    // A nested loom's packed object lands in the parent's slot for its key.
    let parent = ctx.loom.clone();
    let mirror = loom_key(&accrete.tag).and_then(|key| parent.as_ref().and_then(|p| p.field(&key)));

    let attrs = accrete.attrs.clone().unwrap_or_default();
    let sends = attrs.sends;
    // ADR 0064: the object slot this loom declared (values, not structure, value plane only —
    // ADR 0066: a server's record arrives as a node, not here).
    let declared = accrete
        .source
        .as_ref()
        .and_then(|b| b.slot.as_ref())
        .map(|name| ctx.slot_for_value(name));
    let state = Arc::new(LoomState {
        fields,
        modes: attrs.submit.clone(),
        reset: attrs.reset,
        sends,
        // `-1` and "nothing said" are the same thing: no count to take from.
        remaining: RwSignal::new(sends.filter(|n| *n >= 0).unwrap_or(-1)),
        children: StoredValue::new(Vec::new()),
        sink: accrete.get_sink().cloned(),
        id: node_id.clone(),
        parent: parent.clone(),
        mirror,
        key: loom_key(&accrete.tag),
        source: declared,
    });
    // A nested loom joins its parent's list, so a reset can travel down the tree a pack travels up.
    if let Some(p) = &parent {
        p.children
            .update_value(|kids| kids.push(std::sync::Arc::clone(&state)));
        // And a loom that unmounts leaves the list: otherwise every branch that rendered once stays behind, and a
        // reset reaches states that are gone.
        let kids = p.children;
        let me = std::sync::Arc::clone(&state);
        on_cleanup(move || {
            kids.update_value(|kids| kids.retain(|k| !std::sync::Arc::ptr_eq(k, &me)));
        });
    }
    // Publish the initial object: an outer loom must be able to pack this one before anything was
    // typed in it. Nothing to publish to (no `tag`, so no mirror) = nothing to do — an inert loom
    // costs no packing, which is what "no sink, no source, no cost" has to mean.
    if state.mirror.is_some() {
        refresh(&state);
    }

    // ADR 0064: fill from the object slot, at mount and whenever it is written. No source anywhere
    // above = no effect and no subscription — the fields keep their defaults, nothing is paid for.
    if let Some(slot) = state.source.or_else(|| inherited_source(&state)) {
        let filled = Arc::clone(&state);
        ctx.owner.with(|| {
            Effect::new(move |_| {
                let Some(value) = slot.get() else {
                    return;
                };
                let Some(mine) = share(&filled, &value) else {
                    return;
                };
                distribute(&filled, &mine);
            });
        });
    }

    // Inject and clone down: fields and nested looms read their loom from
    // the ctx they were rendered with, so ownership does not depend on timing.
    let ctx = Ctx {
        loom: Some(state),
        ..ctx
    };
    let children = accrete
        .children
        .as_deref()
        .map(|s| render_children(&ctx, s))
        .unwrap_or_default();

    // The sketch skin (ADR 0038 §4): only a container that asked for a border has this layer.
    let layer = rough::border_layer(
        &ctx,
        accrete.attrs.as_ref().and_then(|a| a.class.as_ref()),
        accrete.id.as_deref(),
    );
    let view = div().class(css.as_str()).child(children).child(layer);
    match dom_id {
        Some(id) => view.id(id).into_any(),
        None => view.into_any(),
    }
}

#[cfg(test)]
mod tests {
    use super::{collect, field_default};
    use accrete::{Accrete, Picker, PickerBare, PickerKind, PickerStated};
    use serde_json::{Value, json};

    /// The names an outer loom would pack: `collect` walks the outer's children, exactly as `loom_` does.
    fn names(v: serde_json::Value) -> Vec<String> {
        let a: Accrete = serde_json::from_value(v).expect("valid accrete");
        let Accrete::loom(outer) = &a else {
            panic!("expected loom")
        };
        let mut out = Vec::new();
        for c in outer.children.as_deref().unwrap_or_default() {
            collect(c, &mut out);
        }
        out.into_iter().map(|f| f.name).collect()
    }

    #[test]
    fn a_tagged_nested_loom_is_one_key_and_the_walk_stops() {
        // The outer object keeps the group as one object (ADR 0032 §4), it does not flatten the inner fields.
        assert_eq!(
            names(json!({
                "type": "loom",
                "children": [{
                    "type": "loom",
                    "tag": "mention",
                    "children": [{"type": "input", "tag": "q"}]
                }]
            })),
            vec!["mention".to_string()]
        );
    }

    #[test]
    fn an_untagged_nested_loom_packs_nothing_into_its_parent() {
        // `id` is identity and `dest` is where the inner sends, so neither names it here: without a `tag` the
        // group is its own, and the parent's object does not move because someone gave it an id.
        assert!(
            names(json!({
                "type": "loom",
                "children": [{
                    "type": "loom",
                    "id": "login-42",
                    "sink": {"dest": "notes", "scope": "local"},
                    "children": [{"type": "input", "tag": "q"}]
                }]
            }))
            .is_empty()
        );
    }

    fn picker(kind: Option<PickerKind>) -> Accrete {
        Accrete::picker(Picker {
            tag: Some("v".into()),
            kind,
            ..Default::default()
        })
    }

    #[test]
    fn a_number_picker_packs_null_not_empty_string() {
        let node = picker(Some(PickerKind::Stated(PickerStated::Number {
            min: 0.0,
            max: 1.0,
            step: None,
            unit: None,
            tint: None,
            quick: None,
        })));
        assert_eq!(field_default(&node), Value::Null);
    }

    #[test]
    fn a_bool_picker_packs_false() {
        let node = picker(Some(PickerKind::Bare(PickerBare::Bool)));
        assert_eq!(field_default(&node), Value::Bool(false));
    }

    #[test]
    fn a_menu_picker_still_packs_the_default_string() {
        let node = picker(Some(PickerKind::Bare(PickerBare::Text)));
        assert_eq!(field_default(&node), Value::String(String::new()));
    }

    /// A loom state with the parts a distribution touches: its fields, its own key in the parent,
    /// and the parent link (ADR 0064).
    fn loom_state(
        fields: Vec<crate::hooks::Field>,
        key: Option<&str>,
        parent: Option<std::sync::Arc<crate::hooks::LoomState>>,
    ) -> std::sync::Arc<crate::hooks::LoomState> {
        use leptos::prelude::{RwSignal, StoredValue};
        std::sync::Arc::new(crate::hooks::LoomState {
            fields,
            modes: Default::default(),
            reset: Default::default(),
            sends: None,
            remaining: RwSignal::new(-1),
            children: StoredValue::new(Vec::new()),
            sink: None,
            id: None,
            parent,
            mirror: None,
            key: key.map(str::to_string),
            source: None,
        })
    }

    #[test]
    fn a_source_object_fills_fields_by_tag_and_descends_by_loom_tag() {
        // The rule at every level (ADR 0064): a field takes `object[tag]`, a nested loom takes
        // `object[its tag]` and distributes that sub-object the same way. What the object does not
        // name is left alone — the field keeps its default.
        use crate::hooks::Field;
        use leptos::prelude::{Get, Owner, RwSignal, UpdateValue};
        use std::sync::Arc;

        let owner = Owner::new();
        owner.with(|| {
            let q = RwSignal::new(Value::String(String::new()));
            let note = RwSignal::new(Value::String("kept".into()));
            let city = RwSignal::new(Value::String(String::new()));
            let outer = loom_state(
                vec![
                    Field::new("q".into(), q, Value::String(String::new())),
                    Field::new("note".into(), note, Value::String("kept".into())),
                ],
                None,
                None,
            );
            let inner = loom_state(
                vec![Field::new(
                    "city".into(),
                    city,
                    Value::String(String::new()),
                )],
                Some("addr"),
                Some(Arc::clone(&outer)),
            );
            outer
                .children
                .update_value(|kids| kids.push(Arc::clone(&inner)));

            super::distribute(&outer, &json!({"q": "hello", "addr": {"city": "Hangzhou"}}));

            assert_eq!(
                q.get(),
                json!("hello"),
                "a field takes the value under its own tag"
            );
            assert_eq!(
                note.get(),
                json!("kept"),
                "a key the object does not name keeps its value"
            );
            assert_eq!(
                city.get(),
                json!("Hangzhou"),
                "a nested loom takes the sub-object under its tag"
            );
        });
    }
}
