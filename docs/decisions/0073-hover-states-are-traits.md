# 0073 — Hover states are traits of their own, with their motion attached

Status: Accepted (2026-12-16). Extends ADR 0072 (the link node) and ADR 0069 (colour roles).

## Problem

A link's only hover treatment was an instant underline. Pages wanted a hover wash or a hover border, with the wash derived from the link's own colour and the border able to pick a theme role and any subset of sides. The sheet had no trait for either, and its one generic transition class (`is-ease`, `transition: all 1s ease`) was too broad and too slow to serve as the motion half of a hover effect. Treating animation as a separate trait would also force it to name unknown properties: `transition-property` has to be carried by whatever owns the property being animated.

## Decision

1. **Two hover effect traits, no generic animation trait.** `.is-hover-wash` paints a radial gradient behind the element; `.is-hover-line` grows border lines around it. Each owns the one property it transitions (`opacity` for the wash, `background-size` for the line); a separate motion trait is rejected because it could only write `transition: all` or need an open-ended property list, and `is-ease` stays what it is.
2. **The wash derives from `currentColor`.** A `::before` layer draws `radial-gradient(circle at 50% 50%, color-mix(in oklch, currentColor 22%, transparent), transparent 70%)` with `border-radius: inherit` and `pointer-events: none`, faded by an opacity transition. The transparent counterpart keeps the current hue instead of averaging it with white. No token is read for the wash colour, so the effect follows the colour the link already has on its surface.
3. **Lines are four edge layers with independent bits.** A `::after` layer holds four linear gradient layers positioned at the four edges; `--edge-top` / `--edge-right` / `--edge-bottom` / `--edge-left` start at 0 and `:hover` maps each to its side's length through `background-size`, which transitions from 0% to 100%. `.edge-all` sets all four bits, `.edge-bottom` sets the bottom one, and the individual `.edge-top` / `.edge-right` / `.edge-bottom` / `.edge-left` classes compose in any combination. Modifiers only hoist a bit to 1, so class order never decides the picture. Horizontal lines grow left to right and vertical lines grow top to bottom.
4. **The line colour is a role or `currentColor`.** Without a role class the lines read `currentColor`. Beside a theme role (`.primary`, `.secondary`, `.accent`, `.warn`, `.error`, `.is-disabled`, `.tone-clear`) the existing role rule sets `--hover-line-color: var(--tone)`; no new colour names are introduced.
5. **A hover trait replaces the default underline.** `.link` keeps its instant underline when it carries neither trait; `.link:is(.is-hover-wash, .is-hover-line):hover` turns text-decoration off so a wash or an extending border never stacks with the underline.
6. **No wire or component change.** The traits are classes in `core.css`; `link` already passes `attrs.class` through and its wire shape is unchanged.

## Consequences

- A link selects the state as ordinary classes: `is-hover-wash`, `is-hover-line edge-all primary`, `is-hover-line edge-bottom primary`, `is-hover-line edge-top edge-left accent`, or both traits together.
- Both effects are decorative layers with `pointer-events: none`; they add no nodes, no layout and no headless-browser-independent state. Hover is the existing pointer state, so touch keeps the plain link path.
- `examples/yaml/25.links.yaml` shows the default link, the wash, full and bottom lines, a two-side line, and the combination.
- Hosts that hide `class` (reflux's profile) need their own token/option shape to expose these traits; that is not decided here.
- The rejected shapes: a generic `is-animation` trait (cannot name the property), transitioning `background-image` directly (gradients do not interpolate reliably; the opacity fade avoids that), and four pseudo-elements (one element has only two; four gradient layers in one `::after` give the same independent sides).
