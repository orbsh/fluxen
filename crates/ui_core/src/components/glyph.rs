//! Preset animated SVG glyphs (ADR 0109, replacing ADR 0104's generated geometry).
//!
//! The artwork and motion are one fixed set of inline icons taken from the AI Agent task icon
//! library. The wire only names a preset; the component builds its static SVG children and the
//! product stylesheet owns the animation classes. No geometry is computed at runtime, no cache or
//! per-instance defs id is needed, and every instance of a preset is identical except for the
//! caller's size and external classes.

use accrete::{Glyph, GlyphPreset};
use leptos::prelude::*;
use leptos::svg;

use crate::Ctx;
use crate::class::{component_class, external_classes};

fn path(d: &str) -> AnyView {
    svg::path().attr("d", d).into_any()
}

fn path_cls(class: &str, d: &str) -> AnyView {
    svg::path().class(class).attr("d", d).into_any()
}

fn circle(cx: &str, cy: &str, r: &str) -> AnyView {
    svg::circle()
        .attr("cx", cx)
        .attr("cy", cy)
        .attr("r", r)
        .into_any()
}

fn circle_cls(class: &str, cx: &str, cy: &str, r: &str) -> AnyView {
    svg::circle()
        .class(class)
        .attr("cx", cx)
        .attr("cy", cy)
        .attr("r", r)
        .into_any()
}

fn circle_fill(class: &str, cx: &str, cy: &str, r: &str) -> AnyView {
    svg::circle()
        .class(class)
        .attr("cx", cx)
        .attr("cy", cy)
        .attr("r", r)
        .attr("fill", "currentColor")
        .attr("stroke", "none")
        .into_any()
}

fn line(x1: &str, y1: &str, x2: &str, y2: &str) -> AnyView {
    svg::line()
        .attr("x1", x1)
        .attr("y1", y1)
        .attr("x2", x2)
        .attr("y2", y2)
        .into_any()
}

fn line_cls(class: &str, x1: &str, y1: &str, x2: &str, y2: &str) -> AnyView {
    svg::line()
        .class(class)
        .attr("x1", x1)
        .attr("y1", y1)
        .attr("x2", x2)
        .attr("y2", y2)
        .into_any()
}

fn line_soft(x1: &str, y1: &str, x2: &str, y2: &str) -> AnyView {
    svg::line()
        .attr("x1", x1)
        .attr("y1", y1)
        .attr("x2", x2)
        .attr("y2", y2)
        .attr("opacity", ".4")
        .into_any()
}

fn polyline(points: &str) -> AnyView {
    svg::polyline().attr("points", points).into_any()
}

fn rect(x: &str, y: &str, width: &str, height: &str, rx: &str) -> AnyView {
    svg::rect()
        .attr("x", x)
        .attr("y", y)
        .attr("width", width)
        .attr("height", height)
        .attr("rx", rx)
        .into_any()
}

fn ellipse_cls(class: &str, cx: &str, cy: &str, rx: &str, ry: &str) -> AnyView {
    svg::ellipse()
        .class(class)
        .attr("cx", cx)
        .attr("cy", cy)
        .attr("rx", rx)
        .attr("ry", ry)
        .into_any()
}

fn g(class: &str, children: Vec<AnyView>) -> AnyView {
    svg::g()
        .class(class)
        .child(children.into_iter().collect_view())
        .into_any()
}

fn preset_name(preset: GlyphPreset) -> &'static str {
    match preset {
        GlyphPreset::tool => "tool",
        GlyphPreset::workflow => "workflow",
        GlyphPreset::search => "search",
        GlyphPreset::thinking => "thinking",
        GlyphPreset::streaming => "streaming",
        GlyphPreset::document => "document",
        GlyphPreset::code => "code",
        GlyphPreset::database => "database",
        GlyphPreset::voice => "voice",
        GlyphPreset::browser => "browser",
        GlyphPreset::image => "image",
        GlyphPreset::inference => "inference",
        GlyphPreset::memory => "memory",
        GlyphPreset::done => "done",
    }
}

fn stroke_width(preset: GlyphPreset) -> &'static str {
    match preset {
        GlyphPreset::workflow => "1.8",
        GlyphPreset::done => "2.2",
        _ => "2",
    }
}

