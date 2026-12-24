//! Hand-drawn borders (ADR 0038 §4): `roughr` gives the geometry, `currentColor`
//! paints it, and the host box's `ResizeObserver` gives the size.
//!
//! One thing this module refuses to do is exist in `normal` mode. The layer is
//! mounted by a reactive branch on `config.skin`, so a page without the skin pays
//! neither an element nor an observer — "no extra node, no branch taken" is a
//! promise the skin's default makes, and this is where it is kept.

use crate::Ctx;
use leptos::html::span;
use leptos::prelude::*;
use leptos::svg;
use roughr::core::{OpSet, OpSetType, OpType, OptionsBuilder};
use roughr::generator::Generator;
use serde_json::Value;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// The pen: one rectangle, drawn the way a hand would. Each returned string is one
/// tracing, and there are two of them — the same rectangle by a slightly different
/// hand — which is what makes a hairline read as pencil gone over twice rather than
/// as a shape traced once. Two tracings is the whole budget: an edge drawn more than
/// twice stops looking sketched and starts looking bold.
#[must_use]
pub fn border_paths(w: f32, h: f32, seed: u64) -> Vec<String> {
    both_hands(seed)
        .into_iter()
        .flat_map(|s| rect_passes(w, h, s))
        .collect()
}

fn rect_passes(w: f32, h: f32, seed: u64) -> Vec<String> {
    // Keep the pen inside the padding box: roughr bows outward by about two
    // pixels, and the SVG is already anchored to the padding box (see
    // `border_svg`). A rectangle on the exact edge would put that bow into the
    // border ring, and on a borderless box into the margin, where an ancestor
    // can clip it. Two and a half pixels covers the bow plus the 0.75px stroke.
    const INSET: f32 = 2.5;
    let inset = INSET.min(w / 4.0).min(h / 4.0);
    let inner_w = (w - inset * 2.0).max(1.0);
    let inner_h = (h - inset * 2.0).max(1.0);
    let Ok(opts) = OptionsBuilder::default()
        .seed(seed)
        .roughness(1.2)
        .bowing(1.0)
        // roughr traces every line twice of its own accord; two hands on top of that would be four passes
        // over one edge, which reads heavy instead of sketchy. One edge, two passes, and no more.
        .disable_multi_stroke(true)
        .build()
    else {
        return Vec::new();
    };
    let drawable = Generator::default().rectangle(inset, inset, inner_w, inner_h, &Some(opts));
    drawable
        .sets
        .iter()
        .filter(|s| s.op_set_type == OpSetType::Path)
        .map(ops_to_d)
        .filter(|d| !d.is_empty())
        .collect()
}

/// Two hands for one line: the given seed, and the same seed stirred. The second is
/// never zero (that is roughr's "pick one for me") and never the first.
fn both_hands(seed: u64) -> [u64; 2] {
    [seed, seed.rotate_left(17) | 1]
}

/// The selected mark: an L in the corner — down the right edge and along the bottom,
/// a few pixels outside the box — drawn by the same two hands and traced the same way.
/// A heavy stroke would say "selected" in a voice the rest of the page does not use;
/// a right angle gone over twice says it in the one it does. The stylesheet decides
/// when it shows (the box carrying `selected`), so nothing here watches for a class.
#[must_use]
pub fn mark_paths(w: f32, h: f32, seed: u64) -> Vec<String> {
    let (out_x, out_y) = (w + 3.0, h + 3.0);
    let (in_x, in_y) = (6.0, 6.0);
    let mut paths = Vec::new();
    for s in both_hands(seed.rotate_right(9) | 1) {
        let Ok(opts) = OptionsBuilder::default()
            .seed(s)
            .roughness(0.9)
            .bowing(0.5)
            .disable_multi_stroke(true)
            .build()
        else {
            continue;
        };
        let pen = Generator::default();
        for (x1, y1, x2, y2) in [(out_x, in_y, out_x, out_y), (out_x, out_y, in_x, out_y)] {
            paths.extend(
                pen.line(x1, y1, x2, y2, &Some(opts.clone()))
                    .sets
                    .iter()
                    .filter(|set| set.op_set_type == OpSetType::Path)
                    .map(ops_to_d)
                    .filter(|d| !d.is_empty()),
            );
        }
    }
    paths
}

