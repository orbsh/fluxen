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

fn polyline_cls(class: &str, points: &str) -> AnyView {
    svg::polyline()
        .class(class)
        .attr("points", points)
        .into_any()
}

fn polygon(points: &str) -> AnyView {
    svg::polygon().attr("points", points).into_any()
}

fn polygon_cls(class: &str, points: &str) -> AnyView {
    svg::polygon()
        .class(class)
        .attr("points", points)
        .into_any()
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

fn rect_cls(class: &str, x: &str, y: &str, width: &str, height: &str, rx: &str) -> AnyView {
    svg::rect()
        .class(class)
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
        GlyphPreset::retry => "retry",
        GlyphPreset::retry_warn => "retry_warn",
        GlyphPreset::rate_limit => "rate_limit",
        GlyphPreset::upload => "upload",
        GlyphPreset::download => "download",
        GlyphPreset::cloud_sync => "cloud_sync",
        GlyphPreset::save => "save",
        GlyphPreset::verify => "verify",
        GlyphPreset::send => "send",
        GlyphPreset::export => "export",
        GlyphPreset::reconnect => "reconnect",
        GlyphPreset::live => "live",
        GlyphPreset::record_mic => "record_mic",
        GlyphPreset::record_video => "record_video",
        GlyphPreset::notify => "notify",
        GlyphPreset::locate => "locate",
        GlyphPreset::delete => "delete",
        GlyphPreset::connect => "connect",
        GlyphPreset::boost => "boost",
        GlyphPreset::pairing => "pairing",
        GlyphPreset::pay => "pay",
        GlyphPreset::bill => "bill",
        GlyphPreset::analytics => "analytics",
        GlyphPreset::metrics => "metrics",
        GlyphPreset::write => "write",
        GlyphPreset::sort => "sort",
        GlyphPreset::translate => "translate",
        GlyphPreset::archive => "archive",
        GlyphPreset::approve => "approve",
        GlyphPreset::delivery => "delivery",
        GlyphPreset::deploy => "deploy",
        GlyphPreset::security => "security",
        GlyphPreset::biometric => "biometric",
        GlyphPreset::alert => "alert",
        GlyphPreset::merge => "merge",
        GlyphPreset::container => "container",
        GlyphPreset::key => "key",
        GlyphPreset::polish => "polish",
        GlyphPreset::swipe => "swipe",
        GlyphPreset::maintenance => "maintenance",
    }
}

