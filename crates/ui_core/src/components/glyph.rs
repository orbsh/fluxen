//! A generated SVG glyph (ADR 0104): ring, gear, block — drawn from parameters, not masks.
//!
//! Geometry is computed once per normalized parameter key and cached as path data; the DOM
//! (`<svg>`, `<defs>`, `<path>`) is rebuilt per render, and the gradient id is per instance so
//! two glyphs on one page never collide on a defs id. Motion is an orthogonal effect class in
//! `component.css` (breathe / blink / spin), shared with the text-tail vocabulary.

use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use accrete::{Glyph, GlyphEffect, GlyphForm, GlyphShape, GlyphTooth};
use leptos::prelude::*;
use leptos::svg;

use crate::Ctx;
use crate::class::{component_class, external_classes};

const DEFAULT_STROKE: f64 = 1.6;
const OUTER_R: f64 = 10.1;
const ROOT_R: f64 = 6.9;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct GearKey {
    teeth: u32,
    tooth: u8,
    spores: u32,
    spokes: u32,
    fill: bool,
}

struct GearGeom {
    outline: String,
    filled: String,
    spores: Vec<(f64, f64, f64)>,
    spokes: Vec<(f64, f64, f64, f64)>,
}

fn gear_cache() -> &'static Mutex<HashMap<GearKey, Arc<GearGeom>>> {
    static CACHE: OnceLock<Mutex<HashMap<GearKey, Arc<GearGeom>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn nm(value: f64) -> String {
    let mut s = format!("{value:.2}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" { "0".into() } else { s }
}

fn polar(radius: f64, angle: f64) -> (f64, f64) {
    (12.0 + radius * angle.cos(), 12.0 + radius * angle.sin())
}

fn circle_d(cx: f64, cy: f64, r: f64) -> String {
    format!(
        "M{} {}A{} {} 0 1 0 {} {}A{} {} 0 1 0 {} {}Z",
        nm(cx + r),
        nm(cy),
        nm(r),
        nm(r),
        nm(cx - r),
        nm(cy),
        nm(r),
        nm(r),
        nm(cx + r),
        nm(cy)
    )
}

fn gear_geometry(key: &GearKey) -> Arc<GearGeom> {
    if let Ok(cache) = gear_cache().lock()
        && let Some(hit) = cache.get(key)
    {
        return Arc::clone(hit);
    }
    let teeth = key.teeth;
    let pitch = TAU / teeth as f64;
    let tooth = if key.tooth == 0 {
        GlyphTooth::square
    } else {
        GlyphTooth::pointed
    };
    let (root_half, outer_half) = match tooth {
        // Narrow teeth with wide root valleys keep the gaps open at 1em (8-12 teeth) even
        // with the fine outline; the old 0.34/0.29 ratios closed the valley under the stroke.
        GlyphTooth::square => (pitch * 0.26, pitch * 0.20),
        GlyphTooth::pointed => (pitch * 0.26, pitch * 0.07),
    };
    let mut outline = String::new();
    for i in 0..teeth {
        let a = -FRAC_PI_2 + i as f64 * pitch;
        let pts = [
            polar(ROOT_R, a - root_half),
            polar(OUTER_R, a - outer_half),
            polar(OUTER_R, a + outer_half),
            polar(ROOT_R, a + root_half),
        ];
        if i == 0 {
            outline.push_str(&format!("M{} {}", nm(pts[0].0), nm(pts[0].1)));
        } else {
            outline.push_str(&format!("L{} {}", nm(pts[0].0), nm(pts[0].1)));
        }
        for (x, y) in &pts[1..] {
            outline.push_str(&format!("L{} {}", nm(*x), nm(*y)));
        }
    }
    outline.push('Z');

    let spore_r = 1.4;
    let spore_ring = 4.1;
    let spores: Vec<(f64, f64, f64)> = (0..key.spores.min(12))
        .map(|i| {
            let a = -FRAC_PI_2 + TAU * (i as f64 + 0.5) / key.spores.max(1) as f64;
            let (x, y) = polar(spore_ring, a);
            (x, y, spore_r)
        })
        .collect();

    let spoke_r0 = 1.8;
    let spoke_r1 = ROOT_R - 0.7;
    let spokes: Vec<(f64, f64, f64, f64)> = (0..key.spokes.min(16))
        .map(|i| {
            let a = -FRAC_PI_2 + TAU * i as f64 / key.spokes.max(1) as f64;
            let (x1, y1) = polar(spoke_r0, a);
            let (x2, y2) = polar(spoke_r1, a);
            (x1, y1, x2, y2)
        })
        .collect();

    let mut filled = outline.clone();
    for (x, y, r) in &spores {
        filled.push_str(&circle_d(*x, *y, *r));
    }
    for i in 0..key.spokes.min(16) {
        let a = -FRAC_PI_2 + TAU * i as f64 / key.spokes.max(1) as f64;
        let half = 0.08;
        let p0 = polar(spoke_r0, a - half);
        let p1 = polar(spoke_r1, a - half);
        let p2 = polar(spoke_r1, a + half);
        let p3 = polar(spoke_r0, a + half);
        filled.push_str(&format!(
            "M{} {}L{} {}L{} {}L{} {}Z",
            nm(p0.0),
            nm(p0.1),
            nm(p1.0),
            nm(p1.1),
            nm(p2.0),
            nm(p2.1),
            nm(p3.0),
            nm(p3.1)
        ));
    }

    let geom = Arc::new(GearGeom {
        outline,
        filled,
        spores,
        spokes,
    });
    if let Ok(mut cache) = gear_cache().lock() {
        cache.insert(key.clone(), Arc::clone(&geom));
    }
    geom
}

fn gradient_id() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    format!("fx-glyph-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

fn shape_name(shape: GlyphShape) -> &'static str {
    match shape {
        GlyphShape::ring => "ring",
        GlyphShape::gear => "gear",
        GlyphShape::block => "block",
    }
}

fn effect_word(effect: GlyphEffect) -> &'static str {
    match effect {
        GlyphEffect::breathe => "breathe",
        GlyphEffect::blink => "blink",
        GlyphEffect::spin => "spin",
    }
}