/// The tick inside a switch: two segments, down-right then up-right, drawn by the same two hands as
/// everything else. A switch is the one box whose *content* is a stroke — the CSS version paints a
/// `clip-path` shape, which is a filled glyph, and a filled glyph next to hand-drawn borders reads as
/// two different hands on one page. The path is always here and the stylesheet decides when it shows
/// (`input:checked` is a fact the stylesheet can see for itself), so nothing has to watch the state.
#[must_use]
pub fn check_paths(w: f32, h: f32, seed: u64) -> Vec<String> {
    let km = 1.6; // the tick sits a little inside the edge the pen drew
    let points = [
        (0.22 * w + km, 0.52 * h),
        (0.42 * w + km, 0.74 * h),
        (0.80 * w, 0.26 * h),
    ];
    let mut paths = Vec::new();
    for s in both_hands(seed.rotate_left(23) | 1) {
        let Ok(opts) = OptionsBuilder::default()
            .seed(s)
            .roughness(0.8)
            .bowing(0.4)
            .disable_multi_stroke(true)
            .build()
        else {
            continue;
        };
        let pen = Generator::default();
        for (a, b) in [(points[0], points[1]), (points[1], points[2])] {
            paths.extend(
                pen.line(a.0, a.1, b.0, b.1, &Some(opts.clone()))
                    .sets
                    .iter()
                    .filter(|set| set.op_set_type == OpSetType::Path)
                    .map(ops_to_d)
                    .filter(|d| !d.is_empty()),
            );
        }
    }
    paths
}

/// The hole a shadow is hidden by: everything outside the box, nothing inside it. A shadow is cast by the box
/// and covered by it, so the inside of the casting box has to stay blank — a stroke laid over the box is not
/// covered by anything, which is why the same outline shifted two pixels read as a doubled edge instead of a
/// shadow. An even-odd clip does the covering: outer rectangle minus the box.
#[must_use]
pub fn shadow_cut(w: f32, h: f32) -> String {
    const OUT: f32 = 8.0;
    format!(
        "M {} {} H {} V {} H {} Z M 0 0 H {w} V {h} H 0 Z",
        -OUT,
        -OUT,
        w + OUT,
        h + OUT,
        -OUT
    )
}

/// One op set as SVG path data. Three ops are all a stroked outline uses; an op
/// whose arity is anything else is skipped rather than trusted — a border that
/// misses a segment still looks hand-drawn, a panic does not.
fn ops_to_d(set: &OpSet<f32>) -> String {
    use std::fmt::Write as _;
    let mut d = String::new();
    for op in &set.ops {
        let v = &op.data;
        match op.op {
            OpType::Move => {
                if let [x, y] = v[..] {
                    let _ = write!(d, "M {x} {y} ");
                }
            }
            OpType::LineTo => {
                if let [x, y] = v[..] {
                    let _ = write!(d, "L {x} {y} ");
                }
            }
            OpType::BCurveTo => {
                if let [x1, y1, x2, y2, x, y] = v[..] {
                    let _ = write!(d, "C {x1} {y1} {x2} {y2} {x} {y} ");
                }
            }
        }
    }
    d
}

/// The scrollbar's strip, as a walk: an irregular sawtooth along `y` from `0` to `H`, swinging across `x` around
/// the strip's centre. Both orientations are drawn from this one walk, so a horizontal scrollbar carries the same
/// shape as a vertical one — the hand is not asked to draw twice.
/// How long one tile of the strip is. Longer than the bar's shortest useful scroll (`--rough-strip-h` says the
/// same number to CSS): a tile that repeats every 160px puts the seam inside one glance, and the eye reads the
/// repeats as a pattern no matter how irregular the walk inside is.
const STRIP_ALONG: f32 = 240.0;

fn strip_walk(seed: u64) -> Vec<(f32, f32)> {
    const H: f32 = STRIP_ALONG;
    const CENTER: f32 = 6.0;
    let mut rng = seed | 1;
    let mut next = move |lo: f32, hi: f32| {
        // xorshift64: three shifts and three xors per number is the whole budget a strip of ink deserves.
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        lo + (rng % 1000) as f32 / 1000.0 * (hi - lo)
    };
    // The fold is named in degrees and everything else follows from it: the angle at the fold, the swing across
    // the bar, then the step (`d = 2a / tan((180° - fold) / 2)`). Naming the step instead is what made the tape
    // overlap — a 1px step under a 1.2px pen is a smudge, however right the angle is.
    // A hand does not hold one line and does not cut every fold at one angle. Fixed swing around a fixed centre
    // is what made this read as a printed pattern however the numbers were jittered: the amplitude varied by a
    // tenth of a pixel, so every tooth was the same height and every step the same length.
    // Three things now differ tooth by tooth — the depth, the angle (which is also the step), and where the line
    // sits: a leashed random walk keeps the strip from wandering off the bar while letting a run of folds lean.
    let mut drift = 0.0f32;
    let mut points: Vec<(f32, f32)> = vec![(CENTER + next(2.9, 4.8), 0.0)];
    let mut y = 0.0f32;
    let mut at_hi = false;
    while y < H {
        drift = (drift + next(-0.5, 0.5)).clamp(-0.7, 0.7);
        let fold = next(20.0, 38.0).to_radians();
        // Every so often the pen stops short instead of swinging the full width — a shallow notch, not a tooth.
        let amp = if next(0.0, 1.0) < 0.10 {
            next(1.7, 2.6)
        } else {
            next(2.9, 4.8)
        };
        let drop = 2.0 * amp / ((std::f32::consts::PI - fold) / 2.0).tan();
        y += drop;
        points.push((CENTER + drift + if at_hi { amp } else { -amp }, y));
        at_hi = !at_hi;
    }
    // Trim back to a whole number of folds, so the seam is one hand's rhythm and not a jump, then stretch the
    // walk by the last few percent to land exactly on the strip's edge. Stretching moves every fold by about a
    // degree; ending on a half-fold would put a wide kink at the seam.
    let start_side = points[0].0 > CENTER;
    while points.len() > 2 && (points[points.len() - 1].0 > CENTER) != start_side {
        points.pop();
    }
    let reached = points[points.len() - 1].1;
    if reached > 0.0 {
        for point in &mut points {
            point.1 *= H / reached;
        }
    }
    points
}

