use crate::Ctx;
use crate::ctx::render_children;
use accrete::Accrete;
use leptos::prelude::*;

/// Render a control's label content: its `children` when present, else the string fallback.
/// Upload, button and link share this rule (ADR 0077) — a label may be composed from nodes, while
/// the `source`/`placeholder` string remains the fallback.
pub(crate) fn label_view(ctx: &Ctx, children: &Option<Vec<Accrete>>, fallback: String) -> AnyView {
    match children.as_ref().filter(|nodes| !nodes.is_empty()) {
        Some(nodes) => render_children(ctx, nodes)
            .into_iter()
            .collect_view()
            .into_any(),
        None => fallback.into_any(),
    }
}

pub mod button;
pub use button::button_;
pub mod link;
pub use link::link_;
pub mod image;
pub use image::image_;
pub mod input;
pub use input::input_;
pub mod upload;
pub use upload::upload_;
pub mod picker;
pub use picker::picker_;
pub mod autocomplete;
pub mod color;
pub use color::color_;
pub mod datetime;
pub use datetime::datetime_;
pub mod markdown;
pub mod text;
pub use text::text_;
