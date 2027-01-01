use crate::Ctx;
use crate::class::{common_traits, external_classes, inner_class, root_class};
use crate::ctx::render_children;
use crate::hooks::{enter_pressed, field_changed, locked, value_of};
use crate::rough;
use crate::touch::{self, TouchHooks, TouchState};
use accrete::{Accrete, AccreteOps, Input, InputKind, Text, TextAttr};
use leptos::ev;
use leptos::html::*;
use leptos::prelude::*;
use serde_json::Value;
use std::cell::Cell;
use std::sync::Arc;
use wasm_bindgen::JsCast;

use super::autocomplete::Autocomplete;

thread_local! {
    static NEXT_HOLE: Cell<u64> = const { Cell::new(1) };
}

fn next_hole_marker() -> String {
    NEXT_HOLE.with(|n| {
        let id = n.get();
        n.set(id + 1);
        format!("__fx-input-hole-{id}")
    })
}

/// A nested `input` inside an input's `children` template is the hole where the real editable
/// control goes (ADR 0082, revised 2026-12-23). It is a position token, not a second field.
fn count_holes(nodes: &[Accrete]) -> usize {
    nodes
        .iter()
        .map(|node| match node {
            Accrete::input(_) => 1,
            _ => node
                .borrow_children()
                .map(|kids| count_holes(kids))
                .unwrap_or(0),
        })
        .sum()
}

fn marked_node(node: &Accrete, marker: &str, hole_class: &mut Option<Vec<String>>) -> Accrete {
    if let Accrete::input(inner) = node {
        if hole_class.is_none() {
            *hole_class = inner.attrs.as_ref().and_then(|a| a.class.clone());
        }
        return Accrete::text(Text {
            id: Some(marker.to_string()),
            attrs: Some(TextAttr {
                class: Some(vec!["input-hole-marker".to_string()]),
                format: Some("plain".to_string()),
                ..Default::default()
            }),
            slot: None,
        });
    }
    let mut out = node.clone();
    if let Some(kids) = out.borrow_children_mut() {
        for kid in kids.iter_mut() {
            *kid = marked_node(kid, marker, hole_class);
        }
    }
    out
}

fn marked_template(
    nodes: &[Accrete],
    marker: &str,
    hole_class: &mut Option<Vec<String>>,
) -> Vec<Accrete> {
    nodes
        .iter()
        .map(|node| marked_node(node, marker, hole_class))
        .collect()
}


/// Render the real editable control in a hidden span and, after mount, move that element into
/// the template's hole marker (replacing it). The element keeps its event listeners and node
/// refs; only its parent changes, so the template can nest the hole in any static layout.
fn movable_control(marker: String, control: AnyView) -> AnyView {
    let hidden = NodeRef::<leptos::html::Span>::new();
    let role = format!(".{marker}");
    Effect::new(move |_| {
        let Some(hidden_el) = hidden.get_untracked() else {
            return;
        };
        let Some(control_el) = hidden_el.first_element_child() else {
            tracing::warn!("input hole: rendered control has no element");
            return;
        };
        let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        let Ok(Some(marker_el)) = doc.query_selector(&role) else {
            tracing::warn!("input hole: marker {role} not found");
            return;
        };
        let Some(parent) = marker_el.parent_node() else {
            return;
        };
        let control_node = control_el.unchecked_ref::<web_sys::Node>();
        let marker_node = marker_el.unchecked_ref::<web_sys::Node>();
        if let Err(err) = parent.replace_child(control_node, marker_node) {
            tracing::warn!("input hole: could not place the control: {err:?}");
        }
    });
    span()
        .style("display:none")
        .node_ref(hidden)
        .child(control)
        .into_any()
}

/// ADR 0082: the field's box holds its `children` template and the editable control. A hole
/// (`{type: input}` nested in the template) is filled by the real control; without a hole the
/// control stands after the children (the legacy implicit trailing hole).
fn field_box(
    ctx: &Ctx,
    box_css: &str,
    children: Option<&[Accrete]>,
    template: Option<(&[Accrete], &str)>,
    el: AnyView,
    auto: Option<&Autocomplete>,
) -> AnyView {
    let scope = auto.cloned().map(super::autocomplete::enter);
    let kids = match template {
        Some((template, marker)) => {
            let mut kids = render_children(ctx, template);
            kids.push(movable_control(marker.to_string(), el));
            kids
        }
        None => {
            let mut kids = match children {
                Some(nodes) => render_children(ctx, nodes),
                None => Vec::new(),
            };
            kids.push(el);
            kids
        }
    };
    drop(scope);
    div().class(box_css).child(kids).into_any()
}