/// One strip along one axis. `along` is the length of the walk's axis, `across` the bar's; the walk is handed
/// over in `(across, along)` order, and `horizontal` swaps the two on the way into the picture.
fn strip_svg(points: &[(f32, f32)], ink: &str, seed: u64, horizontal: bool) -> String {
    const ACROSS: f32 = 12.0;
    const ALONG: f32 = STRIP_ALONG;
    let Ok(opts) = OptionsBuilder::default()
        .seed(seed)
        .roughness(0.6)
        .bowing(0.45)
        .disable_multi_stroke(true)
        .build()
    else {
        return String::new();
    };
    let pts: Vec<roughr::Point2D<f32>> = points
        .iter()
        .map(|(across, along)| {
            if horizontal {
                roughr::Point2D::new(*along, *across)
            } else {
                roughr::Point2D::new(*across, *along)
            }
        })
        .collect();
    let (w, h) = if horizontal {
        (ALONG, ACROSS)
    } else {
        (ACROSS, ALONG)
    };
    let passes: String = Generator::default()
        .linear_path(&pts, false, &Some(opts))
        .sets
        .iter()
        .filter(|s| s.op_set_type == OpSetType::Path)
        .map(ops_to_d)
        .filter(|d| !d.is_empty())
        .map(|d| format!("<path stroke-width='1.2' d='{d}'/>"))
        .collect();
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}' viewBox='0 0 {w} {h}' \
         preserveAspectRatio='none'><g fill='none' stroke='{ink}' stroke-linecap='round' \
         stroke-linejoin='round'>{passes}</g></svg>"
    );
    let encoded = svg
        .replace('%', "%25")
        .replace('<', "%3C")
        .replace('>', "%3E")
        .replace('#', "%23")
        .replace('"', "%22");
    format!("url(\"data:image/svg+xml,{encoded}\")")
}

/// The scrollbar's strip, down the bar. A scrollbar has no element to host a layer, so the pen leaves Rust as a
/// picture: an irregular sawtooth walked down a 240px strip that CSS repeats. Two things make it a drawing rather
/// than a pattern — the walk drifts (the fold, the swing and the step all vary), and the seed is the clock, not the
/// page, so the strip is drawn again on every load. A scrollbar that wobbles exactly the same way every time is a
/// stamp.
#[must_use]
pub fn scroll_strip(seed: u64, ink: &str) -> String {
    strip_svg(&strip_walk(seed), ink, seed, false)
}

/// The same walk, along the bar: a horizontal scrollbar carries the shape a vertical one does, turned.
#[must_use]
pub fn scroll_strip_horizontal(seed: u64, ink: &str) -> String {
    strip_svg(&strip_walk(seed), ink, seed, true)
}

/// Hand the strips to CSS as custom properties on the instance's root: four inks (a background image cannot read
/// `--fg`, so each orientation carries its own copy per scheme) and the tile length, because CSS cannot measure an
/// image it only repeats.
pub fn paint_scroll_strip(root: &web_sys::Element) {
    let Some(el) = root.dyn_ref::<web_sys::HtmlElement>() else {
        tracing::warn!("scroll strip: the mount element is not an HTML element");
        return;
    };
    let seed = (js_sys::Math::random() * u64::MAX as f64) as u64 | 1;
    let style = el.style();
    for (var, ink, horizontal) in [
        ("--rough-strip", "#2e2e2e", false),
        ("--rough-strip-dark", "#f2f2f2", false),
        ("--rough-strip-hz", "#2e2e2e", true),
        ("--rough-strip-hz-dark", "#f2f2f2", true),
    ] {
        let strip = if horizontal {
            scroll_strip_horizontal(seed, ink)
        } else {
            scroll_strip(seed, ink)
        };
        if style.set_property(var, &strip).is_err() {
            tracing::warn!("scroll strip: cannot set {var}");
        }
    }
    style.set_property("--rough-strip-h", "240px").ok();
}