fn stroke_width(preset: GlyphPreset) -> &'static str {
    match preset {
        GlyphPreset::workflow => "1.8",
        GlyphPreset::done => "2.2",
        GlyphPreset::analytics => "2.2",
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
        GlyphPreset::retry => vec![g(
            "retry-spin",
            vec![
                path("M21 12a9 9 0 1 1-3-6.7L21 8"),
                polyline("21 3 21 8 16 8"),
            ],
        )],
        GlyphPreset::retry_warn => vec![
            path_cls("retry-spin", "M21 12a9 9 0 1 1-3-6.7L21 8"),
            polyline_cls("retry-spin", "21 3 21 8 16 8"),
            g(
                "warn-shake",
                vec![line("12", "8", "12", "12"), line("12", "16", "12.01", "16")],
            ),
        ],
        GlyphPreset::rate_limit => vec![g(
            "hourglass",
            vec![
                path("M5 22h14"),
                path("M5 2h14"),
                path("M17 22v-4.172a2 2 0 0 0-.586-1.414L12 12l-4.414 4.414A2 2 0 0 0 7 17.828V22"),
                path("M7 2v4.172a2 2 0 0 0 .586 1.414L12 12l4.414-4.414A2 2 0 0 0 17 6.172V2"),
            ],
        )],
        GlyphPreset::upload => vec![
            path("M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"),
            g(
                "up-arrow",
                vec![
                    polyline("17 8 12 3 7 8"),
                    line("12", "3", "12", "15"),
                ],
            ),
        ],
        GlyphPreset::download => vec![
            path("M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"),
            g(
                "down-arrow",
                vec![
                    polyline("7 10 12 15 17 10"),
                    line("12", "15", "12", "3"),
                ],
            ),
        ],
        GlyphPreset::cloud_sync => vec![
            path("M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z"),
            path_cls("cloud-sync", "M12 13v4m-2-2h4"),
        ],
        GlyphPreset::save => vec![
            path("M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"),
            circle_fill("save-dot", "12", "14", "2.5"),
        ],
        GlyphPreset::verify => vec![
            rect("3", "11", "18", "11", "2"),
            path_cls("lock-shackle", "M7 11V7a5 5 0 0 1 10 0v4"),
        ],
        GlyphPreset::send => vec![g(
            "send-plane",
            vec![
                line("22", "2", "11", "13"),
                polygon("22 2 15 22 11 13 2 9 22 2"),
            ],
        )],
        GlyphPreset::export => vec![g(
            "box-pack",
            vec![
                path("M21 8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16Z"),
                polyline("3.27 6.96 12 12.01 20.73 6.96"),
                line("12", "22.08", "12", "12"),
            ],
        )],
        GlyphPreset::reconnect => vec![
            path_cls("wf3", "M5 12.55a11 11 0 0 1 14.08 0"),
            path_cls("wf2", "M1.42 9a16 16 0 0 1 21.16 0"),
            path_cls("wf1", "M8.53 16.11a6 6 0 0 1 6.95 0"),
            line("12", "20", "12.01", "20"),
        ],
        GlyphPreset::live => vec![
            circle_cls("live-ring", "12", "12", "7"),
            circle_fill("live-dot", "12", "12", "4.5"),
        ],
        GlyphPreset::record_mic => vec![
            rect_cls("mic-pulse", "9", "2", "6", "11", "3"),
            path("M19 10v2a7 7 0 0 1-14 0v-2"),
            line("12", "19", "12", "22"),
        ],
        GlyphPreset::record_video => vec![
            path("M23 7l-7 5 7 5V7z"),
            rect("1", "5", "15", "14", "2"),
            circle_fill("rec-dot", "6", "9.5", "1.5"),
        ],
        GlyphPreset::notify => vec![g(
            "bell-ring",
            vec![
                path("M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9"),
                path("M13.73 21a2 2 0 0 1-3.46 0"),
            ],
        )],
        GlyphPreset::locate => vec![g(
            "pin-bounce",
            vec![
                path("M21 10c0 7-9 13-9 13s-9-6-9-13a9 9 0 0 1 18 0z"),
                circle("12", "10", "3"),
            ],
        )],
        GlyphPreset::delete => vec![
            g(
                "lid-open",
                vec![
                    polyline("3 6 5 6 21 6"),
                    path("M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"),
                ],
            ),
            path("M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"),
        ],
        GlyphPreset::connect => vec![g(
            "plug-l",
            vec![
                path("M12 22v-5"),
                path("M9 8V2"),
                path("M15 8V2"),
                path("M18 8v5a4 4 0 0 1-4 4h-4a4 4 0 0 1-4-4V8Z"),
            ],
        )],
        GlyphPreset::boost => vec![polygon_cls("bolt-flash", "13 2 3 14 12 14 11 22 21 10 12 10 13 2")],
        GlyphPreset::pairing => vec![g(
            "bt-pulse",
            vec![polyline("6.5 6.5 17.5 17.5 12 23 12 1 17.5 6.5 6.5 17.5")],
        )],
        GlyphPreset::pay => vec![
            rect_cls("card-swipe", "2", "5", "20", "14", "2"),
            line("2", "10", "22", "10"),
        ],
        GlyphPreset::bill => vec![g(
            "bill-pulse",
            vec![
                path("M4 2v20l2-1 2 1 2-1 2 1 2-1 2 1 2-1 2 1V2l-2 1-2-1-2 1-2-1-2 1-2-1-2 1Z"),
                line("8", "8", "16", "8"),
                line("8", "12", "16", "12"),
                line("8", "16", "12", "16"),
            ],
        )],
        GlyphPreset::analytics => vec![
            line("3", "20", "21", "20"),
            line_cls("bar1", "7", "16", "7", "10"),
            line_cls("bar2", "12", "16", "12", "6"),
            line_cls("bar3", "17", "16", "17", "12"),
        ],
        GlyphPreset::metrics => vec![
            polyline("22 7 13.5 15.5 8.5 10.5 2 17"),
            circle_fill("trend-dot", "22", "7", "2"),
        ],
        GlyphPreset::write => vec![
            path("M12 20h9"),
            path_cls("pen-write", "M16.5 3.5a2.12 2.12 0 0 1 3 3L7 19l-4 1 1-4Z"),
        ],
        GlyphPreset::sort => vec![
            g(
                "sort-up",
                vec![
                    polyline("7 8 10 5 13 8"),
                    line("10", "5", "10", "15"),
                ],
            ),
            g(
                "sort-dn",
                vec![
                    polyline("17 16 14 19 11 16"),
                    line("14", "19", "14", "9"),
                ],
            ),
        ],
        GlyphPreset::translate => vec![g(
            "lang-swap",
            vec![
                path("m5 8 6 6"),
                path("m4 14 6-6 2-3"),
                path("M2 5h12"),
                path("M7 2h1"),
                path("m22 22-5-10-5 10"),
                path("M14 18h6"),
            ],
        )],
        GlyphPreset::archive => vec![
            path("M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"),
            line_cls("zip1", "10", "10", "12", "10"),
            line_cls("zip2", "12", "13", "14", "13"),
            line_cls("zip1", "10", "16", "12", "16"),
        ],
        GlyphPreset::approve => vec![g(
            "stamp-press",
            vec![
                path("M5 17h14v4H5z"),
                path("M10 17v-4a2 2 0 0 1-1.5-1.9V7a3.5 3.5 0 0 1 7 0v4.1A2 2 0 0 1 14 13v4"),
            ],
        )],
        GlyphPreset::delivery => vec![g(
            "truck-move",
            vec![
                path("M14 18V6a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v11a1 1 0 0 0 1 1h2"),
                path("M15 18H9"),
                path("M19 18h2a1 1 0 0 0 1-1v-3.65a1 1 0 0 0-.22-.624l-3.48-4.35A1 1 0 0 0 17.52 8H14"),
                circle("17", "18", "2"),
                circle("7", "18", "2"),
            ],
        )],
        GlyphPreset::deploy => vec![g(
            "rocket-fly",
            vec![
                path("M4.5 16.5c-1.5 1.26-2 5-2 5s3.74-.5 5-2c.71-.84.7-2.13-.09-2.91a2.18 2.18 0 0 0-2.91-.09z"),
                path("m12 15-3-3a22 22 0 0 1 2-3.95A12.88 12.88 0 0 1 22 2c0 2.72-.78 7.5-6 11a22.35 22.35 0 0 1-4 2z"),
                path("M9 12H4s.55-3.03 2-4c1.62-1.08 5 0 5 0"),
                path("M12 15v5s3.03-.55 4-2c1.08-1.62 0-5 0-5"),
            ],
        )],
        GlyphPreset::security => vec![
            path("M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"),
            polyline_cls("shield-pulse", "9 12 11 14 15 10"),
        ],
        GlyphPreset::biometric => vec![
            path("M2 12C2 6.5 6.5 2 12 2a10 10 0 0 1 8 4"),
            path("M5 19.5C5.5 18 6 15 6 12c0-.7.12-1.37.34-2"),
            path("M17.29 21.02c.12-.6.43-2.3.5-3.02"),
            path("M12 10a2 2 0 0 0-2 2c0 1.02-.1 2.51-.26 4"),
            line_cls("bio-scan", "4", "12", "20", "12"),
        ],
        GlyphPreset::alert => vec![
            path("m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3Z"),
            g(
                "alert-blink",
                vec![line("12", "9", "12", "13"), line("12", "17", "12.01", "17")],
            ),
        ],
        GlyphPreset::merge => vec![
            circle("18", "18", "3"),
            circle("6", "6", "3"),
            path("M6 21V9a9 9 0 0 0 9 9"),
            circle_fill("git-node", "18", "18", "3"),
        ],
        GlyphPreset::container => vec![g(
            "cube-spin",
            vec![
                path("M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"),
                circle("12", "12", "2"),
            ],
        )],
        GlyphPreset::key => vec![g(
            "key-turn",
            vec![
                circle("7.5", "15.5", "5.5"),
                path("m21 2-9.6 9.6"),
                path("m15.5 7.5 3 3L22 7l-3-3"),
            ],
        )],
        GlyphPreset::polish => vec![
            path("m15 4-1 1"),
            path_cls("wand-spark", "m20 9-1 1"),
            path("m17.5 6.5 1-1"),
            path("M3 21 14 10"),
            path("m11.5 7.5 5 5"),
        ],
        GlyphPreset::swipe => vec![g(
            "swipe-hand",
            vec![
                path("M18 8L22 12L18 16"),
                path("M2 12H22"),
                path("M6 8L2 12L6 16"),
            ],
        )],
        GlyphPreset::maintenance => vec![g(
            "wrench-fix",
            vec![path("M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z")],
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
            GlyphPreset::retry,
            GlyphPreset::retry_warn,
            GlyphPreset::rate_limit,
            GlyphPreset::upload,
            GlyphPreset::download,
            GlyphPreset::cloud_sync,
            GlyphPreset::save,
            GlyphPreset::verify,
            GlyphPreset::send,
            GlyphPreset::export,
            GlyphPreset::reconnect,
            GlyphPreset::live,
            GlyphPreset::record_mic,
            GlyphPreset::record_video,
            GlyphPreset::notify,
            GlyphPreset::locate,
            GlyphPreset::delete,
            GlyphPreset::connect,
            GlyphPreset::boost,
            GlyphPreset::pairing,
            GlyphPreset::pay,
            GlyphPreset::bill,
            GlyphPreset::analytics,
            GlyphPreset::metrics,
            GlyphPreset::write,
            GlyphPreset::sort,
            GlyphPreset::translate,
            GlyphPreset::archive,
            GlyphPreset::approve,
            GlyphPreset::delivery,
            GlyphPreset::deploy,
            GlyphPreset::security,
            GlyphPreset::biometric,
            GlyphPreset::alert,
            GlyphPreset::merge,
            GlyphPreset::container,
            GlyphPreset::key,
            GlyphPreset::polish,
            GlyphPreset::swipe,
            GlyphPreset::maintenance,
        ] {
            assert!(!preset_children(preset).is_empty());
            assert!(!preset_name(preset).is_empty());
        }
    }
}
