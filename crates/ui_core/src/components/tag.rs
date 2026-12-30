//! `tag` — a path-valued tag with a producer-fed multi-level option menu (ADR 0111).
//!
//! The value is a path of `(id, name)` pairs shown as a capsule. Clicking the capsule/placeholder
//! emits `["add", []]` on `sink`; the producer answers by writing an `["option", level, [[id, name],
//! ...]]` tuple to the `options` slot. Clicking an option emits `["add", [..., id]]`; a non-empty
//! response opens the next level, an empty list closes the menu. The clear control emits
//! `["delete", [...path ids]]`. The component never writes its own `source`: the producer updates the
//! `source` slot and the capsule follows it.

use crate::Ctx;
use crate::class::{component_class, external_classes};
use crate::hooks::value_of;
use crate::top_layer::{next_anchor_name, top_layer_hide, top_layer_show};
use accrete::Tag;
use leptos::ev;
use leptos::html::*;
use leptos::prelude::*;
use serde_json::{Value, json};

type PathItem = (Value, String);
type Level = Vec<PathItem>;

fn pairs(value: &Value) -> Vec<PathItem> {
    let mut out = Vec::new();
    let Some(items) = value.as_array() else {
        return out;
    };
    for item in items {
        let Some(pair) = item.as_array() else {
            continue;
        };
        let (Some(id), Some(name)) = (pair.first(), pair.get(1)) else {
            continue;
        };
        let name = name
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| name.to_string());
        out.push((id.clone(), name));
    }
    out
}

/// Parse the producer's `options` slot payload: `["option", level, [[id, name], ...]]`.
fn parse_option(value: &Value) -> Option<(usize, Level)> {
    let arr = value.as_array()?;
    if arr.first()?.as_str()? != "option" {
        return None;
    }
    let level = arr.get(1)?.as_u64()? as usize;
    if level == 0 {
        return None;
    }
    Some((level, pairs(arr.get(2)?)))
}

/// Self-drawn marks: a 12×12 stroke icon; no text glyphs in the capsule or its controls.
fn drawn(kind: &str) -> AnyView {
    let d = match kind {
        "plus" => "M6 2.6v6.8M2.6 6h6.8",
        _ => "M3 3l6 6M9 3l-6 6",
    };
    leptos::svg::svg()
        .class("tag-mark")
        .attr("viewBox", "0 0 12 12")
        .attr("fill", "none")
        .attr("stroke", "currentColor")
        .attr("stroke-width", "1.3")
        .attr("stroke-linecap", "round")
        .attr("aria-hidden", "true")
        .child(leptos::svg::path().attr("d", d))
        .into_any()
}

fn apply_option(level: usize, items: Level, open: RwSignal<bool>, levels: RwSignal<Vec<Level>>) {
    if items.is_empty() {
        open.set(false);
        levels.update(|levels| levels.truncate(level.saturating_sub(1)));
        return;
    }
    levels.update(|levels| {
        levels.truncate(level.saturating_sub(1));
        while levels.len() + 1 < level {
            levels.push(Vec::new());
        }
        levels.push(items);
    });
    open.set(true);
}