/// Keep the strip in step with this instance's options. The pen watches `sketch` itself rather than being called
/// from the boot's config mirroring: mirroring attributes and painting a drawing are two different jobs, and the
/// drawing is this module's. A host that writes its own boot calls this once, beside `Ctx::mirror_config`; a
/// host that does not still has the flat fallback tile in the stylesheet.
///
/// The element is the instance's root, the same one `Ctx::mirror_config` writes attributes on: the custom
/// properties are inherited, so a region paints its own scrollers and leaves another region's alone.
pub fn watch_skin(ctx: &Ctx, root: web_sys::Element) {
    let ctx = ctx.clone();
    Effect::new(move |_| {
        if matches!(ctx.config_get("sketch"), Some(Value::Bool(true))) {
            paint_scroll_strip(&root);
        } else {
            clear_scroll_strip(&root);
        }
    });
}

/// Take the strip back out when the skin goes: normal mode has no business carrying a drawing in its style
/// attribute.
pub fn clear_scroll_strip(root: &web_sys::Element) {
    let Some(el) = root.dyn_ref::<web_sys::HtmlElement>() else {
        return;
    };
    let style = el.style();
    for var in [
        "--rough-strip",
        "--rough-strip-dark",
        "--rough-strip-hz",
        "--rough-strip-hz-dark",
        "--rough-strip-h",
    ] {
        style.remove_property(var).ok();
    }
}

/// A stable seed per node. What identifies a node is its id when the page gave it one; when it did not,
/// the id it did not have hashed the same string for every node — so every box on a page without ids was
/// the same drawing, retraced stroke for stroke. A counter, advanced once per layer and mixed with
/// whatever does identify the node, makes the wobble a property of the box instead of a property of the
/// page happening to hold exactly one box.
///
/// Never the size — a resize must redraw the same hand, not a new one.
#[must_use]
pub fn seed_for(id: Option<&str>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    id.unwrap_or("").hash(&mut hasher);
    let nth = NODES.with(|c| {
        let n = c.get();
        c.set(n.wrapping_add(0x9E37_79B9_7F4A_7C15));
        n
    });
    // 0 is roughr's "pick one for me"; keep it out of the seeded path.
    mix(hasher.finish() ^ nth) | 1
}

/// SplitMix64's finaliser: the counter above is a straight addition, and a hand that walks in step with
/// the last one is exactly the sameness this is here to break.
fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

thread_local! {
    /// One tick per layer built, so two boxes with nothing to tell them apart still get different hands.
    static NODES: std::cell::Cell<u64> = const { std::cell::Cell::new(0x2545_F491_4F6C_DD1D) };
}

/// One call per border-capable widget: the layer only exists for a node that asked
/// for a border (`is-border` in its own class list) and only while the skin is
/// `sketch`. Every other case is an empty view — no element, no observer.
///
/// `is-card` counts as asking, although it paints no rule of its own: the card's separation is a shade in
/// normal mode, and that shade is the page's under the skin, so the only thing left to separate it with is the
/// pen (ADR 0038 §3).
pub fn border_layer(ctx: &Ctx, class: Option<&Vec<String>>, id: Option<&str>) -> AnyView {
    let sketchy = class.is_some_and(|c| c.iter().any(|x| x == "is-border" || x == "is-card"));
    if !sketchy {
        return ().into_any();
    }
    sketch_layer(ctx, seed_for(id), false)
}

/// For a widget whose border is not something the page asked for but something its
/// element type always paints — a field, a select, a button. There is no `is-border`
/// to look for, so the only question left is the skin, which `sketch_layer` answers.
pub fn drawn_border(ctx: &Ctx, id: Option<&str>) -> AnyView {
    sketch_layer(ctx, seed_for(id), false)
}

/// A box for a widget that cannot hold its own drawing (a field is void, a textarea holds
/// text). The wrapper is `display: contents` until the skin is on, so normal mode has no
/// box of its own and the child lays out exactly as it did; sketching turns it into the
/// host the drawing needs and takes the child's painted edge away.
pub fn field_host(ctx: &Ctx, id: Option<&str>, host_class: String, child: AnyView) -> AnyView {
    // `is-checkbox` is the stylesheet's handle on "this host holds a switch": a switch keeps its own
    // size in both skins (`flex: 0 0 auto` here, `width: 1.15em` on the child), while every other field
    // takes the width it is given. Without the marker the two cases cannot be told apart from CSS, since
    // the host has no attributes of its own to read. The caller passes the full root class list
    // (component marker + rough-host classes + separator + consumer classes, see class.rs).
    let check = host_class.split_whitespace().any(|c| c == "is-checkbox");
    span()
        .class(host_class)
        .child(child)
        .child(sketch_layer(ctx, seed_for(id), check))
        .into_any()
}

