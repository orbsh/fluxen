use crate::Ctx;
use crate::ctx::render_accrete;
use crate::hooks::{
    field_changed, locked, use_common_css, use_source_list, use_source_untracked, value_of,
};
use crate::rough;
use accrete::{Accrete, AccreteOps, Dir, Picker, PickerKind, PickerStated, classify::Classify};
use leptos::ev;
use leptos::html::*;
use leptos::prelude::*;
use serde_json::{Value, to_value};
use std::sync::Arc;
use wasm_bindgen::JsCast;

/// A picker's menu (ADR 0031 §2): the rows come from a list plane, the current choice from `source`, and the choice
/// goes out through the enclosing `loom` (ADR 0032) when there is a `tag`.
///
/// ADR 0049 gives it three shapes, all from `attrs` and all off by default:
///
/// - `expand` — the rows fold behind the current choice and open on a click. Open and closed is this file's
///   own state: it is a gesture, not a value, so it never travels.
/// - `dir` — the rows run `row` (a row of buttons) or `col` (the default list).
/// - `multiple` — several keys may be chosen; the field then packs the list of them instead of one.
pub fn picker_(accrete: Picker, ctx: &Ctx) -> AnyView {
    // ADR 0050 §three: `kind` names the COMPONENT, not a form of one. A switch is not a menu with two
    // rows and a slider is not a menu of numbers, so neither goes through the row machinery below.
    match accrete.kind.clone() {
        Some(PickerKind::Stated(PickerStated::Number { min, max, step })) => {
            return slider_(accrete, ctx, min, max, step);
        }
        // `kind: bool` and `kind: {type: bool, labels: [...]}` are the same component — the map only
        // says which of the two values is which, so the labels ride in as a parameter, not a node.
        Some(kind) if kind.is_bool() => return switch_(accrete, ctx),
        // Absent is a menu, and so is a `text` kind (ADR 0049's three shapes are about how a menu is
        // laid out, not about which component it is).
        _ => {}
    }

    let ctx = ctx.clone();
    let attrs = accrete.attrs.clone().unwrap_or_default();
    let folded = attrs.expand.unwrap_or(false);
    let sideways = matches!(attrs.dir, Some(Dir::Row) | Some(Dir::RowReverse));
    let multiple = attrs.multiple.unwrap_or(false);

    let mut css = vec!["picker", "flex"];
    use_common_css(&mut css, &accrete);
    let css = css.join(" ");

    let tag = accrete.tag.clone().filter(|t| !t.is_empty());
    let field = tag
        .as_ref()
        .and_then(|t| ctx.loom.as_ref().and_then(|b| b.field(t)));

    // Initial value read untracked (same reason as `input_`: a component that emits must not subscribe to the
    // slot its own send writes).
    let initial = match field {
        Some(sig) => sig.get_untracked(),
        None => {
            use_source_untracked(&ctx, &accrete).unwrap_or_else(|| Value::String(String::new()))
        }
    };
    let chosen = RwSignal::new(keys_of(&initial));
    // The shown choice follows the loom's copy, so a reset shows up here too.
    if let Some(sig) = field {
        Effect::new(move |_| chosen.set(keys_of(&sig.get())));
    } else if tag.is_none() {
        // Untagged = no uplink, so the display can follow the source slot without echoing (ADR 0032 §2).
        let src = accrete.get_source().cloned();
        let ctx2 = ctx.clone();
        Effect::new(move |_| {
            if let Some(v) = value_of(&ctx2, src.as_ref(), true) {
                chosen.set(keys_of(&v));
            }
        });
    }
    let open = RwSignal::new(false);

    // A loom that used up its `sends` disables the select with its fields.
    let locked_ctx = ctx.clone();
    let is_locked = move || locked(locked_ctx.loom.as_ref()).then_some("");

    let layer = rough::drawn_border(&ctx, accrete.id.as_deref());
    let direction = if sideways {
        "flex-direction: row; align-items: center; gap: 4px;"
    } else {
        "flex-direction: column;"
    };

    let body = if folded {
        let toggle_ctx = ctx.clone();
        let toggle = move |_ev: web_sys::MouseEvent| {
            if !locked(toggle_ctx.loom.as_ref()) {
                open.set(!open.get_untracked());
            }
        };
        let close = move |_ev: web_sys::MouseEvent| open.set(false);

        let summary = {
            let ctx = ctx.clone();
            let accrete = accrete.clone();
            let tag = tag.clone();
            move || {
                row_views(
                    &ctx, &accrete, &tag, chosen, field, folded, multiple, open, true,
                )
            }
        };
        let menu = {
            let ctx = ctx.clone();
            let accrete = accrete.clone();
            let tag = tag.clone();
            // The fold is a box like any other: a surface with an edge and a shadow in the plain skin, and the
            // same box drawn by the pen under the skin (`is-border` + `is-shadow` are the stylesheet's handles
            // for exactly that swap). The positioning sits on a wrapper, because the skin gives `.is-border`
            // `position: relative` and an absolutely positioned menu has to stay where it was put.
            let place =
                "position: absolute; top: calc(100% + 4px); left: 0; z-index: 30; min-width: 100%;";
            let box_style = format!(
                "padding: 4px; display: flex; {direction} background: var(--surface); \
                 border-radius: var(--round);"
            );
            move || {
                open.get().then(|| {
                    let ctx_box = ctx.clone();
                    div()
                        .style(place)
                        .child(
                            div()
                                .class("picker-menu is-border is-shadow")
                                .style(box_style.clone())
                                .child(row_views(
                                    &ctx, &accrete, &tag, chosen, field, folded, multiple, open,
                                    false,
                                ))
                                .child(rough::drawn_border(&ctx_box, None)),
                        )
                        .into_any()
                })
            }
        };

        // ADR 0049: Escape closes the fold — the scrim is pointer-only, so the keyboard needs its own leg.
        let esc =
            leptos::leptos_dom::helpers::window_event_listener(leptos::ev::keydown, move |ev| {
                if ev.key() == "Escape" && open.get_untracked() {
                    open.set(false);
                }
            });
        on_cleanup(move || esc.remove());
        div()
            .style("position: relative;")
            .child(
                div()
                    .class("picker-trigger flex row as-stretch")
                    .style("align-items: center; gap: 6px; cursor: pointer;")
                    .on(ev::click, toggle)
                    .child(summary)
                    .child(span().class("muted").child("▾")),
            )
            .child(move || {
                open.get().then(|| {
                    div()
                        .class("picker-scrim")
                        .style("position: fixed; inset: 0; z-index: 20;")
                        .on(ev::click, close)
                        .into_any()
                })
            })
            .child(menu)
            .into_any()
    } else {
        // The plain form hangs the rows straight on the box: a wrapper would sit between the select and its
        // rows, and readers (a gate, a stylesheet) would have to reach around it.
        let ctx = ctx.clone();
        let accrete = accrete.clone();
        let tag = tag.clone();
        div()
            .child(move || {
                row_views(
                    &ctx, &accrete, &tag, chosen, field, folded, multiple, open, false,
                )
            })
            .into_any()
    };

    if folded {
        div()
            .class(css.clone())
            .style(direction.to_string())
            .attr("aria-disabled", is_locked.clone())
            .child(body)
            .child(layer)
            .into_any()
    } else {
        // Unfolded: the rows are the box's children, as they were before ADR 0049 — no wrapper between the
        // select and its rows.
        let ctx = ctx.clone();
        let accrete = accrete.clone();
        let tag = tag.clone();
        div()
            .class(css.clone())
            .style(direction.to_string())
            .attr("aria-disabled", is_locked.clone())
            .child(move || {
                row_views(
                    &ctx, &accrete, &tag, chosen, field, folded, multiple, open, false,
                )
            })
            .child(layer)
            .into_any()
    }
}