/// A switch's children have no `.input-box`: a template with a hole still places its checkbox
/// inside the template while the children stay the switch's content.
fn switch_box(
    ctx: &Ctx,
    children: Option<&[Accrete]>,
    template: Option<(&[Accrete], &str)>,
    el: AnyView,
) -> AnyView {
    if let Some((template, marker)) = template {
        let mut parts = render_children(ctx, template);
        parts.push(movable_control(marker.to_string(), el));
        return parts.into_iter().collect_view().into_any();
    }
    let mut parts = match children {
        Some(nodes) => render_children(ctx, nodes),
        None => Vec::new(),
    };
    parts.push(el);
    parts.into_iter().collect_view().into_any()
}

fn default_option_jskind(v: &Option<InputKind>) -> Value {
    v.as_ref()
        .map(|x| accrete::json::to_value(&x.default_value()))
        .unwrap_or_else(|| Value::String(String::new()))
}

/// The text of an `<input>` or a `<textarea>` target: multiline is a layout of
/// this field, not another node (ADR 0032), so both elements land here.
///
/// A `type: bool` field is a checkbox, and a checkbox keeps its state in `checked()`, never in `value()`
/// (a box with no `value` attribute reports the string `"on"`, which parsed as a bool is always false —
/// a skin toggle written that way could only ever turn things off).
fn target_value(kind: &Option<InputKind>, target: Option<web_sys::EventTarget>) -> String {
    let Some(t) = target else {
        return String::new();
    };
    if let Some(i) = t.dyn_ref::<web_sys::HtmlInputElement>() {
        if kind.as_ref().is_some_and(|k| k.is_bool()) {
            return if i.checked() {
                "true".into()
            } else {
                "false".into()
            };
        }
        return i.value();
    }
    if let Some(a) = t.dyn_ref::<web_sys::HtmlTextAreaElement>() {
        return a.value();
    }
    String::new()
}

/// Mark a textarea that has grown past its first line (`data-multiline="true"`) so the input
/// template's `stack` trait can move its action group under the content; a single-line field
/// clears the mark and returns to the one-row template.
fn mark_multiline(el: &web_sys::HtmlTextAreaElement) {
    let Some(style) = web_sys::window()
        .and_then(|w| w.get_computed_style(el).ok().flatten())
    else {
        return;
    };
    let Ok(raw) = style.get_property_value("line-height") else {
        return;
    };
    let Ok(line) = raw.trim().trim_end_matches("px").parse::<f64>() else {
        return;
    };
    if line <= 0.0 {
        return;
    }
    // Measure the wrap in the one-row layout even when the field is already stacked: the
    // attribute itself widens the textarea to the full box, so reading its height while it is
    // set would see one line and clear the mark, flipping the layout on every keystroke.
    let stacked = el.has_attribute("data-multiline");
    if stacked {
        let _ = el.remove_attribute("data-multiline");
    }
    if f64::from(el.scroll_height()) > line * 1.5 {
        let _ = el.set_attribute("data-multiline", "true");
    }
}

/// The name the hand draws by: the field's `tag` (what its form calls it), else its `id` (its identity when it
/// stands alone). Either way it is stable across re-renders, so the same field keeps the same hand.
fn seed_of(accrete: &accrete::Input) -> Option<&str> {
    accrete.tag.as_deref().or(accrete.id.as_deref())
}

/// How a value sits in a box. An integral float prints without its `.0`, so a member of `18` reads as `18`
/// rather than as the JSON spelling `18.0`.
fn display_of(v: &Value) -> String {
    match v {
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 => format!("{f:.0}"),
            Some(f) => f.to_string(),
            None => n.to_string(),
        },
        Value::Bool(b) => b.to_string(),
        _ => v.as_str().unwrap_or("").to_string(),
    }
}

/// What a field's contents mean, in the shape its kind names. An empty number is **null**, not zero: "not
/// written" and "written as nothing" are the same thing to a person, and neither of them is a value.
fn parse(kind: &Option<InputKind>, raw: &str) -> Value {
    match kind {
        Some(k) if k.is_bool() => Value::Bool(raw == "true"),
        Some(k) if k.is_number() => {
            let text = raw.trim();
            if text.is_empty() {
                Value::Null
            } else {
                text.parse::<f64>().map(Value::from).unwrap_or(Value::Null)
            }
        }
        _ => Value::String(raw.to_string()),
    }
}