/// Whether the page is in the drawing skin — the same question `sketch_layer` asks,
/// for a widget that has to decide its own shape (a field needs a host box for its
/// drawing; nothing else does).
#[must_use]
pub fn sketching(ctx: &Ctx) -> bool {
    matches!(ctx.config_get("sketch"), Some(Value::Bool(true)))
}

/// The layer, mounted only while the skin asks for it. `check` adds the tick a switch shows when it is
/// checked — a stroke of the same pen, not a filled glyph.
pub fn sketch_layer(ctx: &Ctx, seed: u64, check: bool) -> AnyView {
    let ctx = ctx.clone();
    (move || {
        // The page's options are ordinary values now (ADR 0038 §2 revised): `sketch` is a bool a control
        // can own, and the far side's `true` is what the producer sends when it builds the page.
        let sketch = matches!(ctx.config_get("sketch"), Some(Value::Bool(true)));
        sketch.then(|| border_svg(seed, check))
    })
    .into_any()
}

/// An absolutely positioned `<svg>` over its host box, redrawn when the box
/// resizes. `data-rough="ready"` on the host is what lets the stylesheet drop the
/// CSS border's paint; until it is there, the box keeps its plain border.
fn border_svg(seed: u64, check: bool) -> AnyView {
    let svg_ref = NodeRef::<svg::Svg>::new();
    let edges = RwSignal::new(Vec::<String>::new());
    let marks = RwSignal::new(Vec::<String>::new());
    let checks = RwSignal::new(Vec::<String>::new());
    // The shadow is geometry too. Normal mode casts a soft one (Tailwind's two-layer `shadow`), and a blur is
    // the one thing a pen cannot draw — so the skin answers with the only thing it can: the box drawn again,
    // offset, in a lighter ink, with its own hand. Nothing in a sketch is blurred.
    let shadows = RwSignal::new(Vec::<String>::new());
    let cut = RwSignal::new(String::new());
    let cut_id = format!("rough-cut-{seed:x}");
    let view_box = RwSignal::new(String::new());

    Effect::new(move |_| {
        // The host is the element this layer is a child of: what gets drawn is its
        // padding box, not the border box, so the stroke starts inside the border
        // and cannot spill into the margin. `clientWidth/Height` are that box.
        let Some(host) = svg_ref.get().and_then(|el| el.parent_element()) else {
            return;
        };
        let last = std::cell::Cell::new((0.0f32, 0.0f32));
        let host_measure = host.clone();
        let host_mark = host.clone();
        let cb = Closure::<dyn FnMut(js_sys::Array, web_sys::ResizeObserver)>::new(move |_, _| {
            // clientWidth/Height are the padding box: the border is outside it,
            // the margin outside that. The sketch draws here, not on the border
            // box, so a stroke cannot spill into (and be clipped by) the margin.
            let Some(box_el) = host_measure.dyn_ref::<web_sys::HtmlElement>() else {
                return;
            };
            let w = box_el.client_width() as f32;
            let h = box_el.client_height() as f32;
            let prev = last.get();
            if (prev.0 - w).abs() < 0.5 && (prev.1 - h).abs() < 0.5 {
                return;
            }
            last.set((w, h));
            if w < 1.0 || h < 1.0 {
                edges.set(Vec::new());
                marks.set(Vec::new());
                return;
            }
            let d = border_paths(w, h, seed);
            if d.is_empty() {
                return;
            }
            view_box.set(format!("0 0 {w} {h}"));
            host_mark.set_attribute("data-rough", "ready").ok();
            edges.set(d);
            shadows.set(border_paths(w, h, seed.rotate_left(41) | 1));
            cut.set(shadow_cut(w, h));
            marks.set(mark_paths(w, h, seed));
            if check {
                checks.set(check_paths(w, h, seed));
            }
        });
        match web_sys::ResizeObserver::new(cb.as_ref().unchecked_ref()) {
            Ok(ro) => {
                ro.observe(&host);
                // The observer owns the callback for as long as it observes; the
                // cleanup below is what ends that (same shape as the module hosts).
                cb.forget();
                let ro_off = ro.clone();
                let host_off = host.clone();
                on_cleanup(move || {
                    ro_off.disconnect();
                    host_off.remove_attribute("data-rough").ok();
                });
            }
            // No observer (old browser): draw nothing. The CSS border stays painted,
            // which is the same page the skin promised before this layer existed.
            Err(_) => tracing::warn!("rough border: no ResizeObserver, CSS border stays"),
        }
    });

    leptos::svg::svg()
        .node_ref(svg_ref)
        .class("rough")
        .attr("aria-hidden", "true")
        .attr("viewBox", move || view_box.get())
        .child(move || {
            // Paint lives in the stylesheet (`svg.rough path`): one place for the
            // pen, and `currentColor` is what makes the stroke follow
            // `light-dark()` without this file knowing dark mode exists. The class
            // says which of the two marks a path belongs to — the edge, or the L
            // that only a selected box shows.
            let edge = edges
                .get()
                .into_iter()
                .map(|d| leptos::svg::path().class("edge").attr("d", d).into_any());
            // Drawn first, so the edge's ink sits on top of it: a shadow is behind the thing that casts it.
            let shadow = shadows
                .get()
                .into_iter()
                .map(|d| leptos::svg::path().class("edge").attr("d", d).into_any())
                .collect_view();
            // Two groups, and the nesting is the point: the clip is what hides the shadow, so it has to sit in
            // the box's own untransformed space — a clip on the same element the CSS offsets would travel with
            // the offset, the hole would follow the shadow, and nothing would ever be covered.
            let shade = leptos::svg::g()
                .class("shade")
                .attr("clip-path", format!("url(#{cut_id})"))
                .child(leptos::svg::g().class("shadow").child(shadow));
            // The clip lives in `defs`: a shadow that is not cut draws its own box's top and left edges again,
            // two pixels in, and that is a double outline — the one thing the user sees first.
            let cut_path = leptos::svg::path()
                .attr("d", move || cut.get())
                .attr("clip-rule", "evenodd");
            let defs = leptos::svg::defs().child(
                leptos::svg::clipPath()
                    .attr("id", cut_id.clone())
                    .attr("clipPathUnits", "userSpaceOnUse")
                    .child(cut_path),
            );
            let mark = marks
                .get()
                .into_iter()
                .map(|d| leptos::svg::path().class("mark").attr("d", d).into_any());
            // The tick is a stroke like the rest: same pen, same `currentColor`, and the stylesheet
            // shows it when the switch says `:checked`.
            let tick = checks
                .get()
                .into_iter()
                .map(|d| leptos::svg::path().class("check").attr("d", d).into_any());
            std::iter::once(defs.into_any())
                .chain(std::iter::once(shade.into_any()))
                .chain(edge)
                .chain(mark)
                .chain(tick)
                .collect_view()
        })
        .into_any()
}

