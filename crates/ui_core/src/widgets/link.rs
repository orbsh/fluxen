use super::label_view;
use crate::Ctx;
use crate::class::{common_internal, component_class, external_classes};
use crate::hooks::use_source;
use accrete::Link;
use leptos::html::*;
use leptos::prelude::*;
use serde_json::Value;

/// A link: an `<a href>` with text from `source`. It carries no button surface — no border, no
/// shadow, no fill — and it does not submit an enclosing loom; the host runtime turns a same-origin
/// path click into a page turn and marks `aria-current="page"` on the matching href. A link outside
/// any runtime still works as an ordinary anchor.
pub fn link_(accrete: Link, ctx: &Ctx) -> AnyView {
    let ctx = ctx.clone();
    let mut internal: Vec<String> = vec!["link".into()];
    common_internal(&accrete, &mut internal);
    let css = component_class("link", &internal.join(" "), &external_classes(&accrete));
    let href = accrete
        .attrs
        .as_ref()
        .map(|a| a.href.clone())
        .unwrap_or_default();
    let id = accrete.id.clone();
    let children = accrete.children.clone();

    (move || -> AnyView {
        let ctx = ctx.clone();
        let fallback = match use_source(&ctx, &accrete) {
            Some(Value::String(s)) => s,
            Some(v) => v.to_string(),
            None => String::new(),
        };
        let label = label_view(&ctx, &children, fallback);
        let el = a()
            .class(css.clone())
            .attr("href", href.clone())
            .child(label);
        match id.clone() {
            Some(id) => el.attr("id", id).into_any(),
            None => el.into_any(),
        }
    })
    .into_any()
}