/// One nudge of a stepper: a number moves by one, and an empty box starts from zero rather than
/// staying empty — a `−` that wrote `null` again would be a button with no effect.
fn stepped(v: &Value, by: f64) -> Value {
    let n = match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        _ => 0.0,
    };
    Value::from(n + by)
}

/// A click on one of a number field's two buttons. A click is one act, not a drag, so it is sent as
/// soon as it happens: the window a keystroke waits for (ADR 0032 §8) would only make a button feel
/// stuck, and the field's display is written either way.
fn on_step(
    by: f64,
    slot: RwSignal<Value>,
    field: Option<RwSignal<Value>>,
    tag: Option<String>,
    ctx: Ctx,
) -> impl Fn(web_sys::MouseEvent) + 'static {
    move |_: web_sys::MouseEvent| {
        let next = stepped(&slot.get_untracked(), by);
        slot.set(next.clone());
        if let (Some(sig), Some(name)) = (field, tag.clone()) {
            sig.set(next);
            field_changed(
                &ctx,
                ctx.loom.as_ref(),
                &name,
                Some(accrete::Emit::IMMEDIATE),
            );
        }
    }
}

/// One of a number field's two buttons: `label` is what it says, `by` what it adds.
fn step_button(
    label: &'static str,
    by: f64,
    slot: RwSignal<Value>,
    field: Option<RwSignal<Value>>,
    tag: Option<String>,
    ctx: Ctx,
) -> AnyView {
    let lock_ctx = ctx.clone();
    button()
        .class("step")
        // `type="button"`: a stepper inside a form must not submit it.
        .attr("type", "button")
        .attr("disabled", move || {
            locked(lock_ctx.loom.as_ref()).then_some("")
        })
        .on(ev::click, on_step(by, slot, field, tag, ctx.clone()))
        .child(label)
        .into_any()
}

/// One keystroke. A tagged field writes the loom's copy on every change, so a
/// later submit packs what is on screen; whether a change is also a send is the
/// loom's decision (`attrs.submit`), never the field's.
fn on_input(
    kind: Option<InputKind>,
    slot: RwSignal<Value>,
    field: Option<RwSignal<Value>>,
    tag: Option<String>,
    emit: accrete::Emit,
    ctx: Ctx,
) -> impl Fn(web_sys::Event) + 'static {
    move |event: web_sys::Event| {
        let parsed = parse(&kind, &target_value(&kind, event.target()));
        // The display is written on the keystroke, always. Only what the loom hears is timed (ADR 0032
        // §6), which is why typing never lags behind a `debounce`.
        slot.set(parsed.clone());
        // The value goes where the loom keeps it, and nowhere else: a field has no exit of its own
        // (ADR 0032 §2), so an untagged field is a display and nothing more.
        if let (Some(sig), Some(name)) = (field, tag.clone()) {
            sig.set(parsed);
            field_changed(&ctx, ctx.loom.as_ref(), &name, Some(emit));
        }
    }
}

/// The chord an Enter keydown carries: plain Enter is `Some(None)`, one of the three modifiers
/// alone is `Some(Some(..))`, and any other combination (Meta, or two modifiers) matches no trigger.
fn enter_chord(ev: &web_sys::KeyboardEvent) -> Option<Option<accrete::EnterModifier>> {
    if ev.meta_key() {
        return None;
    }
    match (ev.ctrl_key(), ev.alt_key(), ev.shift_key()) {
        (false, false, false) => Some(None),
        (true, false, false) => Some(Some(accrete::EnterModifier::ctrl)),
        (false, true, false) => Some(Some(accrete::EnterModifier::alt)),
        (false, false, true) => Some(Some(accrete::EnterModifier::shift)),
        _ => None,
    }
}

/// Insert text at the caret by hand. Chromium only gives Shift+Enter a native line break;
/// Ctrl+Enter and Alt+Enter have none, so the field writes it through `setRangeText` and announces
/// it as an `input` event for its own value handler. Tab with no candidates uses the same path
/// with a literal tab (ADR 0107).
fn insert_text(ev: &web_sys::KeyboardEvent, text: &str) {
    let Some(target) = ev.target() else {
        return;
    };
    let Some(el) = target.dyn_ref::<web_sys::HtmlTextAreaElement>() else {
        return;
    };
    ev.prevent_default();
    let caret = el
        .selection_start()
        .ok()
        .flatten()
        .unwrap_or_else(|| el.value().encode_utf16().count() as u32);
    if el.set_range_text(text).is_err() {
        return;
    }
    let _ = el.set_selection_range(caret + 1, caret + 1);
    if let Ok(input) = web_sys::Event::new("input") {
        let _ = el.dispatch_event(&input);
    }
}