#[cfg(test)]
mod tests {
    use super::{
        border_paths, check_paths, mark_paths, ops_to_d, scroll_strip, scroll_strip_horizontal,
        seed_for, shadow_cut,
    };
    use roughr::core::{Op, OpSet, OpSetType, OpType};

    #[test]
    fn a_rectangle_comes_back_as_stroked_passes() {
        let d = border_paths(120.0, 60.0, 7);
        assert!(!d.is_empty(), "no passes for a real box");
        for one in &d {
            assert!(
                one.starts_with('M'),
                "a pass must start with a move: {one:?}"
            );
        }
    }

    #[test]
    fn the_same_seed_draws_the_same_line() {
        assert_eq!(border_paths(120.0, 60.0, 7), border_paths(120.0, 60.0, 7));
    }

    #[test]
    fn the_pen_stays_inside_the_padding_box() {
        // The sketch layer is measured on the padding box and must not paint
        // into the border ring / margin. `border_paths` insets the rectangle
        // before roughr adds its outward bow; this pins the result.
        for (w, h) in [(120.0, 60.0), (218.0, 98.0), (18.0, 18.0), (40.0, 20.0)] {
            for d in border_paths(w, h, 7) {
                let nums: Vec<f32> = d
                    .split(|c: char| c.is_ascii_alphabetic() || c.is_whitespace())
                    .filter(|part| !part.is_empty())
                    .map(|part| {
                        part.parse().unwrap_or_else(|_| {
                            panic!("bad coordinate {part:?} in {d:?}");
                        })
                    })
                    .collect();
                for [x, y] in nums.as_chunks::<2>().0 {
                    let (x, y) = (*x, *y);
                    assert!(
                        x >= -0.01 && x <= w + 0.01 && y >= -0.01 && y <= h + 0.01,
                        "({x}, {y}) escaped the {w}x{h} padding box: {d:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_different_seed_draws_a_different_line() {
        assert_ne!(border_paths(120.0, 60.0, 7), border_paths(120.0, 60.0, 8));
    }

    #[test]
    fn a_one_pixel_line_is_gone_over_more_than_once() {
        // One tracing reads as a traced shape; two hands over the same rectangle read as pencil. Each string
        // is one hand (four edges, one subpath each), so two strings and eight subpaths is the floor.
        let d = border_paths(120.0, 60.0, 7);
        assert!(d.len() >= 2, "a border is retraced: {d:?}");
        let subpaths: usize = d.iter().map(|one| one.matches("M ").count()).sum();
        assert!(subpaths >= 8, "four edges, twice over: {subpaths}");
    }

    #[test]
    fn the_selected_mark_is_an_l_outside_the_box() {
        let marks = mark_paths(120.0, 60.0, 7);
        assert!(!marks.is_empty(), "no mark for a real box");
        // The L lives a few pixels past the box's right edge and below its bottom.
        assert!(
            marks.iter().any(|d| d.contains(&format!("{}", 123.0))
                || d.split_whitespace()
                    .any(|n| n.parse::<f32>().is_ok_and(|v| v > 120.0))),
            "the mark is not outside the box: {marks:?}"
        );
        assert_eq!(marks, mark_paths(120.0, 60.0, 7));
        assert_ne!(marks, mark_paths(120.0, 60.0, 8));
    }

    #[test]
    fn the_shadow_is_cut_out_of_its_own_box() {
        let cut = shadow_cut(120.0, 60.0);
        // Two subpaths, even-odd: the outside, and the box that has to stay blank.
        assert_eq!(
            cut.matches('M').count(),
            2,
            "a cut is outside minus inside: {cut}"
        );
        assert!(
            cut.contains("H 120 V 60 H 0 Z"),
            "the hole is the box: {cut}"
        );
        assert!(
            cut.contains("-8 -8"),
            "the outside reaches past the stroke: {cut}"
        );
    }

    #[test]
    fn the_tick_is_stroked_inside_the_box() {
        let tick = check_paths(20.0, 20.0, 7);
        assert!(!tick.is_empty(), "no tick for a real switch");
        // Two segments, two hands: four passes at the very least, and each one starts with a move.
        assert!(
            tick.len() >= 4,
            "a tick is retraced like every other line: {tick:?}"
        );
        for one in &tick {
            assert!(
                one.starts_with('M'),
                "a pass must start with a move: {one:?}"
            );
            for n in one.split_whitespace().filter_map(|s| s.parse::<f32>().ok()) {
                assert!(
                    (-4.0..=24.0).contains(&n),
                    "the tick left its box: {n} in {one:?}"
                );
            }
        }
        assert_eq!(tick, check_paths(20.0, 20.0, 7));
        assert_ne!(tick, check_paths(20.0, 20.0, 8));
    }

    #[test]
    fn the_scroll_strip_is_a_walk_inside_its_strip() {
        let strip = scroll_strip(11, "#2e2e2e");
        assert!(
            strip.starts_with("url(\"data:image/svg+xml,"),
            "not a css url: {strip:.40}"
        );
        assert!(
            !strip.contains('<') && !strip.contains('#'),
            "the markup has to be escaped for a url(): {strip:.40}"
        );
        let d = path_of(&strip);
        let nums: Vec<f32> = d
            .split_whitespace()
            .filter_map(|w| w.parse::<f32>().ok())
            .collect();
        assert!(nums.len() > 12, "a walk of many segments: {d:.40}");
        // It ends at the strip's far edge — that is what lets one tile meet the next — and nothing flies out.
        assert!(
            nums.iter().any(|v| (*v - 240.0).abs() < 1.0),
            "the walk never reaches the end: {d:.80}"
        );
        assert!(
            nums.iter().all(|v| (-4.0..=252.0).contains(v)),
            "the walk left its strip: {d:.80}"
        );
        assert_eq!(strip, scroll_strip(11, "#2e2e2e"), "one seed, one walk");
        assert_ne!(
            strip,
            scroll_strip(12, "#2e2e2e"),
            "a new seed has to be a new walk"
        );

        // The fold is the angle *at* the fold, and it is acute: a squashed strip of tape folds sharply, never
        // into a straight run. Checked over every seed, since the step is derived from the fold and then nudged
        // by the pen's own wobble.
        for seed in 1..=40u64 {
            let v = vertices(&path_of(&scroll_strip(seed, "#2e2e2e")));
            assert!(v.len() > 60, "a strip of short steps: {} vertices", v.len());
            let (tightest, widest) = folds(&v);
            // Wide on purpose: the pen's own wobble bends every measured fold, and the walk now varies its angle
            // by design. What must hold is the shape — always a fold, never a straight run of tape.
            assert!(
                (12.0..=50.0).contains(&widest),
                "seed {seed}: folds run {tightest:.1}°..{widest:.1}°, want about 30°"
            );
        }
    }

    #[test]
    fn the_strip_is_the_same_drawing_in_both_directions() {
        // A horizontal scrollbar is not a second drawing: it is the same walk, handed over along the other axis.
        let vertical = scroll_strip(7, "#2e2e2e");
        let horizontal = scroll_strip_horizontal(7, "#2e2e2e");
        assert!(vertical.contains("width='12' height='240'"), "vertical box");
        assert!(
            horizontal.contains("width='240' height='12'"),
            "horizontal box"
        );
        // The walk is one vector, handed over twice, so the two drawings agree to within what the pen costs:
        // roughr spends its roughness and its bow along the picture's own axes, so the turned copy lands a few
        // degrees off at the widest fold (measured 2.9° at seed 7 with the bowed pen; it was 0.6° when the pen
        // drew straight segments). The claim is "one walk, turned" — not "the same ink".
        let (_, wv) = folds(&vertices(&path_of(&vertical)));
        let (_, wh) = folds(&vertices(&path_of(&horizontal)));
        assert!(
            (wv - wh).abs() < 5.0,
            "the turned copy drifts: {wv} vs {wh}"
        );
        let nv = vertices(&path_of(&vertical)).len();
        let nh = vertices(&path_of(&horizontal)).len();
        assert!(
            nv.abs_diff(nh) <= 1,
            "the turned copy has a different number of corners: {nv} vs {nh}"
        );
    }

    /// Where each segment ends: the last pair of every `C`/`L`. Moves are skipped on purpose — roughr opens
    /// every segment with one, and those starts sit a hair *behind* the previous end (the doubled pass), so
    /// keeping them would put a sub-pixel side into every triple and make the fold check vacuously pass.
    fn vertices(d: &str) -> Vec<(f32, f32)> {
        let t: Vec<&str> = d.split_whitespace().collect();
        let mut out = Vec::new();
        let mut i = 0;
        while i < t.len() {
            let n = match t[i] {
                "M" => {
                    i += 3;
                    continue;
                }
                "L" => 2,
                "C" => 6,
                _ => {
                    i += 1;
                    continue;
                }
            };
            let nums: Vec<f32> = t[i + 1..(i + 1 + n).min(t.len())]
                .iter()
                .filter_map(|s| s.parse().ok())
                .collect();
            if nums.len() == n {
                out.push((nums[n - 2], nums[n - 1]));
            }
            i += 1 + n;
        }
        out
    }

    /// The path inside a strip's data URI.
    fn path_of(strip: &str) -> String {
        strip
            .split("d='")
            .nth(1)
            .and_then(|t| t.split('\'').next())
            .unwrap_or_default()
            .to_owned()
    }

    /// The tightest and widest fold in the walk, as the angle *at* the fold: a straighter run is a wider (more
    /// obtuse) fold, and a squashed strip wants them all acute — about 30°. roughr draws every edge twice, the
    /// second pass a hair to one side, so the corners first collapse to one vertex each; without that the
    /// measurement is of a 0.1px doubling, not of the walk.
    fn folds(v: &[(f32, f32)]) -> (f32, f32) {
        let mut walk: Vec<(f32, f32)> = Vec::new();
        for p in v {
            match walk.last() {
                Some(q) if (p.0 - q.0).hypot(p.1 - q.1) < 1.5 => {}
                _ => walk.push(*p),
            }
        }
        let v = &walk[..];
        let mut worst = 0.0f32;
        let mut best = 180.0f32;
        for w in v.windows(3) {
            let (ax, ay) = (w[0].0 - w[1].0, w[0].1 - w[1].1);
            let (bx, by) = (w[2].0 - w[1].0, w[2].1 - w[1].1);
            let (na, nb) = ((ax * ax + ay * ay).sqrt(), (bx * bx + by * by).sqrt());
            if na > 0.01 && nb > 0.01 {
                let cos = ((ax * bx + ay * by) / (na * nb)).clamp(-1.0, 1.0);
                // `a`/`b` point from the corner outwards, so their angle IS the fold: straight is 180°, a
                // sharp fold is small.
                let fold = cos.acos().to_degrees();
                worst = worst.max(fold);
                best = best.min(fold);
            }
        }
        if worst.is_finite() {
            (best, worst)
        } else {
            (0.0, 0.0)
        }
    }

    #[test]
    fn a_seed_belongs_to_the_node_not_to_the_page() {
        // Two boxes with nothing to tell them apart still get different hands. Without the counter, every
        // id-less node hashed the same empty string and the page was one drawing repeated.
        assert_ne!(seed_for(None), seed_for(None));
        assert_ne!(seed_for(Some("card")), seed_for(Some("card")));
        // Never 0: that is roughr's "pick one for me", and it would leave the drawing out of our hands.
        assert_ne!(seed_for(None), 0);
        assert_eq!(seed_for(None) & 1, 1);
    }

    #[test]
    fn an_op_with_the_wrong_arity_is_skipped_not_trusted() {
        let set = OpSet {
            op_set_type: OpSetType::Path,
            ops: vec![
                Op {
                    op: OpType::Move,
                    data: vec![1.0],
                },
                Op {
                    op: OpType::LineTo,
                    data: vec![2.0, 3.0],
                },
            ],
            size: None,
            path: None,
        };
        assert_eq!(ops_to_d(&set), "L 2 3 ");
    }
}