pub fn tag_(accrete: Tag, ctx: &Ctx, id: String) -> AnyView {
    let attrs = accrete.attrs.clone().unwrap_or_default();
    let placeholder = attrs.placeholder.clone().unwrap_or_else(|| "＋".into());
    let leaf_only = attrs.leaf_only.unwrap_or(false);
    let clearable = attrs.clearable.unwrap_or(true);

    let initial = value_of(ctx, accrete.value_source().as_ref(), false)
        .map(|value| pairs(&value))
        .unwrap_or_default();
    let path = RwSignal::new(initial.clone());
    let picked = RwSignal::new(
        initial
            .iter()
            .map(|(id, _)| id.clone())
            .collect::<Vec<Value>>(),
    );
    let levels = RwSignal::new(Vec::<Level>::new());
    let open = RwSignal::new(false);
    let anchor = next_anchor_name("tag");
    let menu_ref = NodeRef::<Div>::new();
    let scrim_ref = NodeRef::<Div>::new();

    let emit = {
        let ctx = ctx.clone();
        let sink = accrete.value_sink();
        let node_id = if id.is_empty() {
            None
        } else {
            Some(id.clone())
        };
        move |payload: Value| {
            if let Some(sink) = sink.as_ref() {
                ctx.emit(sink, node_id.clone(), payload);
            }
        }
    };

    // The value slot is producer-owned: follow it when the server writes the new path.
    let source = accrete.value_source();
    {
        let ctx = ctx.clone();
        Effect::new(move |_| {
            if let Some(value) = value_of(&ctx, source.as_ref(), true) {
                let next = pairs(&value);
                picked.set(next.iter().map(|(id, _)| id.clone()).collect());
                path.set(next);
            }
        });
    }
    // The menu channel: one option tuple per write.
    if let Some(options) = accrete.options_source() {
        let ctx = ctx.clone();
        Effect::new(move |_| {
            if let Some(value) = value_of(&ctx, Some(&options), true)
                && let Some((level, items)) = parse_option(&value)
            {
                apply_option(level, items, open, levels);
            }
        });
    }

    let mut own = vec!["tag".to_string()];
    if !id.is_empty() {
        own.push(id.clone());
    }
    let css = component_class("tag", &own.join(" "), "", &external_classes(&accrete));

    let on_toggle = {
        let emit = emit.clone();
        move |ev: web_sys::MouseEvent| {
            ev.stop_propagation();
            if open.get_untracked() {
                open.set(false);
            } else {
                open.set(true);
                emit(json!(["add", []]));
            }
        }
    };
    let on_add = on_toggle.clone();
    let trigger_view = move || -> AnyView {
        let current = path.get();
        if current.is_empty() {
            return ().into_any();
        }
        let items: Vec<PathItem> = if leaf_only {
            current.last().cloned().into_iter().collect()
        } else {
            current
        };
        let last = items.len().saturating_sub(1);
        let on_toggle = on_toggle.clone();
        let segs = items
            .into_iter()
            .enumerate()
            .map(|(idx, (_, name))| {
                span()
                    .class(if idx == last {
                        "tag-seg is-leaf"
                    } else {
                        "tag-seg"
                    })
                    .child(name)
                    .into_any()
            })
            .collect_view();
        button()
            .class("tag-trigger")
            .attr("type", "button")
            .attr("aria-haspopup", "listbox")
            .add_any_attr(ev::on(ev::click, on_toggle).into_any_attr())
            .child(segs)
            .into_any()
    };

    let on_clear = {
        let emit = emit.clone();
        move |ev: web_sys::MouseEvent| {
            ev.stop_propagation();
            let ids: Vec<Value> = path
                .get_untracked()
                .iter()
                .map(|(id, _)| id.clone())
                .collect();
            emit(json!(["delete", ids]));
            picked.set(Vec::new());
            open.set(false);
            levels.set(Vec::new());
        }
    };

    // Menu and scrim live in the top layer: a tag inside a transformed/scrolled ancestor (a tiles
    // row, a task tree inside a card) must not be clipped or stacked under following rows.
    Effect::new(move |_| {
        if open.get() {
            if let Some(el) = scrim_ref.get() {
                top_layer_show(&el);
            }
            if let Some(el) = menu_ref.get() {
                top_layer_show(&el);
            }
        } else {
            if let Some(el) = menu_ref.get() {
                top_layer_hide(&el);
            }
            if let Some(el) = scrim_ref.get() {
                top_layer_hide(&el);
            }
        }
    });
    let esc = leptos::leptos_dom::helpers::window_event_listener(ev::keydown, move |ev| {
        if ev.key() == "Escape" && open.get_untracked() {
            open.set(false);
        }
    });
    on_cleanup(move || esc.remove());

    let add_label = placeholder.clone();
    let root = div()
        .class(css)
        .style(format!("position: relative; anchor-name: {anchor};"))
        .attr("role", "group")
        .child(trigger_view)
        .child(move || -> AnyView {
            if !clearable || path.get().is_empty() {
                return ().into_any();
            }
            let on_clear = on_clear.clone();
            button()
                .class("tag-clear")
                .attr("type", "button")
                .attr("aria-label", "clear tag")
                .add_any_attr(ev::on(ev::click, on_clear).into_any_attr())
                .child(drawn("close"))
                .into_any()
        })
        .child(
            button()
                .class("tag-add")
                .attr("type", "button")
                .attr("aria-label", add_label.clone())
                .attr("title", add_label)
                .attr("aria-haspopup", "listbox")
                .add_any_attr(ev::on(ev::click, on_add).into_any_attr())
                .child(drawn("plus")),
        )
        .child(move || -> AnyView {
            if !open.get() {
                return ().into_any();
            }
            div()
                .class("tag-scrim")
                .attr("popover", "manual")
                .style(
                    "position: fixed; inset: 0; width: 100vw; height: 100vh; margin: 0; \
                     padding: 0; border: 0; background: transparent; overflow: visible;",
                )
                .node_ref(scrim_ref)
                .add_any_attr(
                    ev::on(ev::click, move |_ev: web_sys::MouseEvent| open.set(false))
                        .into_any_attr(),
                )
                .into_any()
        })
        .child(move || -> AnyView {
            if !open.get() {
                return ().into_any();
            }
            let place = format!(
                "position: fixed; inset: auto; position-anchor: {anchor}; \
                 position-area: bottom span-right; min-width: anchor-size(width); \
                 margin: 0; padding: 0; border: 0; background: transparent; overflow: visible;"
            );
            let emit_inner = emit.clone();
            div()
                .class("tag-pop")
                .attr("popover", "manual")
                .attr("data-pos", "bl")
                .style(place)
                .node_ref(menu_ref)
                .child(move || -> AnyView {
                    let emit = emit_inner.clone();
                    let columns = levels.get();
                    if columns.is_empty() {
                        return div()
                            .class("tag-menu")
                            .child(div().class("tag-empty").child("…"))
                            .into_any();
                    }
                    let picked_now = picked;
                    let mut col_views: Vec<AnyView> = Vec::new();
                    for (idx, items) in columns.iter().enumerate() {
                        let mut rows: Vec<AnyView> = Vec::new();
                        for (item_id, item_name) in items {
                            let option_id = item_id.clone();
                            let option_id_selected = item_id.clone();
                            let option_id_payload = item_id.clone();
                            let option_name = item_name.clone();
                            let emit = emit.clone();
                            let is_selected =
                                move || picked_now.get().get(idx) == Some(&option_id_selected);
                            let on_pick = move |ev: web_sys::MouseEvent| {
                                ev.stop_propagation();
                                let mut ids: Vec<Value> = picked_now
                                    .get_untracked()
                                    .iter()
                                    .take(idx)
                                    .cloned()
                                    .collect();
                                ids.push(option_id_payload.clone());
                                picked_now.set(ids.clone());
                                emit(json!(["add", ids]));
                            };
                            rows.push(
                                button()
                                    .class(move || -> &'static str {
                                        if is_selected() {
                                            "tag-option is-selected"
                                        } else {
                                            "tag-option"
                                        }
                                    })
                                    .attr("type", "button")
                                    .attr("data-option-id", option_id.to_string())
                                    .add_any_attr(ev::on(ev::click, on_pick).into_any_attr())
                                    .child(option_name)
                                    .into_any(),
                            );
                        }
                        col_views.push(
                            div()
                                .class("tag-menu-level")
                                .child(rows.into_iter().collect_view())
                                .into_any(),
                        );
                    }
                    div()
                        .class("tag-menu")
                        .child(col_views.into_iter().collect_view())
                        .into_any()
                })
                .into_any()
        });
    root.into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_paths_and_option_tuples() {
        let path = pairs(&json!([[1, "a"], ["2", "b"]]));
        assert_eq!(path.len(), 2);
        assert_eq!(path[0].1, "a");
        assert_eq!(path[1].0, json!("2"));

        let (level, items) = parse_option(&json!(["option", 2, [[4, "d"], [5, "e"]]])).unwrap();
        assert_eq!(level, 2);
        assert_eq!(items.len(), 2);
        assert!(parse_option(&json!(["close"])).is_none());
        assert!(parse_option(&json!(["option", 0, []])).is_none());
    }
}