fn insert_newline(ev: &web_sys::KeyboardEvent) {
    insert_text(ev, "\n");
}

/// Tell a template picker's active row to stand down (after accepting, or on a new keystroke).
fn clear_active(auto: &Option<Autocomplete>) {
    if let Some(a) = auto {
        let _ = a.with_driver(|d| (d.clear_active)());
    }
}

/// Enter, Tab and the candidate menu (ADR 0107).
///
/// Tab never leaves a text-like field: with a template picker that has rows it moves the picker's
/// active row; with none, a multiline field inserts a literal tab and a single-line field swallows
/// it. Enter accepts the active candidate when there is one (before the loom's own Enter work);
/// otherwise the field's `newline` chord inserts a line break and every other chord is handed to
/// the nearest enclosing loom whose `enter` trigger matches it.
fn on_key(
    multiline: bool,
    newline: Option<accrete::EnterModifier>,
    field: Option<RwSignal<Value>>,
    ctx: Ctx,
    autocomplete: Option<Autocomplete>,
    trap_tab: bool,
) -> impl Fn(web_sys::KeyboardEvent) + 'static {
    move |ev: web_sys::KeyboardEvent| {
        if ev.is_composing() {
            return;
        }
        let key = ev.key();
        if key == "Tab" {
            if !trap_tab {
                return;
            }
            ev.prevent_default();
            let mut handled = false;
            if let Some(a) = &autocomplete {
                handled = a
                    .with_driver(|d| {
                        if (d.has_rows)() {
                            (d.move_by)(if ev.shift_key() { -1 } else { 1 });
                            true
                        } else {
                            false
                        }
                    })
                    .unwrap_or(false);
            }
            if !handled && multiline && !ev.shift_key() {
                insert_text(&ev, "\t");
            }
            return;
        }
        if key != "Enter" {
            return;
        }
        if let Some(a) = &autocomplete {
            let active = a.with_driver(|d| (d.has_active)()).unwrap_or(false);
            if active {
                ev.prevent_default();
                let _ = a.with_driver(|d| (d.choose_active)());
                return;
            }
        }
        let Some(chord) = enter_chord(&ev) else {
            return;
        };
        if multiline && newline.is_some() && chord == newline {
            insert_newline(&ev);
            return;
        }
        if field.is_some() && enter_pressed(&ctx, ctx.loom.as_ref(), chord) {
            ev.prevent_default();
        }
    }
}