fn preset_children(preset: GlyphPreset) -> Vec<AnyView> {
    match preset {
        GlyphPreset::tool => vec![g(
            "spin",
            vec![
                circle("12", "12", "3"),
                path("M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"),
            ],
        )],
        GlyphPreset::workflow => vec![
            g(
                "spin",
                vec![
                    circle("9", "9", "2"),
                    circle("9", "9", "4.2"),
                    path("M9 3v1.5M9 13.5V15M3 9h1.5M13.5 9H15M4.8 4.8l1.1 1.1M12.1 12.1l1.1 1.1M13.2 4.8l-1.1 1.1M5.9 12.1l-1.1 1.1"),
                ],
            ),
            g(
                "spin-ccw",
                vec![
                    circle("17.5", "16.5", "1.5"),
                    circle("17.5", "16.5", "3"),
                    path("M17.5 12v1.2M17.5 19.8V21M13 16.5h1.2M20.8 16.5H22M14.3 13.3l.9.9M19.8 18.8l.9.9M20.7 13.3l-.9.9M15.2 18.8l-.9.9"),
                ],
            ),
        ],
        GlyphPreset::search => vec![g(
            "search",
            vec![
                circle("11", "11", "6.5"),
                line("19.5", "19.5", "15.8", "15.8"),
            ],
        )],
        GlyphPreset::thinking => vec![
            path_cls("star1", "M11 4l1.8 4.9L17.5 10.5l-4.7 1.8L11 17l-1.8-4.7L4.5 10.5l4.7-1.6L11 4z"),
            path_cls("star2", "M18.5 3v4M16.5 5h4"),
        ],
        GlyphPreset::streaming => vec![
            path("M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"),
            circle_fill("d1", "8", "10", "1.1"),
            circle_fill("d2", "12", "10", "1.1"),
            circle_fill("d3", "16", "10", "1.1"),
        ],
        GlyphPreset::document => vec![
            path("M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"),
            polyline("14 2 14 8 20 8"),
            line_cls("scan", "7", "14", "17", "14"),
        ],
        GlyphPreset::code => vec![
            rect("2", "4", "20", "16", "2"),
            polyline("7 10 10 13 7 16"),
            line_cls("blink", "12", "16", "17", "16"),
        ],
        GlyphPreset::database => vec![
            ellipse_cls("db1", "12", "5", "8", "3"),
            path_cls("db2", "M4 5v7c0 1.66 3.58 3 8 3s8-1.34 8-3V5"),
            path_cls("db3", "M4 12v7c0 1.66 3.58 3 8 3s8-1.34 8-3v-7"),
        ],
        GlyphPreset::voice => vec![
            line_cls("w1", "4", "9", "4", "15"),
            line_cls("w2", "8", "6", "8", "18"),
            line_cls("w3", "12", "4", "12", "20"),
            line_cls("w4", "16", "7", "16", "17"),
            line_cls("w5", "20", "10", "20", "14"),
        ],
        GlyphPreset::browser => vec![
            circle("12", "12", "9"),
            path("M3.6 9h16.8M3.6 15h16.8"),
            ellipse_cls("radar1", "12", "12", "4", "9"),
            circle_fill("radar2", "12", "12", "1.5"),
        ],
        GlyphPreset::image => vec![
            rect("3", "3", "18", "18", "2.5"),
            circle_cls("float", "8.5", "8.5", "1.5"),
            polyline("21 15 16 10 5 21"),
        ],
        GlyphPreset::inference => vec![
            line_soft("6", "6", "18", "12"),
            line_soft("6", "18", "18", "12"),
            line_soft("6", "6", "6", "18"),
            circle_cls("node n1", "6", "6", "2.5"),
            circle_cls("node n2", "6", "18", "2.5"),
            circle_cls("node n3", "18", "12", "3"),
        ],
        GlyphPreset::memory => vec![g(
            "spin-ccw",
            vec![
                path("M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"),
                path("M3 3v5h5"),
                path("M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16"),
                path("M16 16h5v5"),
            ],
        )],
        GlyphPreset::done => vec![g(
            "pop",
            vec![
                path("M22 11.08V12a10 10 0 1 1-5.93-9.14"),
                polyline("22 4 12 14.01 9 11.01"),
            ],
        )],
    }
}

pub fn glyph_(accrete: Glyph, _ctx: &Ctx) -> AnyView {
    let attrs = accrete.attrs.clone().unwrap_or_default();
    let preset = attrs.preset.unwrap_or_default();
    let size = attrs.size.clone().unwrap_or_else(|| "1em".into());

    let mut own = vec!["glyph".to_string(), format!("preset-{}", preset_name(preset))];
    if let Some(id) = &accrete.id {
        own.push(id.clone());
    }
    let css = component_class("glyph", &own.join(" "), "", &external_classes(&accrete));
    let style = format!("width:{};height:{};", size, size);
    svg::svg()
        .class(css)
        .attr("viewBox", "0 0 24 24")
        .attr("aria-hidden", "true")
        .attr("fill", "none")
        .attr("stroke", "currentColor")
        .attr("stroke-width", stroke_width(preset))
        .attr("stroke-linecap", "round")
        .attr("stroke-linejoin", "round")
        .style(style)
        .child(preset_children(preset).into_iter().collect_view())
        .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_has_static_children_and_a_name() {
        for preset in [
            GlyphPreset::tool,
            GlyphPreset::workflow,
            GlyphPreset::search,
            GlyphPreset::thinking,
            GlyphPreset::streaming,
            GlyphPreset::document,
            GlyphPreset::code,
            GlyphPreset::database,
            GlyphPreset::voice,
            GlyphPreset::browser,
            GlyphPreset::image,
            GlyphPreset::inference,
            GlyphPreset::memory,
            GlyphPreset::done,
        ] {
            assert!(!preset_children(preset).is_empty());
            assert!(!preset_name(preset).is_empty());
        }
    }
}
