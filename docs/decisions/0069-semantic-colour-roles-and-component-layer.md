# 0069 — Semantic colour roles in two layers, with a base and a derived section inside

Status: Accepted (2026-12-16). Supersedes the colour surface of ADR 0055.

## Problem

ADR 0055 named six palette entries after hue (`accent` / `primary` / `secondary` and three state names)
and gave every role one `--tone`. That optimised the count of variables, not the roles. Two concrete
failures:

- `--primary` was a pale yellow tint and `--accent` was the teal action colour, so the names
  contradicted what components did with them; a role could paint text, a border or a shadow but not a
  background with readable text, because there was no foreground paired with it.
- `--border` was composed on `:root`, where `var(--border-color)` was substituted once; a descendant
  overriding `--border-color` could not reach it (`.accent.is-border` computed the secondary grey).

## Decision

1. **Two layers.** `@layer semantic` holds colour roles and the form/type knobs; `@layer semantic`
   itself has two `:root` sections: **semantic base** (a host may replace each entry whole: direct
   values or the `light-dark()` pair `--bg`/`--fg`) and **semantic derived** (computed from the base,
   never a setting). Components and utilities only read semantic names. There is no palette/hue layer
   at runtime: a theme is a set of semantic values, and a gruvbox-style background may be named
   `--bg` without lying about its hue.
2. **Roles are pairs.** `--primary`/`--on-primary`, `--secondary`/`--on-secondary`,
   `--accent`/`--on-accent`, `--disabled`/`--on-disabled`, `--warn`/`--on-warn`,
   `--error`/`--on-error`, plus `--border-color`. The teal action colour moves to `--primary`; the
   pale highlight moves to `--accent`. Contrast colours are explicit values, not mixed by guesswork.
   The semantic base now holds twenty-nine leaves in four blocks (ADR 0070, extended by ADR 0076 with motion); the colour block has thirteen roles, with `--bg`/`--fg` in typography as paired endpoints replaced as single values when set.
3. **Derived values stay derived.** `--surface`, `--muted-fg`, `--wash`, `--ring`, `--ink`,
   `--gloss`, `--shadow-color`, `--shadow-ink` and the five size steps live in the second section.
   `--surface` mixes the paired `--bg`/`--fg` directly (one `color-mix`, no outer `light-dark()`).
   There is no `--border` shorthand: every consumer composes `--border-width`, `--border-style` and
   `--border-color` directly, so a local `--border-color` (or `--tone`) reaches the edge. A subtree
   override does not recompute root derivatives; `.inverse` therefore writes
   `color: var(--bg); background-color: var(--fg)` directly.
4. **Paint positions and traits stay separate.** A role paints through `.text`, `.is-border`,
   `.is-shadow`, `.fill` (background + `on-tone`) or `.is-highlight:hover`. Padding (`pad-x-sm/md/lg`, `pad-y-sm/md/lg`),
   border (`is-border`/`is-borderless`), shadow (`is-shadow`) and inversion (`.inverse`) remain
   separate classes, not part of the colour role.
5. **Tests hold the boundary.** `tests/tokens.rs` reads the two `:root` blocks of `@layer semantic`:
   the base has twenty-nine settable leaves (ADR 0070/0076), each a leaf (or the `--bg`/`--fg` pair with `light-dark()`); the
   derived section shares no name with it; rules outside the semantic layer paint no colour literal.
   `type_variants.rs` follows `muted` to `--muted-fg`. The settings tables expose the twenty-nine base
   leaves in theme/typography/decoration/motion groups and document every token outside them.

## Consequences

- The settings page draws thirteen colour controls with semantic labels, not palette hue labels.
- Buttons default to the `primary` role; a borderless filled nav button is `primary` + `fill` +
  `is-borderless`, and the navigation bar and the body container below it each carry `pad-x-lg`; the root shell has no padding.
- `reflux.css` no longer needs the red/green border workaround or its own image `object-fit` guard;
  both live in `core.css` (`.is-border` uses the components; global `img` sets `object-fit: contain`).
- A button exposes component-domain variables (`--button-bg`, `--button-fg`, `--button-border-*`,
  `--button-radius`) that default to the semantic roles; a host can repaint a button without
  inventing a new semantic token.
- `@layer options` and `@layer tokens` no longer exist as separate layers; existing host overrides
  write to `@layer semantic { :root { … } }`.
