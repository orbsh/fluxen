# 0075 — The pill is a shape of the menu, not a second menu

Status: **Accepted** (2026-12-17).

## Problem

A form sometimes wants the "one of these N words" control drawn as one capsule with a sliding thumb
(a segmented control) rather than as stacked rows or a row of buttons: every choice is visible at
once, exactly one is marked, and the mark moves. The vocabulary already has two related controls —
`input kind: bool` is a checkbox, `picker kind: bool` is a bool switch, and a `picker` menu chooses
one string key from `candidates` or an `options` slot. Adding the capsule as a second picker kind or
a new node would give two names with identical semantics: the same candidate source, the same
single-key value, the same `source` / reset / loom exit. ADR 0050 draws the line at the domain —
`input` kinds are appearances of one behaviour, `picker` kinds are components that own a domain
(interval, bool, colour, word list) — and a capsule with N word options owns the same word-list
domain as the menu.

## Decision

`picker` gains one optional attribute on the menu: `attrs.pill: bool` (ADR 0075).

- It is a **shape of the menu**, not a kind: `kind` stays absent or `text` / `{type: text,
  candidates}`; rows still come from non-empty `candidates`, otherwise the `options` list slot; the
  checked value is still one key (the same `keys_of` / `pack` path, one string packed).
- The capsule is single-choice and always open. Contradictory declarations refuse at load in
  `stage/src/proto.rs` (`pill_conflict`): `pill: true` with `multiple: true`, with `expand: true`,
  with a column `dir` (`col` / `col-reverse`), or on a non-menu kind (slider, switch, colour). A
  frame bypassing the proto gets the pill drawing with single-choice behaviour anyway; the loader
  is where the contradiction is named.
- Pressing the already selected segment is a no-op (no emit). Pressing another segment replaces the
  choice and sends through the enclosing loom with `Emit::IMMEDIATE`, like a menu row.
- The drawing: one `.picker-pill` track (grid of equal columns), a `.picker-pill-thumb` whose
  `--pill-at` / `--pill-count` custom properties track `chosen`, and `.picker-pill-seg` buttons whose
  `selected` class and `aria-checked` track the same signal. Segments and thumb are stable nodes, so
  the thumb moves by a CSS `transform` transition rather than by rebuilding the track per click.
  With no rows the pill renders nothing (`.pill-empty`). The slide and colour transitions read
  `--pill-duration` (`var(--motion-duration)`, 180ms) and `--pill-easing` (`var(--motion-easing)`, ease), the same custom-property pattern as the hover
  traits, so a host class can tune them; `prefers-reduced-motion: reduce` drops the duration to
  0.01ms. Colours come from the semantic tokens (`--primary`, `--on-primary`, `--wash`, `--line`, `--fg`); the sketch skin still draws its border via
  the usual `rough::drawn_border` layer.
- No new Accrete variant, no new `PickerKind`, and no change to `input`.

## Consequences

- Docs and conversation call it the menu's pill/segmented shape; there is one menu concept with four
  attributes (`expand`, `dir`, `multiple`, `pill`), and `pill` mutually excludes the first three.
- Consumers write `attrs: {pill: true}` plus `kind: {type: text, candidates: [...]}` (or bind
  `options`); old frames are unchanged and the wire field is additive.
- Segments are equal-width (grid columns); an unusually long word widens the control rather than one
  segment, which keeps the thumb geometry exact (`width: (100% − padding) / count`).
- A future multi-choice capsule or folded capsule would need its own decision; neither is written
  here, and the load-time refusal keeps a frame from silently getting one of them.

## Alternatives, explicitly not done

- **A new `picker kind` (e.g. `segment` / `capsule`)**: duplicates the menu's candidate, value and
  exit semantics and splits the word-list domain across two kinds; refused by ADR 0050's criterion.
- **A new Accrete node or an `input kind`**: the capsule has a candidate vocabulary and an
  orientation, which `input` explicitly does not carry; a new node repeats `picker` wholesale.
- **A skin/CSS class only**: a class could paint a capsule but not express the shape contract
  (single choice, no fold, always expanded) nor the load-time refusal; the attribute is the
  declaration, the skin is free to paint it.