/// The readout's spelling: an integral float prints without its `.0`, so a choice of `18` reads as `18`
/// rather than as the JSON spelling `18.0` (the same rule `input`'s number box follows).
fn display_number(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// The name the hand draws by: the tag if it has one, else the id — the same rule as `input`'s seed.
fn seed_of(accrete: &Picker) -> Option<&str> {
    accrete.tag.as_deref().or(accrete.id.as_deref())
}

/// A slider (ADR 0050 §three): `kind: {type: number, min, max, step?}`.
///
/// The element is a native range input, because the interval IS the control's declaration: the browser
/// clamps to it, and the keyboard (arrows, Home/End) and the touch drag come for free rather than from
/// us. `step: None` is `step="any"` — a smooth drag, no detents; HTML refuses a step of zero, which is
/// why a declared `0` was read back as `None` before it ever reached this function.
///
/// A drag writes the loom's copy on every move, the way typing does, and whether a move is also a SEND
/// is the loom's decision (`emit`) — never the field's.
fn slider_(accrete: Picker, ctx: &Ctx, min: f64, max: f64, step: Option<f64>) -> AnyView {
    let ctx = ctx.clone();
    let tag = accrete.tag.clone().filter(|t| !t.is_empty());
    let field = tag
        .as_ref()
        .and_then(|t| ctx.loom.as_ref().and_then(|b| b.field(t)));
    // A picker carries no `emit` of its own: a menu row is a click and sends at once. A DRAG is a
    // stream of moves, so it takes the loom's default timing (`None` = the 250 ms debounce, ADR 0032
    // §8) rather than one frame per pixel.

    // A slider has to show A number, and the interval says which ones are legal: the field's value, else
    // the source literal, else the bottom of the range — never a value outside it.
    let initial = match field {
        Some(sig) => sig.get_untracked().as_f64(),
        None => value_of(&ctx, accrete.get_source(), false).and_then(|v| v.as_f64()),
    }
    .unwrap_or(min)
    .clamp(min, max);
    let slot = RwSignal::new(initial);

    if let Some(sig) = field {
        // A write this control did not make (a reset, another writer) moves the handle. Writing the value
        // the handle already shows is skipped, so following the signal this control writes costs no loop.
        Effect::new(move |_| {
            let Some(v) = sig.get().as_f64() else { return };
            let v = v.clamp(min, max);
            if (v - slot.get_untracked()).abs() > f64::EPSILON {
                slot.set(v);
            }
        });
    } else if tag.is_none() {
        // Untagged = no uplink (ADR 0032 §2): the display can follow the source slot without echoing.
        let src = accrete.get_source().cloned();
        let ctx2 = ctx.clone();
        Effect::new(move |_| {
            if let Some(v) = value_of(&ctx2, src.as_ref(), true).and_then(|v| v.as_f64()) {
                slot.set(v.clamp(min, max));
            }
        });
    }

    let drag = {
        let ctx = ctx.clone();
        let tag = tag.clone();
        move |ev: web_sys::Event| {
            // A spent loom (ADR 0032 §7) refuses the send, and the handle must not look like it landed.
            if locked(ctx.loom.as_ref()) {
                return;
            }
            let Some(target) = ev.target() else { return };
            let Some(el) = target.dyn_ref::<web_sys::HtmlInputElement>() else {
                return;
            };
            let v = el.value_as_number().clamp(min, max);
            slot.set(v);
            if let (Some(sig), Some(name)) = (field, tag.clone()) {
                sig.set(Value::from(v));
                field_changed(&ctx, ctx.loom.as_ref(), &name, None);
            }
        }
    };

    let disabled_ctx = ctx.clone();
    let el = input()
        .r#type("range")
        .class("slider")
        .attr("min", min.to_string())
        .attr("max", max.to_string())
        .attr(
            "step",
            match step {
                Some(s) => s.to_string(),
                None => "any".to_string(),
            },
        )
        .attr("disabled", move || {
            locked(disabled_ctx.loom.as_ref()).then_some("")
        })
        .prop("value", move || slot.get().to_string())
        .on(ev::input, drag)
        .into_any();

    let readout = span()
        .class("value muted")
        .child(move || display_number(slot.get()))
        .into_any();

    let layer = rough::drawn_border(&ctx, accrete.id.as_deref());
    div()
        .class("picker is-slider flex")
        .child(el)
        .child(readout)
        .child(layer)
        .into_any()
}

/// A switch (ADR 0050 §three): `kind: bool`. Two values and nothing to declare, so the element carries the
/// whole contract — a checkbox, whose `checked` IS the value (which is why a switch can follow the source
/// slot: writing it is idempotent).
fn switch_(accrete: Picker, ctx: &Ctx) -> AnyView {
    let labels = accrete.kind.as_ref().and_then(PickerKind::labels);
    let ctx = ctx.clone();
    let tag = accrete.tag.clone().filter(|t| !t.is_empty());
    let field = tag
        .as_ref()
        .and_then(|t| ctx.loom.as_ref().and_then(|b| b.field(t)));
    let initial = match field {
        Some(sig) => sig.get_untracked().as_bool(),
        None => value_of(&ctx, accrete.get_source(), false).and_then(|v| v.as_bool()),
    }
    .unwrap_or(false);
    let slot = RwSignal::new(initial);

    if let Some(sig) = field {
        Effect::new(move |_| slot.set(sig.get().as_bool().unwrap_or(false)));
    } else {
        let src = accrete.get_source().cloned();
        let ctx2 = ctx.clone();
        Effect::new(move |_| {
            if let Some(v) = value_of(&ctx2, src.as_ref(), true) {
                slot.set(v.as_bool().unwrap_or(false));
            }
        });
    }

    let toggle = {
        let ctx = ctx.clone();
        let tag = tag.clone();
        move |ev: web_sys::Event| {
            if locked(ctx.loom.as_ref()) {
                return;
            }
            let Some(target) = ev.target() else { return };
            let Some(el) = target.dyn_ref::<web_sys::HtmlInputElement>() else {
                return;
            };
            let on = el.checked();
            slot.set(on);
            if let (Some(sig), Some(name)) = (field, tag.clone()) {
                sig.set(Value::Bool(on));
                // A flip is already discreet: no window to wait for, like a click on a menu row.
                field_changed(
                    &ctx,
                    ctx.loom.as_ref(),
                    &name,
                    Some(accrete::Emit::IMMEDIATE),
                );
            }
        }
    };

    let disabled_ctx = ctx.clone();
    let el = input()
        .r#type("checkbox")
        .class("is-switch")
        .prop("checked", move || slot.get())
        .attr("disabled", move || {
            locked(disabled_ctx.loom.as_ref()).then_some("")
        })
        .on(ev::change, toggle)
        .into_any();

    // The two words sit on either side of the switch, off first — the order the array itself carries
    // (ADR 0050 §three). The one that is not current is dimmed rather than hidden: a switch whose
    // other word disappears makes the reader work out what it flips back to.
    let body = match labels {
        None => el,
        Some([off, on]) => {
            let word = |text: String, on_word: bool| {
                span()
                    .class("word")
                    .style(move || {
                        if slot.get() == on_word {
                            ""
                        } else {
                            "opacity: .45"
                        }
                    })
                    .child(text)
            };
            div()
                .class("switch flex")
                .child(word(off, false))
                .child(el)
                .child(word(on, true))
                .into_any()
        }
    };

    rough::field_host(&ctx, seed_of(&accrete), true, body)
}

/// The option rows as view nodes: all of them, or (for a folded select's face) only the chosen ones.
#[allow(clippy::too_many_arguments)]
fn row_views(
    ctx: &Ctx,
    accrete: &Picker,
    tag: &Option<String>,
    chosen: RwSignal<Vec<String>>,
    field: Option<RwSignal<Value>>,
    folded: bool,
    multiple: bool,
    open: RwSignal<bool>,
    only_chosen: bool,
) -> Vec<AnyView> {
    // Two sources for a menu's rows, and they are not merged (ADR 0050 §three): `candidates` is a word
    // list spelled in the frame and travels with it; the `options` slot is where rows come from data. A
    // frame that names its words means those words, so a non-empty list wins — otherwise the declared
    // vocabulary would be a field nothing draws.
    let spelled: Arc<Vec<Arc<Accrete>>> = match accrete.kind.as_ref() {
        Some(PickerKind::Stated(PickerStated::Text { candidates })) if !candidates.is_empty() => {
            Arc::new(
                candidates
                    .iter()
                    .map(|word| {
                        Arc::new(Accrete::text(accrete::Text {
                            id: Some(word.clone()),
                            source: Some(accrete::Source {
                                default: Some(Value::String(word.clone())),
                                ..Default::default()
                            }),
                            ..Default::default()
                        }))
                    })
                    .collect(),
            )
        }
        _ => Arc::new(Vec::new()),
    };
    let option = if spelled.is_empty() {
        use_source_list(ctx, accrete).unwrap_or_default()
    } else {
        spelled
    };
    let picked = chosen.get();
    let mut out: Vec<AnyView> = Vec::new();
    for (idx, child) in option.iter().enumerate() {
        let key = child.get_id().clone().unwrap_or_else(|| idx.to_string());
        let selected = picked.iter().any(|k| k == &key);
        if only_chosen && !selected {
            continue;
        }
        // Rows are shared, and `add_class` mutates: copy this row, not the whole list.
        let mut node = child.as_ref().clone();
        node.add_class("flex as-stretch");
        if selected {
            node.add_class("selected");
        }
        if only_chosen {
            // The face of a folded select is a readout, not a menu: it does not choose anything.
            out.push(div().child(render_accrete(ctx, &node)).into_any());
            continue;
        }
        let ctx_row = ctx.clone();
        let tag_row = tag.clone();
        let _value = to_value(&key).unwrap_or_else(|_| Value::String(String::new()));
        out.push(
            div()
                .on(ev::click, move |ev| {
                    ev.stop_propagation();
                    // A spent loom (ADR 0032 §7) refuses the send; the row must not look like it landed.
                    if locked(ctx_row.loom.as_ref()) {
                        return;
                    }
                    let next = clicked(&chosen.get_untracked(), &key, multiple);
                    chosen.set(next.clone());
                    // A select with no tag keeps the choice to itself: a field has no exit (ADR 0032 §2), so a
                    // loom is what sends a choice anywhere.
                    if let Some(sig) = field {
                        sig.set(pack(&next, multiple));
                        // A click is already discreet: no window to wait for.
                        field_changed(
                            &ctx_row,
                            ctx_row.loom.as_ref(),
                            tag_row.as_deref().unwrap_or_default(),
                            Some(accrete::Emit::IMMEDIATE),
                        );
                    }
                    if folded && !multiple {
                        open.set(false);
                    }
                })
                .child(render_accrete(ctx, &node))
                .into_any(),
        );
    }
    if out.is_empty() && only_chosen {
        out.push(span().class("muted").child("—").into_any());
    }
    out
}

/// The keys inside a value: one key, or a list of them. Anything else is "nothing chosen".
pub fn keys_of(value: &Value) -> Vec<String> {
    match value {
        Value::String(one) if !one.is_empty() => vec![one.clone()],
        Value::Array(items) => items
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .filter(|s| !s.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// What a set of keys packs: one key as a string, several as a list — the shape the field then carries.
pub fn pack(keys: &[String], multiple: bool) -> Value {
    if multiple {
        Value::Array(keys.iter().map(|k| Value::String(k.clone())).collect())
    } else {
        Value::String(keys.first().cloned().unwrap_or_default())
    }
}

/// The set after a click on `key`: one choice replaces, several toggle.
pub fn clicked(keys: &[String], key: &str, multiple: bool) -> Vec<String> {
    if !multiple {
        return vec![key.to_string()];
    }
    let mut next: Vec<String> = keys.to_vec();
    match next.iter().position(|k| k == key) {
        Some(at) => {
            next.remove(at);
        }
        None => next.push(key.to_string()),
    }
    next
}

#[cfg(test)]
mod picker_tests {
    use super::{clicked, display_number, keys_of, pack};
    use serde_json::{Value, json};

    /// A slider's readout is the number a person set, not the JSON spelling of the float that carries
    /// it: an interval of whole numbers would otherwise read `0`, `1.0`, `2.0`…
    #[test]
    fn a_slider_reads_the_number_not_its_float_spelling() {
        assert_eq!(display_number(18.0), "18");
        assert_eq!(display_number(-3.0), "-3");
        assert_eq!(display_number(1.5), "1.5");
    }

    #[test]
    fn a_click_replaces_or_toggles() {
        assert_eq!(clicked(&["a".into()], "b", false), vec!["b".to_string()]);
        assert_eq!(
            clicked(&["a".into()], "b", true),
            vec!["a".to_string(), "b".to_string()]
        );
        assert_eq!(
            clicked(&["a".into(), "b".into()], "a", true),
            vec!["b".to_string()]
        );
    }

    #[test]
    fn several_choices_pack_as_a_list_and_one_as_a_key() {
        assert_eq!(pack(&["a".into(), "b".into()], true), json!(["a", "b"]));
        assert_eq!(pack(&["a".into(), "b".into()], false), json!("a"));
        assert_eq!(pack(&[], false), json!(""));
    }

    #[test]
    fn a_value_reads_back_into_keys() {
        assert_eq!(keys_of(&json!("a")), vec!["a"]);
        assert_eq!(keys_of(&json!(["a", "b"])), vec!["a", "b"]);
        assert_eq!(keys_of(&json!("")), Vec::<String>::new(), "nothing chosen");
        assert_eq!(keys_of(&Value::Null), Vec::<String>::new());
        assert_eq!(keys_of(&json!([1, "a"])), vec!["a"], "only keys count");
    }
}
