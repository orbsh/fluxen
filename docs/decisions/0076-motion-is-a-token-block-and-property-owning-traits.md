# 0076 — Motion is a token block, and its traits own the property they move

Status: **Accepted** (2026-12-17).

## Problem

Timing was scattered: `.is-hover-wash` / `.is-hover-line` carried `--hover-duration/easing`, `.is-hover-fade`
carried `--fade-duration/easing`, the pill carried `--pill-duration/easing`, tiles had `--leave-ms` and a
hardcoded `180ms ease` arrival, and every new effect had to pick its own default again. There was no
semantic place where a host could change "the timing of this interface" once, and no named set of motion
traits beside the hover traits: lift, press and loading states were ad-hoc CSS written per page.

## Decision

1. **A fourth base block: motion.** `@layer semantic` base has two new leaves (29 total, up from 27):
   `--motion-duration: 180ms` and `--motion-easing: ease`, plus two frame mount fade leaves
   `--frame-fade-duration: 600ms` and `--frame-fade-easing: ease` (31 total; 2026-12-19, ADR 0027's
   slot-backed frame flash). Derived `:root` gains `--motion-fast:
   calc(var(--motion-duration) * 0.5)` and `--motion-slow: calc(var(--motion-duration) * 2)` (17 derived
   tokens). Reduced motion is not a token: `prefers-reduced-motion: reduce` stays a media query, because
   an OS preference must not be overridden by a theme. `tests/tokens.rs` counts 31/17.
2. **Existing effects read the motion tokens by default, locally overridable as before.**
   `--hover-duration/easing`, `--fade-duration/easing` and `--pill-duration/easing` default to
   `var(--motion-duration)` / `var(--motion-easing)`; tiles' arrival transition uses them and
   `--leave-ms` defaults to `var(--motion-slow)`. A class can still set any per-effect variable.
   Easing applies to the radial reveal: `clip-path: circle(0% → 150%)` interpolates the radius, so
   `--hover-easing` (default `ease`) shapes the expansion speed — `linear` is constant, `ease-out` fast
   start / slow end, `cubic-bezier(...)` any curve.
3. **New motion traits live in `@layer utilities`, each owning one property family** (no new layer, no
   generic animation class — ADR 0073's property-ownership rule still holds):
   - `.is-hover-lift` — individual `translate: 0 calc(-1 * var(--lift-distance))` on hover/focus-visible;
     `--lift-distance: 2px`, `--lift-duration: var(--motion-duration)`, `--lift-easing: var(--motion-easing)`.
   - `.is-press` — individual `scale: var(--press-scale)` on `:active`; `--press-scale: 0.97`,
     `--press-duration: var(--motion-fast)`, `--press-easing: var(--motion-easing)`.
   - `.is-shimmer` — a `::after` overlay sweep (`fx-shimmer` keyframes, gradient derived from `--fg`)
     with `--shimmer-duration: calc(var(--motion-duration) * 8)` and `--shimmer-easing: linear`.
   - `.is-pulse` — an opacity-only `fx-pulse` keyframe with `--pulse-duration: calc(var(--motion-duration) * 10)`,
     `--pulse-easing: ease-in-out`.
4. **Composition is explicit.** A single element has one `transition` value, so the motion-capable
   selectors (`.link`, `.button`, `.button.is-shadow`, `.is-hover-fade`, `.is-hover-lift`, `.is-press`) share
   one transition list carrying fade's colour properties plus `translate` (via `--lift-duration`, 0ms
   fallback) and `scale` (via `--press-duration`, 0ms fallback). Lift and press use the individual
   `translate` / `scale` properties, so they coexist without overwriting a shared `transform`. Fade's
   `--fade-duration/easing` defaults belong only to the link/button/fade selectors. `.is-shimmer` owns
   `::after`, so it is documented as not combining with `.is-hover-line` (which also owns `::after`);
   `.is-pulse` owns only opacity and composes with either.
5. **Reduced motion removes movement, keeps colour.** Under `prefers-reduced-motion: reduce` the shared
   transition duration drops to `0.01ms` as before, lift sets `--lift-distance: 0px`, press sets
   `--press-scale: 1`, shimmer hides its overlay and stops animating, and pulse sets `animation: none`.

## Consequences

- The semantic base has four blocks (theme 13, typography 7, decoration 7, motion 4 — the two global
  motion defaults plus the two frame mount fade tokens); a host setting
  `--motion-duration` / `--motion-easing` retimes every trait whose local variable was not overridden.
- Existing pill default moves from 240ms to the shared 180ms (`--motion-duration`); a host class can
  restore 240ms with `--pill-duration: 240ms`.
- `examples/yaml/26.motion.yaml` demonstrates lift, press, shimmer and pulse as ordinary classes; the
  `motion_traits.rs` guard pins the tokens, traits, shared transition list and reduced-motion rules.
- The shipped release (v0.5.3) carried the first motion CSS; the tree now also has the frame mount
  fade tokens, and reflux's settings page (`examples/{zh,en}/demo_settings.py` + `www/static/reflux.js`
  `TOKENS`) and reSKILL's settings extension partition the semantic base into 31 leaves in four
  groups, with `duration`/`easing` kinds and `motion-fast`/`motion-slow` in `DERIVED`; they vendor the
  sheet and assert equality with it. prism has no CSS-token settings table — its `ui::tokens()` is the
  variant→class preset map and is unaffected; reflux's `profile.tokens` is likewise class presets, not
  CSS variables.

## Alternatives, explicitly not done

- **A fourth CSS layer `motion`**: layers are precedence, not topics; adding one would change the cascade
  for every existing rule and still not give motion a name.
- **A generic `.is-animate` / `.is-ease-all` vocabulary**: `transition: all` fights components and cannot
  name the property it animates (ADR 0073).
- **Putting durations in decoration**: motion is temporal, not shape/edge/shadow; keeping it separate
  makes the four-block host table honest.
- **A reduced-motion token**: would let a theme override the reader's OS preference, which is wrong.
