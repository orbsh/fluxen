//! Entry point for container and leaf components. The `gen_dispatch!` macro dispatches to `crate::components::*_`,
//! so every component function is re-exported here, making them visible in the `crate::components` namespace.
pub mod frame;
pub use frame::frame_;
pub mod addon;
pub mod tiles_query;
pub use addon::addon_;
pub mod loom;
pub use loom::loom_;

pub mod area;
pub use area::frame_area;

pub mod tiles;
pub use tiles::tiles_;
pub mod tree;
pub use tree::tree_;
pub mod tag;
pub use tag::tag_;
pub mod chart;
pub use chart::chart_;
pub mod entry;
pub use entry::entry_;
pub mod render;
pub use render::stamp_;
pub mod svg;
pub use svg::{path_, svg_};
pub mod glyph;
pub use glyph::glyph_;
pub mod chips;
pub use chips::chips_;

pub use crate::widgets::*;
