# 0109 — Preset animated glyphs replace generated glyph geometry

English | [简体中文](0109-preset-glyphs.zh-CN.md)

- Status: Accepted (2026-12-29); implemented 2026-12-29
- Supersedes: ADR 0104's generated glyph (`ring | gear | block` + effects)

## Context

ADR 0104 made `glyph` render parametric SVG geometry at runtime (`ring` / `gear` / `block` crossed
with `breathe` / `blink` / `spin`), with a geometry cache, a per-instance gradient id and
parameter tuning for small sizes. The complexity is in the renderer and the result is hard to
judge at signpost sizes; the product wants a fixed family of expressive agent-activity marks that
are known-good because they were drawn and animated together as one set.

## Decision

1. **The glyph node names a preset, not geometry.** `GlyphAttr` is reduced to `class`, `selector`,
   `preset: GlyphPreset`, `size`. `GlyphPreset` is the closed 54-name vocabulary:
   `tool`, `workflow`, `search`, `thinking` (default), `streaming`, `document`, `code`, `database`,
   `voice`, `browser`, `image`, `inference`, `memory`, `done` (icons1 agent marks),
   `retry`, `retry_warn`, `rate_limit`, `upload`, `download`, `cloud_sync`, `save`, `verify`,
   `send`, `export` (icons3 application task marks), `reconnect`, `live`, `record_mic`,
   `record_video`, `notify`, `locate`, `delete`, `connect`, `boost`, `pairing` (icons4 connection,
   hardware and system-status marks), `pay`, `bill`, `analytics`, `metrics`, `write`, `sort`,
   `translate`, `archive`, `approve`, `delivery` (icons5 commerce, analysis and editing marks), and
   `deploy`, `security`, `biometric`, `alert`, `merge`, `container`, `key`, `polish`, `swipe`,
   `maintenance` (icons6 devops, security and interaction marks).
   `shape`, `effect`, `form`, `stroke`, `fill`,
   `gradient`, `teeth`, `tooth`, `spores` and `spokes` are removed.
2. **Tail presets are fixed typing cursors too (icons2).** `TextAttr.tail` becomes the closed enum
   `TextTailPreset { dot, bar, sparkle, ring, block, dots }`; no string fallback, no old `gear`.
   The text renderer injects a `.text-tail` span holding the preset's inline markup after the last
   character (into the last markdown block's HTML or after plain text); CSS owns layout, `live`
   opacity and `beat-a`/`beat-b` cycle restart, and reduced motion.
3. **Preset artwork and motion are fixed assets in the renderer.** `ui_core::components::glyph`
   builds each glyph preset's static inline SVG children (24×24 viewBox, `currentColor`,
   per-preset `stroke-width` and classes), and `ui_core::widgets::text` emits the typing cursor's
   markup; `assets/component.css` owns every motion class and keyframe (`glyph-spin`,
   `glyph-spin-ccw`, `glyph-search`, `glyph-pulse`, `glyph-bounce`, `glyph-scan`, `glyph-blink`,
   `glyph-db`, `glyph-wave`, `glyph-radar`, `glyph-float`, `glyph-node`, `glyph-pop`, and the
   `tail-*` twins for the six cursors). There is no runtime geometry generation, parameter cache or
   gradient defs id.
4. **Motion is opt-out, not opt-in.** A glyph or tail animates while mounted/live;
   `prefers-reduced-motion` removes all motion while keeping the icon visible. A host can pause a
   glyph by setting `--glyph-play-state: paused` on it; the glyph never hides itself while stopped.
5. **Classes stay in the component region.** Every glyph instance is
   `--glyph-- glyph preset-<name> _ __ <external>`; animation classes are scoped under `.glyph`,
   so the page's own class vocabulary is untouched. The tail's markup lives under `.text-tail`;
   its motion lives in `component.css` under `.text` and still uses the `live beat-a|beat-b`
   restart cycle. The old `::after` tail masks, `block`/`gear`/`ring` string vocabulary and
   `gear` preset are removed.
6. **Wire version stays 20.** `GlyphAttr` and `TextAttr.tail` changed together in the same
   unreleased wire revision; the combined change uses protocol 20 (no 21). `examples/yaml/36.glyph.yaml`
   shows all 14 glyph presets, and `examples/yaml/42.typing.yaml` shows the six tail presets. The
   DevTools decoder artifact and downstream schema/SDK/vendor copies are rebuilt from the new wire.

## Rationale

The renderer should not be a geometry synthesizer for visual marks. A fixed preset set lets the
artwork and motion be tuned together, keeps the wire tiny, makes behaviour identical at every
instance, and removes cache/gradient-id machinery that only existed for procedural SVGs.

## Rejected options

- **Keep generated geometry and add presets alongside it.** Two icon systems, both maintained;
  generated parameter combinations remain unverified at small sizes.
- **SVG sprite sheet or external asset files.** Adds a fetch/host coupling for a handful of tiny
  inline marks; inline SVG keeps the node self-contained and `currentColor` works everywhere.
- **SMIL or animated SVG inside the markup.** Harder to pause with host CSS and to respect
  reduced motion; class-driven CSS animations match the rest of fluxen's motion vocabulary.

## Consequences

- Existing producers using `shape`/`effect` must switch to `preset`; unknown old fields are
  ignored by serde, so the node still renders the default preset until migrated. `TextAttr.tail`
  users must choose one of the six new preset names (`block` still means the terminal block;
  `gear` is gone).
- `36.glyph.yaml`, `42.typing.yaml`, schema/SDK fixtures, `motion_traits.rs`,
  `accrete/tests/glyph.rs`, `llms.txt` / `llms.zh-CN.md` and ADR 0093's vocabulary list follow the
  new field set.