/// A field: `source` is what it shows, `kind` is what kind of field it is (element type and parse, one
/// declaration), `tag` is what a loom calls it (ADR 0032). `multiline` is the layout — same node.
pub fn input_(accrete: Input, ctx: &Ctx) -> AnyView {
    let ctx = ctx.clone();
    // A switch is a box, not a column of text: `flex` makes it a flex item that grows with the row, which
    // turned every checkbox into a full-width bar with the tick in the middle. Every other kind of field
    // does want that growth, so the class is added per kind rather than for all of them.
    let is_bool = accrete.kind().is_some_and(|k| k.is_bool());
    let mut traits: Vec<String> = vec!["is-shadow".into()];
    if !is_bool {
        traits.push("flex".into());
    }
    common_traits(&accrete, &mut traits);
    let internal_str = traits.join(" ");
    let external = external_classes(&accrete);

    // ADR 0082 (revised): `children` is the field's internal layout template. A nested `input`
    // node marks the hole for the real editable control; without a hole the old behavior stays
    // (children before the editable element). The box is the wrapper then, so the editable
    // element inside drops its own edge (`.input-inner`) and the page's classes move to the box.
    // A switch (`bool`) has no field box of its own: its content sits before the checkbox unless
    // a template provides a hole.
    let kind = accrete.kind().cloned();
    let is_number = kind.as_ref().is_some_and(|k| k.is_number());
    let children = accrete.children.clone().filter(|nodes| !nodes.is_empty());
    let hole_count = children.as_deref().map(count_holes).unwrap_or(0);
    if hole_count > 1 {
        tracing::error!(
            "input template has {hole_count} holes (`type: input`); at most one hole is allowed"
        );
        return ().into_any();
    }
    let template = if hole_count == 1 {
        let marker = next_hole_marker();
        let mut hole_class = None;
        let marked = marked_template(children.as_deref().unwrap_or(&[]), &marker, &mut hole_class);
        Some((marked, marker, hole_class))
    } else {
        None
    };
    let hole_classes = template.as_ref().and_then(|(_, _, c)| c.clone());
    let boxed = children.is_some() && !is_bool;
    // The host root carries the field's state words left of `_` (checkbox / boxed / multiline);
    // its traits are empty — the painted field styling lives on the inner control.
    let mut host_own: Vec<String> = vec!["input".into(), "rough-host".into()];
    if is_bool {
        host_own.push("checkbox".into());
    }
    if boxed {
        host_own.push("boxed".into());
    }
    if accrete.multiline() {
        host_own.push("multiline".into());
    }
    let host_class = root_class("input", &host_own.join(" "), "");
    // Hole classes belong to the root of the control placed in the hole: the editable element
    // for text/textarea/switch, the stepper wrapper for numbers (which carries its inner input).
    // Neither the control nor the box is a component root; they carry `own _ traits __ external`
    // without a marker (ADR 0093), and the consumer classes that land on them (hole classes / the
    // outer input's attrs.class).
    let el_css = if is_number {
        if boxed {
            "input-inner".to_owned()
        } else {
            inner_class("input", &internal_str, &external)
        }
    } else if boxed {
        if template.is_some() {
            inner_class("input-inner", "", hole_classes.as_deref().unwrap_or(&[]))
        } else {
            "input-inner".to_owned()
        }
    } else {
        let mut ext = external.clone();
        if let Some(extra) = &hole_classes {
            ext.extend(extra.iter().cloned());
        }
        inner_class("input", &internal_str, &ext)
    };
    let box_css = if boxed {
        inner_class("input input-box", &internal_str, &external)
    } else {
        String::new()
    };
    let stepper_css = inner_class(
        "stepper",
        "touch-edit flex",
        hole_classes.as_deref().unwrap_or(&[]),
    );

    // A tagged field belongs to its loom: its value lives in the loom's
    // signal and the loom's sink is the only exit. No tag = no member, and the
    // field keeps its own exit.
    let tag = accrete.tag.clone().filter(|t| !t.is_empty());
    let field = tag
        .as_ref()
        .and_then(|t| ctx.loom.as_ref().and_then(|b| b.field(t)));
    // When this field's typing reaches the loom: `emit` on the wire, a 250 ms debounce when it says
    // nothing (ADR 0032 §8). Enter and buttons bypass it — they go through `submit`, which packs the
    // field's current value.
    let emit = accrete.emission();

    // Initial value: the loom's copy, else the source literal. A field does
    // not subscribe to the slot it writes (a self read/write loop restores what
    // was just sent).
    let is_switch = is_bool;
    let initial = match field {
        Some(sig) => sig.get_untracked(),
        // A switch shows the state it is SET to, including the one the far side set: its value is its display,
        // which a text field's is not (that is why a field otherwise takes its literal and never reads its own
        // slot — typing would be undone by the echo of what was just sent).
        None if is_switch => {
            value_of(&ctx, accrete.value_source().as_ref(), false).unwrap_or(Value::Bool(false))
        }
        None => accrete
            .value_source()
            .and_then(|b| b.default)
            .map(|v| accrete::json::to_value(&v))
            .unwrap_or_else(|| default_option_jskind(&kind)),
    };
    let slot = RwSignal::new(initial);

    // A field's display follows the loom's copy, so `reset: clear`/`default` shows up in the box. Writing an
    // equal value notifies nobody, so following the very signal this input writes costs no loop.
    if let Some(sig) = field {
        Effect::new(move |_| slot.set(sig.get()));
    }

    // Writing a switch is idempotent (checked = value), so following the slot costs no loop: the write lands in
    // the same place the read comes from and an equal value notifies nobody.
    if is_switch {
        let src = accrete.value_source();
        let ctx2 = ctx.clone();
        Effect::new(move |_| {
            if let Some(v) = value_of(&ctx2, src.as_ref(), true) {
                slot.set(Value::Bool(v.as_bool().unwrap_or(false)));
            }
        });
    } else if accrete.tag.is_none() {
        // Untagged = no uplink (ADR 0032 §2), so following the source slot cannot echo its own send; it is
        // a display, and it must show what the slot streams, not its literal forever.
        let src = accrete.value_source();
        let ctx2 = ctx.clone();
        Effect::new(move |_| {
            if let Some(v) = value_of(&ctx2, src.as_ref(), true) {
                slot.set(v);
            }
        });
    }

    // A loom that has used up its `sends` disables every field under it (ADR 0032 §5): the count says
    // "no more", and a box nobody can use should not take a click. `disabled` is presence, not value, so an
    // absent attribute is how "not locked" is spelled.
    let locked_ctx = ctx.clone();
    let is_locked = move || locked(locked_ctx.loom.as_ref()).then_some("");

    // The element keeps its own text once someone types in it, and a binding that writes the same string it
    // wrote last time is skipped — so a reset (`clear`/`default`) would change the signal and leave the box
    // full. This pushes the value onto the element whenever they disagree, which is idempotent for the
    // ordinary case (`slot` == element) and the only way a reset becomes visible.
    //
    // What it pushes is the **draft**, not the signal's own spelling: a box re-written from the parse after
    // every keystroke loses the caret (`1` comes back as `1.0`, so the `8` lands at the end and the field
    // holds `1.08`). Text survives that round trip; a number does not.
    let draft = RwSignal::new(display_of(&slot.get_untracked()));
    let node_el = NodeRef::<leptos::html::Input>::new();
    let node_area = NodeRef::<leptos::html::Textarea>::new();
    {
        let switch = is_switch;
        let kind = kind.clone();
        Effect::new(move |_| {
            let incoming = slot.get();
            // A write this box did not make (a reset, another writer) replaces the draft; this box's own write
            // comes back as the parse of the draft, so it is left alone and the caret stays put.
            if parse(&kind, &draft.get_untracked()) != incoming {
                draft.set(display_of(&incoming));
            }
            let want = draft.get_untracked();
            if let Some(el) = node_el.get_untracked() {
                // A checkbox shows `checked`, not `value`, and it has the same memory problem: a reset that
                // writes `false` onto a box the reader ticked would otherwise only reach the signal.
                if switch {
                    let on = slot.get().as_bool().unwrap_or(false);
                    if el.checked() != on {
                        el.set_checked(on);
                    }
                } else if el.value() != want {
                    el.set_value(&want);
                }
            }
            if let Some(el) = node_area.get_untracked() {
                if el.value() != want {
                    el.set_value(&want);
                }
                mark_multiline(&el);
            }
        });
    }

    // ADR 0107: a picker inside this field's template is its candidate list (autocomplete). The
    // accept callback writes the chosen row's label as the field's value through the same path
    // typing takes (draft, slot, field + change); the cell receives the picker's driver once the
    // template renders under `field_box`.
    let autocomplete = children.is_some().then(|| {
        let kind = kind.clone();
        let tag = tag.clone();
        let ctx_accept = ctx.clone();
        let slot_a = slot;
        let draft_a = draft;
        let field_a = field;
        let node_el_a = node_el;
        let node_area_a = node_area;
        Autocomplete {
            accept: Arc::new(move |text: &str| {
                let parsed = parse(&kind, text);
                draft_a.set(text.to_string());
                slot_a.set(parsed.clone());
                if let Some(el) = node_el_a.get_untracked() {
                    el.set_value(text);
                }
                if let Some(el) = node_area_a.get_untracked() {
                    el.set_value(text);
                    mark_multiline(&el);
                }
                if let (Some(sig), Some(name)) = (field_a, tag.clone()) {
                    sig.set(parsed);
                    field_changed(
                        &ctx_accept,
                        ctx_accept.loom.as_ref(),
                        &name,
                        Some(accrete::Emit::IMMEDIATE),
                    );
                }
            }),
            driver: Arc::new(std::sync::Mutex::new(None)),
        }
    });

    let ph_src = accrete.placeholder_source();
    let placeholder = value_of(&ctx, ph_src.as_ref(), false)
        .and_then(|d| d.as_str().map(String::from));

    let ty = kind.as_ref().map(|k| k.input_type()).unwrap_or("text");

    if accrete.multiline() {
        // A textarea shows its value as content; the display is a snapshot of the signal, which now
        // follows the loom, so a reset shows up without touching the element by hand.
        let text = match slot.get_untracked() {
            Value::Number(n) => n.to_string(),
            Value::Bool(b) => b.to_string(),
            v => v.as_str().unwrap_or("").to_string(),
        };
        let auto_clear = autocomplete.clone();
        let base = textarea()
            .class(el_css.as_str())
            .attr("rows", "1")
            .attr("disabled", is_locked)
            .node_ref(node_area)
            .child(text)
            .on(
                ev::input,
                on_input(kind.clone(), slot, field, tag.clone(), emit, ctx.clone()),
            )
            .on(ev::input, move |_event: web_sys::Event| {
                clear_active(&auto_clear);
                if let Some(el) = node_area.get_untracked() {
                    mark_multiline(&el);
                }
            })
            .on(
                ev::keydown,
                on_key(
                    true,
                    accrete.newline(),
                    field,
                    ctx.clone(),
                    autocomplete.clone(),
                    true,
                ),
            );
        let el = match placeholder {
            Some(ph) => base.placeholder(ph).into_any(),
            None => base.into_any(),
        };
        let template_ref = template
            .as_ref()
            .map(|(nodes, marker, _)| (nodes.as_slice(), marker.as_str()));
        let content = if boxed {
            field_box(
                &ctx,
                &box_css,
                children.as_deref(),
                template_ref,
                el,
                autocomplete.as_ref(),
            )
        } else {
            el
        };
        return rough::field_host(&ctx, seed_of(&accrete), host_class.clone(), content);
    }

    let value = move || draft.get();
    let checked = move || slot.get().as_bool().unwrap_or(false);
    let bool_kind = kind.as_ref().is_some_and(|k| k.is_bool());
    let auto_clear = autocomplete.clone();
    let auto_key = if bool_kind {
        None
    } else {
        autocomplete.clone()
    };

    // An input states a form, not a domain (ADR 0050): the element type is the whole of it, and an
    // interval belongs to the picker that takes one by dragging.
    let base = input()
        .class(el_css.as_str())
        .r#type(ty)
        .attr("disabled", is_locked)
        .node_ref(node_el)
        .on(
            ev::input,
            on_input(kind.clone(), slot, field, tag.clone(), emit, ctx.clone()),
        )
        .on(ev::input, move |_event: web_sys::Event| {
            clear_active(&auto_clear);
        })
        .on(
            ev::keydown,
            on_key(false, None, field, ctx.clone(), auto_key, !bool_kind),
        );
    let el = match (bool_kind, placeholder) {
        (true, Some(ph)) => base.checked(checked).placeholder(ph).into_any(),
        (true, None) => base.checked(checked).into_any(),
        (false, Some(ph)) => base.value(value).placeholder(ph).into_any(),
        (false, None) => base.value(value).into_any(),
    };
    // A NUMBER HAS NO GESTURE OF ITS OWN (ADR 0050): the browser's spinner is a few pixels tall and
    // only reachable by hovering the exact corner, so a page that wanted "one more" had no target a
    // finger can hit. Two buttons, in the order the number line runs — minus, then plus — and only
    // where the kind is a number: a text field has nothing to count.
    if is_number {
        // Touch (PLAN 66): hold the row to open a top-layer surface and drag horizontally; the
        // preview updates the box, lifting writes the loom's copy once. Buttons keep their click.
        let touch_state = TouchState::new();
        let touch_origin = RwSignal::new(Value::Null);
        let touch_enabled = {
            let ctx = ctx.clone();
            Arc::new(move || !locked(ctx.loom.as_ref()))
        };
        let touch_hooks = TouchHooks {
            start: {
                let origin = touch_origin;
                Arc::new(move || origin.set(slot.get_untracked()))
            },
            delta: {
                let origin = touch_origin;
                Arc::new(move |dx, _dy| {
                    let base = origin.get_untracked().as_f64().unwrap_or(0.0);
                    let next = touch::drag_steps(base, dx, 10.0);
                    slot.set(Value::from(next));
                })
            },
            commit: {
                let ctx = ctx.clone();
                let tag = tag.clone();
                let origin = touch_origin;
                Arc::new(move || {
                    let planned = slot.get_untracked();
                    if planned == origin.get_untracked() || locked(ctx.loom.as_ref()) {
                        return;
                    }
                    if let (Some(sig), Some(name)) = (field, tag.as_ref()) {
                        sig.set(planned);
                        field_changed(
                            &ctx,
                            ctx.loom.as_ref(),
                            name,
                            Some(accrete::Emit::IMMEDIATE),
                        );
                    }
                })
            },
            cancel: {
                let origin = touch_origin;
                Arc::new(move || slot.set(origin.get_untracked()))
            },
        };
        let touch_body = div()
            .class("touch-surface-top")
            .child(span().class("touch-surface-label").child("value"))
            .child(
                span()
                    .class("touch-surface-value")
                    .child(move || display_of(&slot.get())),
            )
            .into_any();
        let stepper = div()
            .class(stepper_css.clone())
            .add_any_attr(touch::attrs(
                touch_state,
                touch_hooks,
                touch_enabled,
                Some("button"),
            ))
            .child(step_button(
                "−",
                -1.0,
                slot,
                field,
                tag.clone(),
                ctx.clone(),
            ))
            .child(el)
            .child(step_button("+", 1.0, slot, field, tag.clone(), ctx.clone()))
            .child(touch::surface(touch_state, touch_body));
        let stepper = stepper.into_any();
        let template_ref = template
            .as_ref()
            .map(|(nodes, marker, _)| (nodes.as_slice(), marker.as_str()));
        let content = if boxed {
            field_box(
                &ctx,
                &box_css,
                children.as_deref(),
                template_ref,
                stepper,
                autocomplete.as_ref(),
            )
        } else {
            stepper
        };
        return rough::field_host(&ctx, seed_of(&accrete), host_class.clone(), content);
    }
    let template_ref = template
        .as_ref()
        .map(|(nodes, marker, _)| (nodes.as_slice(), marker.as_str()));
    let content = if boxed {
        field_box(
            &ctx,
            &box_css,
            children.as_deref(),
            template_ref,
            el,
            autocomplete.as_ref(),
        )
    } else if children.is_some() {
        // A switch has no field box of its own: its content sits before the checkbox, or at a
        // template hole when `children` provides one.
        switch_box(&ctx, children.as_deref(), template_ref, el)
    } else {
        el
    };
    rough::field_host(&ctx, seed_of(&accrete), host_class, content)
}

