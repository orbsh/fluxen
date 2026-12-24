use crate::Ctx;
use crate::ctx::render_children;
use crate::class::{common_internal, component_class, external_classes};
use crate::hooks::use_default;
use accrete::{Path, Svg};
use leptos::html::*;
use leptos::prelude::*;
use leptos::svg;

/// SVG container: `SizeAttr::size_style()` size + common CSS.
pub fn svg_(accrete: Svg, ctx: &Ctx) -> AnyView {
    let mut internal: Vec<String> = vec!["svg".into()];
    common_internal(&accrete, &mut internal);
    let css = component_class("svg", &internal.join(" "), &external_classes(&accrete));
    let style = accrete
        .attrs
        .as_ref()
        .map(|x| x.size_style())
        .unwrap_or_default();
    let children = accrete
        .children
        .as_deref()
        .map(|s| render_children(ctx, s))
        .unwrap_or_default();
    svg::svg()
        .class(css)
        .style(style)
        .child(children)
        .into_any()
}

/// SVG path: `d` comes from `source`.
pub fn path_(accrete: Path, _ctx: &Ctx) -> AnyView {
    let mut internal: Vec<String> = vec!["path".into()];
    common_internal(&accrete, &mut internal);
    let css = component_class("path", &internal.join(" "), &external_classes(&accrete));
    if let Some(x) = use_default(&accrete)
        && let Some(d) = x.as_str()
    {
        let d = d.to_string();
        svg::path().class(css).attr("d", d).into_any()
    } else {
        div().into_any()
    }
}
