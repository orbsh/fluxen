# 0055 — Colour lives in the token layer only: six palette names, everything else derived

Status: **Superseded by ADR 0069** (accepted 2026-11-26, implemented, tests guard it).

## The problem

In one stylesheet a colour can come from three places: a palette token, a value derived from a
token, and a literal some rule writes itself. The third is the least work and the most expensive —
it is not "one colour more" but **a second source for one colour**: change the theme and it does
not follow; in dark mode it is still that light grey; change the skin and it is the one thing that
was not replaced.

The actual distribution at audit time:

- `var(--secondary)` appeared 12 times in rules, 10 of them drawing lines (borders, strokes,
  dividers). The "secondary" role was in fact doing two jobs: a palette role, and "every line in
  the interface". And `--border-color` had long existed, used in 2 places.
- Modules (the chart) wrote inline styles from JS, with literals like `rgba(0,0,0,.18)` appearing
  6 times: the swatch's inner ring, the menu shadow, the selected background.
- `--surface` was two hard-coded lightnesses (0.965 / 0.205), `--shadow-color` was bare black, and
  the glass effect had 4 `oklch(1 0 0 / …)`.
- `--border-style` was used once, by `--border` only, and its value was always `solid`.

## The decision

1. **There are only two kinds of source value**: six palette names (`accent` / `primary` /
   `secondary` say "what it is", `disabled` / `warn` / `error` say "what it means") and two mode
   endpoints (`--fg` / `--bg`, switched by `light-dark()`). Beyond those there is no third "base
   colour".
2. **Everything else is computed once in the token layer**: `--surface` (the page one step toward
   the ink, written as a `color-mix` blend rather than two lightnesses, so it follows when the
   paper or the ink changes and goes the same direction in both modes), `--border-color` (= the
   secondary), `--wash` (hover/selected background, ink 12%), `--ring` (a 1px inner ring, ink
   18%), `--shadow-ink` (ink 10%). **Alpha rather than a second grey**: a wash lands on whatever
   is under it (page, card, panel) and does not dig a colour hole of its own.
3. **Two absolutes are not derived**: `--ink` (black) and `--gloss` (white). A shadow is light
   absent and glass's highlight is light present, independent of theme; deriving them from the
   palette is why every card glows white in dark mode.
4. **Rules read tokens and write no literals**: `rgb()` / `rgba()` / `hsl()` / hex / an `oklch()`
   without `from` or `var()` all count as literals. `crates/ui_core/tests/tokens.rs` turns this
   into a test: with `@layer tokens` cut out, both stylesheets are scanned literally, and a hit is
   a failure.
5. **The layer splits into two segments, the line drawn on the layer**: `tokens` is not one flat
   table, it has an owner. `@layer options` sits **first** in the layer order
   (`@layer options, tokens, reset, components, utilities, custom;`) and holds thirteen leaves a
   host can replace wholesale: six palette names, four formal ones (`--round`, `--input-round`,
   `--border-width`, `--border-style`), three type ones (`--font-size`, `--font-family`,
   `--focus-width`). A host that appends to this layer wins —
   `@layer options { :root { --accent: …; --round: 14px } }` — same layer, later, no fight, no
   `!important`, no touching the skin, which is far more reliable than "unlayered styles naturally
   beat layered ones". Below it are the endpoints and the
   derivations: `--fg`/`--bg` pair up, and one setting slot holds one value, so they are not
   options; everything further down is computed from those thirteen. **An option must be a leaf**
   (no `var()` / `color-mix()` / `light-dark()`): what can be replaced wholesale must stand on its
   own, or replacing it breaks the derivations beneath. The test guards three things
   (`an_option_is_a_leaf_a_host_can_swap`): exactly thirteen options, each one a leaf, and no name
   written in both segments (that would mean the host sets it and the sheet overrides it).
6. **Modules are no exception**: the chart module writes styles from JS, but its colours read
   `var(--ring)` / `var(--wash)` / `--surface` too — a `<style>` it injects itself, holding four
   class rules. The test guards that as well.
7. **Content colour is the only permitted exception, and it is written in the test**: `--bar`'s
   three gradients (L black to white, C's chroma, H's full wheel) draw colour space itself, not
   interface colour. The test lets them through by declared name (`--bar`), not by remembering a
   person.

## Consequences

- The 12 `var(--secondary)` uses each go home: line-drawing → `--border-color`, background →
  `--wash`.
- `--border-style` **stays**: in this sheet it has one reader (`--border`) and no writer, so it
  looks dead, but the writer is the host — the settings page's picker flips it from `solid` to
  `dashed` and `--border` follows (`gate_settings` step 8 measures exactly this).
- The contrast of selection/hover becomes slightly alpha: it is no longer the same depth on a card
  as on the page, which is wanted (before, one grey read at different strengths on the two
  backgrounds).
- In dark mode `--surface` is now computed by blending (0.208 rather than the hard-coded 0.205);
  the difference is invisible to the eye, but it follows `--bg` from now on.
- One more rule for whoever comes next: **want a new colour? ask first whether it is a palette
  role or a derivation of some value**; if it is neither, it is content.
- The test scans literally, it is not a parser: an id selector like `#face` would be read as a
  colour. Neither sheet has one today; when one appears, write the rule clearly and do not loosen
  the test.