#[cfg(test)]
mod parse_tests {
    use super::{display_of, parse, stepped};
    use accrete::InputKind;
    use serde_json::json;

    /// A stepper moves a number by one, and an EMPTY box starts from zero: the button writes a
    /// number either way, because a `−` that wrote `null` again would be a button with no effect —
    /// and a box holding nothing is not a box holding zero, which is why the parse differs from the
    /// step (ADR 0050).
    #[test]
    fn a_step_moves_a_number_and_an_empty_box_starts_from_zero() {
        assert_eq!(stepped(&json!(18.0), 1.0), json!(19.0));
        assert_eq!(stepped(&json!(18.0), -1.0), json!(17.0));
        assert_eq!(stepped(&json!(null), 1.0), json!(1.0));
        assert_eq!(stepped(&json!(null), -1.0), json!(-1.0));
        // The display of a stepped number is the number, never the JSON spelling: `19`, not `19.0`.
        assert_eq!(display_of(&stepped(&json!(18.0), 1.0)), "19");
    }

    fn number() -> Option<InputKind> {
        Some(InputKind::number)
    }

    /// The declared type decides the JSON the loom packs — a field that says `number` sends a number,
    /// and one that says nothing sends what was typed (a "42" in a text field stays text).
    #[test]
    fn the_declared_type_is_what_lands_in_the_object() {
        assert_eq!(parse(&number(), "42"), json!(42.0));
        assert_eq!(parse(&number(), "4.5"), json!(4.5));
        // Nothing written is nothing set — not a zero the page would then send as a choice.
        assert_eq!(parse(&number(), ""), json!(null));
        assert_eq!(parse(&number(), "  "), json!(null));
        assert_eq!(parse(&number(), "abc"), json!(null));
        let flag = Some(InputKind::bool);
        assert_eq!(parse(&flag, "true"), json!(true));
        assert_eq!(parse(&flag, "false"), json!(false));
        assert_eq!(parse(&None, "42"), json!("42"));
        assert_eq!(parse(&Some(InputKind::text), "42"), json!("42"));
    }

    /// The box says `18`, not the JSON spelling of the parse (`18.0`). A display re-read from the parse after
    /// every keystroke moves the caret: type `1`, the box becomes `1.0`, the `8` lands at the end, and the
    /// field holds `1.08`.
    #[test]
    fn an_integral_number_prints_without_its_point() {
        assert_eq!(display_of(&json!(18.0)), "18");
        assert_eq!(display_of(&json!(1.08)), "1.08");
        assert_eq!(display_of(&json!(null)), "");
        assert_eq!(display_of(&json!(true)), "true");
        assert_eq!(display_of(&json!("4.5")), "4.5");
    }
}
