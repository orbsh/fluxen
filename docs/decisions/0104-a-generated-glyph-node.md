# 0104 — A generated glyph node: parametric SVG, three icons, three effects

Status: **Superseded by ADR 0109** (preset animated glyphs, 2026-12-29); kept as history. Original status: **Accepted** (2026-12-25, implemented). Verified: `cargo test --workspace` green; Chromium
probe on a reflux-rendered glyph page and on reSKILL's probe heads: ring breathes, gear spins,
block blinks; turning the preview text's `live` off removes the animation while the glyph stays
visible; two gradient glyphs on one page carry distinct defs ids; the card hugs its text and has
no trailing arrow. `36.glyph.yaml` is covered by the stage example parse test.

## The problem

Streaming cards need a moving mark at the head (a ring that breathes while thinking, a gear that
turns while tools run) and the text tail already had three streaming glyphs — but the tail was
three CSS mask presets tied to one effect each, and the head had no way to choose geometry. A
mask cannot be parameterized (thickness, gradient, tooth profile, spore count); a one-off CSS
sprite cannot serve both places. The runner sprite was also visually weak and is retired.

## The decision

1. **A `glyph` node renders SVG geometry from parameters.** `attrs.shape` is `ring | gear | block`
   (block is the filled square alias). Ring/block take `form: circle | square`, `stroke`,
   `fill`, `gradient`; gear takes `teeth`, `tooth: square | pointed`, `spores`, `spokes`; every
   shape takes `size` (CSS length, default `1em`) and `effect: breathe | blink | spin`
   (default: ring→breathe, gear→spin, block→blink). Effects and shapes are orthogonal.
2. **The renderer generates the SVG inline and caches geometry, not DOM.** `ui_core`'s glyph
   component computes the outer gear path, evenodd holes (spores and spoke cut-outs) and the
   outline details with `f64` math; `GearKey` maps to an `Arc<GearGeom>` in a `OnceLock<Mutex<…>>`
   cache. The gear is one `path` with `fill-rule: evenodd` when filled; when outlined the outer
   path, spore circles and spoke lines are drawn separately. Ring/block use `circle`/`rect`
   primitives directly. Geometry is `currentColor`; `gradient: true` adds a per-instance
   `<linearGradient>` (`currentColor` → transparent) whose id is never cached — two glyphs on one
   page cannot share a defs id. `size` is CSS, never part of the cache key. Defaults are tuned for
   a 1em indicator: the stroke is 1.6 on the 24-unit box, the gear defaults to 8 teeth with deep,
   narrow teeth (root radius 6.9, outer radius 10.1; root half 0.26 pitch, outer half 0.20 square /
   0.07 pointed) so the valley gaps stay open and the teeth read as a cog rather than a ring, and
   spores default to 0 — inner spores/spokes are detail for larger sizes; pass `spores: 5` for the
   Rust-logo ring. When requested, the five spores sit at radius 4.1 with radius 1.4.
3. **Effects are classes, not geometry:** `.glyph.breathe` runs `glyph-breathe` (opacity + scale),
   `.glyph.blink` runs `glyph-blink` (steps), `.glyph.spin` runs `glyph-spin` (rotate), matching
   the text tail's three effects. `prefers-reduced-motion` removes the animation. A host can stop
   the motion without hiding the glyph (`animation: none` while stopped); the glyph never fades
   out by itself.
4. **The text tail keeps its three presets and gains the same vocabulary:** `tail: block | gear |
   ring` maps to the blinking square, spinning gear, breathing ring; `runner` is gone. The tail's
   liveness rule is now **any change** to the text, and a new `TextAttr.live: true` reports the
   same `live beat-a|beat-b` classes without drawing a tail glyph — a sibling host indicator
   (reSKILL's fold-head glyph) uses that state to gate its own animation. After one second of
   quiet the state disappears; the outer tail fades, while a head glyph stays visible and still.

## The shape

```yaml
type: glyph
attrs: {shape: gear, tooth: pointed, teeth: 12, spores: 5, spokes: 2, gradient: true}
```

`36.glyph.yaml` shows the three shapes, the block alias, a pointed gear with spores/spokes and the
gradient ring.

## Consequences

- `content::PROTOCOL_VERSION` moves 17 → 18: `Accrete::glyph` / `GlyphAttr` add a node kind and
  fields, and `TextAttr` gains the optional `live` bool. The DevTools decoder wasm, reflux's schema
  snapshot/profile/SDKs and acc-py binding rebuild in the same round.
- No new dependency: geometry is stdlib math; the cache is small and bounded by the parameter keys
  a page actually uses.
- The ring's default is a stroke circle; `form: square, fill: true` yields the block caret; the
  `block` shape name is that alias, not a second geometry.

## Why not

- **CSS masks for everything.** They cannot express an arbitrary tooth profile, spore count,
  spoke count or gradient; a mask preset would multiply classes per combination instead of
  parameterizing one node.
- **An addon JS module.** A tiny always-present inline glyph should not pay module download/import
  or a host mount hook.
- **Caching DOM or gradient defs.** DOM nodes are owned by Leptos and must be rebuilt per mount;
  a cached defs id collides across glyphs.
