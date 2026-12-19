# 0070 — Theme, typography, decoration and motion: the four blocks of the semantic base

Status: Accepted (2026-12-16; extended 2026-12-17 by ADR 0076 with the motion block). Extends ADR 0069 (the colour roles) to the whole token surface.

## Problem

The base had grown by accretion: theme colours, form knobs and type knobs were interleaved, and the
single padding principle ("only padding, never margin") still let every container carry whitespace.
It did not say who owns whitespace, and it had no tokens for line height, indent, whitespace, shadow
strength or blur.

## Decision

1. **Four blocks in the semantic base** (thirty-one leaves, all settings):
   - **Theme** (13 colours): `primary`/`on-primary`, `secondary`/`on-secondary`, `accent`/`on-accent`,
     `disabled`/`on-disabled`, `warn`/`on-warn`, `error`/`on-error`, `border-color`. Theme owns colour
     roles only; decoration and typography never write a colour of their own.
   - **Typography** (7): `fg`/`bg` (text and page endpoints, `light-dark()` by default), `font-size`,
     `font-family`, `line-height`, `indent`, `pad` (whitespace).
   - **Decoration** (7): `round`, `input-round`, `border-width`, `border-style`, `focus-width`,
     `shadow-opacity`, `blur`.
   - **Motion** (4, ADR 0076): `motion-duration`, `motion-easing` — the default timing every effect
     trait reads — plus `frame-fade-duration`, `frame-fade-easing` for the slot-backed frame's
     one-shot highlight (ADR 0027).
   The derived section holds seventeen tokens (`surface`, `muted-fg`, `wash`, `ring`, `ink`, `gloss`,
   `shadow-color`, `shadow-ink`, `pad-sm`, `pad-md`, the five size steps and `motion-fast`/`motion-slow`).
2. **Whitespace belongs to typography.** No `margin` anywhere. `padding` is a typography trait:
   text, an icon-plus-text composition wrapped as typography, and a field's editing area. A media
   node (image, chart, video) alone has no padding and takes the available space while keeping its
   aspect ratio; beside text it shares the text wrapper's padding. Layout space between siblings is
   `gap` under flex/grid; centring is alignment; hit targets use minimum sizes; scrollbar space uses
   `scrollbar-gutter`. A scroll container's own inset for revealing shadows/focus rings belongs to the
   scroll trait, not typography. Safe-area insets are an environment trait; floating offsets are
   positioning (`inset`, `calc`), not margin or padding.
3. **No tables.** The accrete table family is already deleted; data layout uses `grid`/`tiles`. When
   tabular accessibility is requested, produce Markdown instead of an HTML table.
4. **Shadow and blur are decoration tokens.** `--shadow-ink` uses `--shadow-opacity`; `.is-glass`
   reads `--blur` and the modal backdrop scales it by 0.6. The old `--border` shorthand stays deleted:
   borders compose width, style and colour directly.
5. **Tests and the settings surface agree.** `tests/tokens.rs` counts 31 base leaves and 17 derived
   names; `type_variants.rs` reads the line-height token; the settings tables partition the 31 leaves
   into the four groups and expose 32 controls (including `sketch`). When a base leaf feeds a derived
   token, the browser table recomputes that derived token on the region root.

## Consequences

- The settings page has four blocks: theme, typography, decoration and motion. `--pad` drives `.box`,
  `pad-x-sm/md/lg`, `pad-y-sm/md/lg`; `--line-height` drives body text and tighter heading leading;
  `--indent` drives tree and grouped-list indentation.
- Media-only boxes can be padding-free; the old general "container padding" rule is retired.
- The wiki (`css-without-a-framework`) and reflux/reSKILL design notes follow the same vocabulary.
