use super::label_view;
use crate::Ctx;
use crate::class::{common_internal, component_class, external_classes};
use crate::hooks::{busy, locked, nearest, submit, use_source};
use crate::rough;
use accrete::{Button, SubmitMode};
use leptos::ev::click;
use leptos::html::*;
use leptos::prelude::*;
use serde_json::Value;

/// A button: the label comes from `source`, and a press submits the nearest
/// enclosing loom whose `attrs.submit` names `button`. Submitting is not a
/// third channel (ADR 0031 §2) and the button is not a party to it: the loom
/// holds the exit, the payload, the id — and the timing, which is why a button
/// carries no `sink` of its own (ADR 0039 §2, amended). Outside such a loom it
/// draws nothing, because a press there would send nothing.
///
/// A press is one submit (ADR 0032). `attrs.oneshot` therefore no longer changes
/// anything; it stays on the wire because frames still carry it.
pub fn button_(accrete: Button, ctx: &Ctx) -> AnyView {
    // The nearest enclosing loom that takes a button press owns the send; it also owns the payload
    // and the id, so the button adds nothing — not even the decision to send.
    let Some(loom) = nearest(ctx.loom.as_ref(), SubmitMode::Button) else {
        return div().into_any();
    };

    // The class list is the page's (ADR 0038 §4 recorded `button` ignoring `attrs.class` as the reason a
    // button could not be skinned; this is that one-line fix), with the pressing look as its default.
    let mut internal: Vec<String> = vec!["button".into(), "is-shadow".into(), "primary".into()];
    common_internal(&accrete, &mut internal);
    let css = component_class("button", &internal.join(" "), &external_classes(&accrete));
    let id = accrete.id.clone();
    let children = accrete.children.clone();

    let ctx = ctx.clone();
    (move || -> AnyView {
        let ctx = ctx.clone();
        let loom = loom.clone();
        let fallback = match use_source(&ctx, &accrete) {
            Some(Value::String(s)) => s,
            Some(v) => v.to_string(),
            None => "Ok".to_owned(),
        };
        let label = label_view(&ctx, &children, fallback);
        let lock_loom = loom.clone();
        button()
            .class(css.clone())
            .child(label)
            .attr("disabled", move || {
                (locked(Some(&lock_loom)) || busy(Some(&lock_loom))).then_some("")
            })
            .child(rough::drawn_border(&ctx, id.as_deref()))
            .on(click, move |_| submit(&ctx, &loom))
            .into_any()
    })
    .into_any()
}