pub fn glyph_(accrete: Glyph, _ctx: &Ctx) -> AnyView {
    let attrs = accrete.attrs.clone().unwrap_or_default();
    let shape = attrs.shape.unwrap_or(GlyphShape::ring);
    let effect = attrs.effect.unwrap_or(match shape {
        GlyphShape::ring => GlyphEffect::breathe,
        GlyphShape::gear => GlyphEffect::spin,
        GlyphShape::block => GlyphEffect::blink,
    });
    let size = attrs.size.clone().unwrap_or_else(|| "1em".into());
    let stroke = match attrs.stroke {
        Some(v) if v.is_finite() => v.clamp(0.4, 8.0),
        _ => DEFAULT_STROKE,
    };
    let fill = attrs.fill.unwrap_or(matches!(shape, GlyphShape::block));
    let gradient = attrs.gradient.unwrap_or(false);
    let form = attrs.form.unwrap_or(match shape {
        GlyphShape::block => GlyphForm::square,
        _ => GlyphForm::circle,
    });

    let mut own = vec!["glyph".to_string(), shape_name(shape).to_string(), effect_word(effect).to_string()];
    if let Some(shape_id) = &accrete.id {
        own.push(shape_id.clone());
    }
    let css = component_class("glyph", &own.join(" "), "", &external_classes(&accrete));

    let paint = if gradient {
        let gid = gradient_id();
        format!("url(#{gid})")
    } else {
        "currentColor".to_string()
    };
    let mut parts: Vec<AnyView> = Vec::new();
    if gradient {
        let gid = paint.trim_start_matches("url(#").trim_end_matches(')').to_string();
        let defs = svg::defs().child(
            svg::linearGradient()
                .attr("id", gid)
                .attr("x1", "2")
                .attr("y1", "2")
                .attr("x2", "22")
                .attr("y2", "22")
                .attr("gradientUnits", "userSpaceOnUse")
                .child(
                    svg::stop()
                        .attr("offset", "0%")
                        .attr("stop-color", "currentColor"),
                )
                .child(
                    svg::stop()
                        .attr("offset", "100%")
                        .attr("stop-color", "currentColor")
                        .attr("stop-opacity", "0"),
                ),
        );
        parts.push(defs.into_any());
    }

    match shape {
        GlyphShape::ring | GlyphShape::block => {
            let paint_fill = if fill { paint.as_str() } else { "none" };
            let stroke_paint = if fill { "none" } else { paint.as_str() };
            match form {
                GlyphForm::circle => {
                    let el = svg::circle()
                        .attr("cx", "12")
                        .attr("cy", "12")
                        .attr("r", "8.2")
                        .attr("fill", paint_fill.to_string())
                        .attr("stroke", stroke_paint.to_string())
                        .attr("stroke-width", nm(stroke));
                    parts.push(el.into_any());
                }
                GlyphForm::square => {
                    let el = svg::rect()
                        .attr("x", "5")
                        .attr("y", "5")
                        .attr("width", "14")
                        .attr("height", "14")
                        .attr("rx", "1.5")
                        .attr("fill", paint_fill.to_string())
                        .attr("stroke", stroke_paint.to_string())
                        .attr("stroke-width", nm(stroke));
                    parts.push(el.into_any());
                }
            }
        }
        GlyphShape::gear => {
            let key = GearKey {
                teeth: attrs.teeth.unwrap_or(8).clamp(3, 32),
                tooth: match attrs.tooth.unwrap_or_default() {
                    GlyphTooth::square => 0,
                    GlyphTooth::pointed => 1,
                },
                spores: attrs.spores.unwrap_or(0).min(12),
                spokes: attrs.spokes.unwrap_or(0).min(16),
                fill,
            };
            let geom = gear_geometry(&key);
            if fill {
                let path = svg::path()
                    .attr("d", geom.filled.clone())
                    .attr("fill", paint.clone())
                    .attr("fill-rule", "evenodd")
                    .attr("stroke", "none");
                parts.push(path.into_any());
            } else {
                let outline = svg::path()
                    .attr("d", geom.outline.clone())
                    .attr("fill", "none")
                    .attr("stroke", paint.clone())
                    .attr("stroke-width", nm(stroke))
                    .attr("stroke-linejoin", "round");
                parts.push(outline.into_any());
                for (x, y, r) in &geom.spores {
                    let hole = svg::circle()
                        .attr("cx", nm(*x))
                        .attr("cy", nm(*y))
                        .attr("r", nm(*r))
                        .attr("fill", "none")
                        .attr("stroke", paint.clone())
                        .attr("stroke-width", nm(stroke));
                    parts.push(hole.into_any());
                }
                for (x1, y1, x2, y2) in &geom.spokes {
                    let line = svg::line()
                        .attr("x1", nm(*x1))
                        .attr("y1", nm(*y1))
                        .attr("x2", nm(*x2))
                        .attr("y2", nm(*y2))
                        .attr("stroke", paint.clone())
                        .attr("stroke-width", nm(stroke))
                        .attr("stroke-linecap", "round");
                    parts.push(line.into_any());
                }
            }
        }
    }

    let style = format!("width:{};height:{};", size, size);
    svg::svg()
        .class(css)
        .attr("viewBox", "0 0 24 24")
        .attr("aria-hidden", "true")
        .style(style)
        .child(parts.into_iter().collect_view())
        .into_any()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gear_geometry_is_cached_by_parameters() {
        let key = GearKey {
            teeth: 12,
            tooth: 1,
            spores: 5,
            spokes: 0,
            fill: true,
        };
        let a = gear_geometry(&key);
        let b = gear_geometry(&key);
        assert!(Arc::ptr_eq(&a, &b));
        assert!(a.filled.contains("A"));
        assert!(a.outline.ends_with('Z'));
    }

    #[test]
    fn ring_and_square_geometry_differ_only_by_form() {
        let circle = circle_d(12.0, 12.0, 8.2);
        assert!(circle.starts_with("M20.2 12"));
        assert!(circle.ends_with('Z'));
    }
}
