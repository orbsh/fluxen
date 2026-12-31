use crate::Ctx;
use crate::ctx::render_accrete;
use crate::class::{common_traits, component_class, external_classes};
use crate::hooks::{Field, LoomState, empty_like, loom_key, node_id, refresh};
use crate::rough;
use accrete::classify::Classify;
use accrete::{Accrete, AccreteOps, Loom, PickerKind, PickerStated};
use leptos::html::*;
use leptos::prelude::*;
use serde_json::{Value, json};
use std::sync::Arc;

/// A field's initial value: `source.default` (what it shows), in the shape the field's own `kind` names.
fn field_default(node: &Accrete) -> Value {
    // The packing initial follows the node's own kind: an input's `InputKind`, or a picker's
    // `PickerKind` (ADR 0050 — the same node is the slider and the switch). A slider that
    // declared a number packs `null` when nothing is written; a switch packs `false`.
    if let Accrete::upload(u) = node {
        let empty = if u.multiple() {
            Value::Array(Vec::new())
        } else {
            Value::Null
        };
        return node
            .value_source()
            .and_then(|b| b.default)
            .map(|v| accrete::json::to_value(&v))
            .unwrap_or(empty);
    }
    // A date-time picker's value is RFC 3339 text (a point) or a two-string array (a range); the
    // string coercion below would flatten a range default to `""` and lose both ends.
    if let Accrete::picker(p) = node
        && let Some(PickerKind::Stated(PickerStated::DateTime { range, .. })) = p.kind()
    {
        let default = node
            .value_source()
            .and_then(|b| b.default)
            .map(|v| accrete::json::to_value(&v));
        if *range {
            return match default {
                Some(Value::Array(items))
                    if items.len() == 2 && items.iter().all(|v| v.is_string()) =>
                {
                    Value::Array(items)
                }
                _ => Value::Array(Vec::new()),
            };
        }
        return Value::String(
            default
                .as_ref()
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
        );
    }
    let (is_number, is_bool) = match node {
        Accrete::input(i) => (
            i.kind().is_some_and(|k| k.is_number()),
            i.kind().is_some_and(|k| k.is_bool()),
        ),
        Accrete::picker(p) => (
            p.kind().is_some_and(|k| k.is_number()),
            p.kind().is_some_and(|k| k.is_bool()),
        ),
        _ => (false, false),
    };
    let default = node
        .value_source()
        .and_then(|b| b.default)
        .map(|v| accrete::json::to_value(&v));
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

fn push_field(
    out: &mut Vec<Field>,
    name: String,
    initial: Value,
    empty: Value,
    strict: bool,
    conflicts: &mut Vec<String>,
) {
    if out.iter().any(|f| f.name == name) {
        if strict {
            conflicts.push(name);
        }
        return;
    }
    out.push(Field::with_empty(
        name,
        RwSignal::new(initial.clone()),
        initial,
        empty,
    ));
}

/// What one loom packs: one key per tagged field, and one key per nested loom.
///
/// Without `attrs.flatten` the walk STOPS at a nested loom (ADR 0032 §4) — its fields belong to
/// it, and the outer object sees only its packed value under the loom's `tag`. With `flatten`
/// (ADR 0072) a direct child loom's own scope keys are pulled into this object instead; only one
/// level — whether that child flattens its children is the child's own `flatten`. `strict` turns a
/// duplicate key in a flattening scope into a conflict (first key stays, the error is reported).
fn collect_scope(
    node: &Accrete,
    pull: bool,
    strict: bool,
    out: &mut Vec<Field>,
    conflicts: &mut Vec<String>,
) {
    match node {
        Accrete::loom(b) => {
            if pull {
                let child_flatten = b.attrs.as_ref().is_some_and(|a| a.flatten);
                if let Some(subs) = b.children.as_deref() {
                    for c in subs {
                        collect_scope(c, child_flatten, strict, out, conflicts);
                    }
                }
            } else if let Some(name) = loom_key(&b.tag) {
                // The value arrives from the child's own pack, through the
                // shared `mirror` signal — not from a field here.
                push_field(
                    out,
                    name,
                    Value::Object(serde_json::Map::new()),
                    Value::Object(serde_json::Map::new()),
                    strict,
                    conflicts,
                );
            }
        }
        Accrete::input(i) => {
            if let Some(tag) = i.tag.as_ref().filter(|t| !t.is_empty()) {
                let initial = field_default(node);
                let empty = empty_like(&initial);
                push_field(out, tag.clone(), initial, empty, strict, conflicts);
            }
        }
        Accrete::picker(s) => {
            if let Some(tag) = s.tag.as_ref().filter(|t| !t.is_empty()) {
                let initial = field_default(node);
                let empty = empty_like(&initial);
                push_field(out, tag.clone(), initial, empty, strict, conflicts);
            }
        }
        Accrete::upload(u) => {
            if let Some(tag) = u.tag.as_ref().filter(|t| !t.is_empty()) {
                let initial = field_default(node);
                let empty = if u.multiple() {
                    Value::Array(Vec::new())
                } else {
                    Value::Null
                };
                push_field(out, tag.clone(), initial, empty, strict, conflicts);
            }
        }

        Accrete::frame(f) => {
            // The head is an ordinary node subtree: a field inside a head belongs to the enclosing
            // loom exactly as a field in the body does (ADR 0089).
            if let Some(h) = f.head.as_deref() {
                collect_scope(h, pull, strict, out, conflicts);
            }
            if let Some(subs) = f.children.as_deref() {
                for c in subs {
                    collect_scope(c, pull, strict, out, conflicts);
                }
            }
        }
        _ => {
            if let Some(subs) = node.borrow_children() {
                for c in subs {
                    collect_scope(c, pull, strict, out, conflicts);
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
    let kids = state.children.get_value();
    // A pulled child that declared its own source reads its own address even though its keys live in
    // this loom's scope: this object must not overwrite them (ADR 0064, ADR 0072).
    let own_source_keys: Vec<String> = kids
        .iter()
        .filter(|k| k.pulled && k.source.is_some())
        .flat_map(|k| k.fields.iter().map(|f| f.name.clone()))
        .collect();
    for field in &state.fields {
        if own_source_keys.contains(&field.name) {
            continue;
        }
        if let Some(v) = map.get(&field.name) {
            field.sig.set(v.clone());
        }
    }
    for child in &kids {
        // A pulled child's keys were already filled above through the shared fields: there is no
        // sub-object to descend into.
        if child.pulled || child.source.is_some() {
            continue;
        }
        if let Some(sub) = share(child, value) {
            distribute(child, &sub);
        }
    }
    refresh(state);
}

/// The nearest loom above this one that declared a `source`: the nested loom reads the same address
/// its enclosing loom reads, cut by tags on the way down (ADR 0064). Its path expression
/// (ADR 0106) travels with the slot.
fn inherited_source(
    state: &Arc<LoomState>,
) -> (Option<crate::ctx::ValueSlot>, Option<accrete::Value>) {
    let mut cur = state.parent.clone();
    while let Some(s) = cur {
        if let Some(slot) = s.source {
            return (Some(slot), s.source_path.clone());
        }
        cur = s.parent.clone();
    }
    (None, None)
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
    let mut own: Vec<String> = vec!["case".into()];
    if let Some(id) = &accrete.id {
        own.push(id.clone());
    }
    let mut traits: Vec<String> = vec!["flex".into()];
    common_traits(&accrete, &mut traits);
    let attrs = accrete.attrs.clone().unwrap_or_default();
    if attrs.boxed {
        own.push("boxed".into());
    }
    if attrs.stack {
        own.push("stacked".into());
    }
    let css = component_class("loom", &own.join(" "), &traits.join(" "), &external_classes(&accrete));
    let flatten = attrs.flatten;

    // A nested loom's packed object lands in the parent's slot for its key; when the parent
    // flattens, its fields are the parent's own scope keys and it shares them instead (ADR 0072).
    let parent = ctx.loom.clone();
    let pulled = parent.as_ref().is_some_and(|p| p.flatten);

    let mut conflicts = Vec::new();
    let mut collected = Vec::new();
    if let Some(subs) = accrete.children.as_deref() {
        for c in subs {
            collect_scope(
                c,
                flatten,
                flatten || pulled,
                &mut collected,
                &mut conflicts,
            );
        }
    }
    if !pulled {
        for name in &conflicts {
            tracing::error!(
                "loom flatten: duplicate key {name:?} — keys pulled from a child loom must not collide"
            );
        }
    }
    // A pulled loom owns no field of its own: it adopts the parent's entries for its scope keys,
    // so typing here writes the very signals the parent packs (ADR 0072).
    let fields = match (&parent, pulled) {
        (Some(p), true) => collected
            .into_iter()
            .map(|f| p.field_entry(&f.name).cloned().unwrap_or(f))
            .collect(),
        _ => collected,
    };
    let mirror = if pulled {
        None
    } else {
        loom_key(&accrete.tag).and_then(|key| parent.as_ref().and_then(|p| p.field(&key)))
    };

    let sends = attrs.sends;
    // ADR 0064: the object slot this loom declared (values, not structure, value plane only —
    // ADR 0066: a server's record arrives as a node, not here). Its data path expression (ADR
    // 0106) is applied to the slot value before tag distribution.
    let declared_source = accrete.value_source();
    let declared = declared_source
        .as_ref()
        .and_then(|b| b.slot.as_ref())
        .map(|name| ctx.slot_for_value(name));
    let declared_path = declared_source.and_then(|b| b.path);
    let state = Arc::new(LoomState {
        fields,
        modes: attrs.submit.clone(),
        enter_modifier: attrs.enter_modifier,
        reset: attrs.reset,
        sends,
        // `-1` and "nothing said" are the same thing: no count to take from.
        remaining: RwSignal::new(sends.filter(|n| *n >= 0).unwrap_or(-1)),
        children: StoredValue::new(Vec::new()),
        sink: accrete.value_sink(),
        id: node_id.clone(),
        parent: parent.clone(),
        mirror,
        key: if pulled { None } else { loom_key(&accrete.tag) },
        source: declared,
        source_path: declared_path,
        flatten,
        pulled,
        busy: RwSignal::new(0),
    });
    // A field's debounce/throttle timeout outlives the reactive owner (it is a JS timer); clear every
    // open one when the loom unmounts so a late window never touches disposed field signals.
    let timer_fields = state.fields.clone();
    on_cleanup(move || {
        for f in &timer_fields {
            f.cancel_timer();
        }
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
    // A pulled loom without its own source is already filled by the flattening parent's object.
    let (source, source_path) = if pulled {
        (state.source, state.source_path.clone())
    } else {
        match state.source {
            Some(slot) => (Some(slot), state.source_path.clone()),
            None => inherited_source(&state),
        }
    };
    if let Some(slot) = source {
        let filled = Arc::clone(&state);
        ctx.owner.with(|| {
            Effect::new(move |_| {
                let Some(value) = slot.get() else {
                    return;
                };
                // ADR 0106: the slot's data path expression adapts the value before tags cut it.
                let value = match &source_path {
                    Some(p) => {
                        let spec = accrete::json::to_value(p);
                        match accrete::path::eval(&value, &spec) {
                            Ok(v) => v,
                            Err(e) => {
                                tracing::warn!("loom source path {spec}: {e}");
                                return;
                            }
                        }
                    }
                    None => value,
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
    // ADR 0115: a direct child with role `tail` is the trailing region; role `removable` on a
    // direct child (or one level inside a grouping container) wraps it with the hover × shell.
    let one_level_removable = |node: &Accrete| {
        node.borrow_children()
            .is_some_and(|kids| kids.iter().any(|k| k.get_role().as_deref() == Some("removable")))
    };
    let remove_sink = accrete.dest.as_ref().and_then(|m| m.to_sink("remove"));
    let add_sink = accrete.dest.as_ref().and_then(|m| m.to_sink("add"));
    let loom_id = node_id.clone();
    let children: Vec<AnyView> = accrete
        .children
        .as_deref()
        .map(|s| {
            s.iter()
                .enumerate()
                .map(|(index, child)| {
                    let role = child.get_role().clone();
                    let view = render_accrete(&ctx, child);
                    if role.as_deref() == Some("removable") || one_level_removable(child) {
                        let ctx = ctx.clone();
                        let id = loom_id.clone();
                        let sink = remove_sink.clone();
                        let remove = button()
                            .attr("type", "button")
                            .class("loom-remove")
                            .attr("aria-label", "Remove")
                            .on(leptos::ev::click, move |ev: leptos::ev::MouseEvent| {
                                ev.stop_propagation();
                                if let Some(sink) = &sink {
                                    ctx.emit(sink, id.clone(), json!({"index": index}));
                                }
                            })
                            .child("×");
                        div().class("loom-removable").child(view).child(remove).into_any()
                    } else if role.as_deref() == Some("tail") {
                        div().class("loom-tail").child(view).into_any()
                    } else {
                        view
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let mut children = children;
    if add_sink.is_some() {
        let ctx = ctx.clone();
        let id = loom_id.clone();
        let sink = add_sink.clone();
        let add = button()
            .attr("type", "button")
            .class("loom-add")
            .attr("aria-label", "Add")
            .on(leptos::ev::click, move |ev: leptos::ev::MouseEvent| {
                ev.stop_propagation();
                if let Some(sink) = &sink {
                    ctx.emit(sink, id.clone(), json!({}));
                }
            })
            .child("+");
        children.push(add.into_any());
    }

    // The sketch skin (ADR 0038 §4): only a container that asked for a border has this layer.
    let layer = rough::border_layer(
        &ctx,
        accrete.attrs.as_ref().and_then(|a| a.class.as_ref()),
        accrete.id.as_deref(),
    );
    let view = div().class(css).child(children).child(layer);
    match dom_id {
        Some(id) => view.id(id).into_any(),
        None => view.into_any(),
    }
}

#[cfg(test)]
mod tests {
    use super::{collect_scope, field_default};
    use accrete::{Accrete, Picker, PickerBare, PickerKind, PickerStated};
    use serde_json::{Value, json};

    /// What an outer loom packs and which flattened keys collided: `collect_scope` walks the
    /// outer's children, exactly as `loom_` does.
    fn scope(v: serde_json::Value) -> (Vec<String>, Vec<String>) {
        let a: Accrete = serde_json::from_value(v).expect("valid accrete");
        let Accrete::loom(outer) = &a else {
            panic!("expected loom")
        };
        let flatten = outer.attrs.as_ref().is_some_and(|a| a.flatten);
        let mut out = Vec::new();
        let mut conflicts = Vec::new();
        for c in outer.children.as_deref().unwrap_or_default() {
            collect_scope(c, flatten, flatten, &mut out, &mut conflicts);
        }
        (out.into_iter().map(|f| f.name).collect(), conflicts)
    }

    fn names(v: serde_json::Value) -> Vec<String> {
        scope(v).0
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
                    "dest": {"value": {"name": "notes", "scope": "local"}},
                    "children": [{"type": "input", "tag": "q"}]
                }]
            }))
            .is_empty()
        );
    }

    fn picker(kind: Option<PickerKind>) -> Accrete {
        Accrete::picker(Picker {
            tag: Some("v".into()),
            attrs: Some(accrete::PickerAttr { kind, ..Default::default() }),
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
            enter_modifier: None,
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
            source_path: None,
            flatten: false,
            pulled: false,
            busy: RwSignal::new(0),
        })
    }

    #[test]
    fn flatten_pulls_direct_child_loom_keys_into_its_own_scope() {
        let (keys, conflicts) = scope(json!({
            "type": "loom",
            "attrs": {"flatten": true},
            "children": [
                {"type": "input", "tag": "title"},
                {"type": "loom", "tag": "mention", "children": [
                    {"type": "input", "tag": "q"},
                    {"type": "picker", "tag": "pick"}
                ]}
            ]
        }));
        assert_eq!(keys, vec!["title", "q", "pick"]);
        assert!(conflicts.is_empty());
    }

    #[test]
    fn flatten_pulls_an_untagged_child_loom_too() {
        let keys = names(json!({
            "type": "loom",
            "attrs": {"flatten": true},
            "children": [{
                "type": "loom",
                "children": [{"type": "input", "tag": "q"}]
            }]
        }));
        assert_eq!(keys, vec!["q"]);
    }

    #[test]
    fn flatten_reports_a_conflict_between_pulled_and_own_keys() {
        let (keys, conflicts) = scope(json!({
            "type": "loom",
            "attrs": {"flatten": true},
            "children": [
                {"type": "input", "tag": "q"},
                {"type": "loom", "tag": "mention", "children": [
                    {"type": "input", "tag": "q"}
                ]}
            ]
        }));
        assert_eq!(keys, vec!["q"]);
        assert_eq!(conflicts, vec!["q"]);
    }

    #[test]
    fn flatten_reports_a_conflict_between_two_child_looms() {
        let (keys, conflicts) = scope(json!({
            "type": "loom",
            "attrs": {"flatten": true},
            "children": [
                {"type": "loom", "tag": "a", "children": [{"type": "input", "tag": "q"}]},
                {"type": "loom", "tag": "b", "children": [{"type": "input", "tag": "q"}]}
            ]
        }));
        assert_eq!(keys, vec!["q"]);
        assert_eq!(conflicts, vec!["q"]);
    }

    #[test]
    fn flatten_is_one_level_and_each_layer_pulls_its_own_children() {
        let deep = json!({
            "type": "loom",
            "tag": "deep",
            "children": [{"type": "input", "tag": "r"}]
        });
        let one = names(json!({
            "type": "loom",
            "attrs": {"flatten": true},
            "children": [{
                "type": "loom",
                "tag": "child",
                "children": [
                    {"type": "input", "tag": "q"},
                    deep.clone()
                ]
            }]
        }));
        assert_eq!(one, vec!["q", "deep"]);
        let two = names(json!({
            "type": "loom",
            "attrs": {"flatten": true},
            "children": [{
                "type": "loom",
                "tag": "child",
                "attrs": {"flatten": true},
                "children": [
                    {"type": "input", "tag": "q"},
                    deep
                ]
            }]
        }));
        assert_eq!(two, vec!["q", "r"]);
    }

    #[test]
    fn an_upload_field_is_collected_like_a_field_and_its_empty_is_null_or_a_list() {
        use super::collect_scope;
        let a: Accrete = serde_json::from_value(json!({
            "type": "loom",
            "children": [
                {"type": "upload", "tag": "doc"},
                {"type": "upload", "tag": "files", "attrs": {"multiple": true}}
            ]
        }))
        .expect("valid accrete");
        let Accrete::loom(outer) = &a else {
            panic!("expected loom")
        };
        let mut out = Vec::new();
        let mut conflicts = Vec::new();
        for c in outer.children.as_deref().unwrap_or_default() {
            collect_scope(c, false, false, &mut out, &mut conflicts);
        }
        let doc = out.iter().find(|f| f.name == "doc").expect("doc field");
        let files = out.iter().find(|f| f.name == "files").expect("files field");
        assert_eq!(doc.empty, Value::Null);
        assert_eq!(files.empty, json!([]));
        assert_eq!(doc.initial, Value::Null);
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
