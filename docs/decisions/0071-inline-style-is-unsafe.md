# 0071 — Inline style is unsafe: traits compose as classes

Status: Accepted (2026-12-16).

## Problem

A node's `style` map lets the producer write any CSS declaration straight into one element. That is the
wire's `unsafe` block: it jumps over layer order, the token surface, the theme rules and the trait
vocabulary, and it cannot compose — the next node cannot inherit or override what was written. A product
card that carried `style={"flex": "0 0 180px", "width": "180px"}` is the example: the width was frozen
in the card, its button height was left to flex stretch (measured 39–127 px across cards), and no class
could answer for it.

## Decision

1. **Traits are classes.** Geometry, spacing, colour, edges and effects come from class tokens in
   `trait.css` and the host's profile. A missing trait is added once to `trait.css` (for example
   `.span-all` for a grid item that claims every track) and reused by every node that needs it — not a
   `style` on one node.
2. **Card walls are grid, not wrapped flex.** A wall uses `display: grid` with
   `grid-template-columns: repeat(auto-fill, minmax(180px, 1fr))` and `align-items: start`. The track
   list owns the width: all columns are equal, and when the window is too narrow the track count drops
   so the next card flows to the next row. Items carry no width or `flex-basis`. Flex wrap is for strips
   whose children have intrinsic widths — it wraps too, but each child must state its own basis, which
   is what produced the inline width in the first place.
3. **Inline style survives only as a binding, not as a trait.** Allowed when the value is computed at
   runtime and cannot be spelled by a class — the settings preview writing `background: var(--<token>)`
   for whichever token it is showing. It carries a comment saying why. A literal geometry value is never
   a valid exception.
4. **The producer names traits as classes; the host may also name presets.** A skill writes semantic classes directly (`classes=` in reflux); a profile's `variant=` is an optional preset that expands to classes. A `style` map would reopen the arbitrary-declaration escape hatch.

## Consequences

- reSKILL's chat views use the grid wall (`rx-views` with grid tracks and `.rx-views > :not(.is-card)`
  spanning every track); its tool rows, header zones, notification layer, login card, skill body and
  settings swatch are class tokens. The search-products skill's product card carries no style.
- Fluxen's own examples follow the same rule: the addon frames in `examples/yaml/{00.main,13.canvas.3dbrowser,16.canvas.splat,18.editor,20.forcegraph,21.forcegraph.addon}.yaml` take their sizes from named classes in `assets/trait.css` (`stage-fill`, `addon-model`, `addon-splat`, `addon-editor`, `addon-editor-short`, `addon-graph`), and `examples/walkthrough.py` uses `walkthrough-splat` / `walkthrough-model` / `walkthrough-editor`; `crates/stage/tests/examples.rs` fails if an example node carries `attrs.style`. G2 chart spec `style` (line width, fill opacity) is module payload, not node attrs, and stays.
- Measured on the product wall: five 187 px tracks at 951 px, buttons all 122 × 39 px, no inline `style`
  attribute on the cards.
- New layout needs become a trait in `trait.css` (or a host CSS class); documentation states the rule in
  `why-not-tailwind` and the wiki.
