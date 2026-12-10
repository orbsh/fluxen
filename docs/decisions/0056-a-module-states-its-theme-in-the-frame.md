# 0056 — A module states its theme in the frame

Status: **Accepted** (2026-12-02).

## Background

Measured 2026-11-26: with the page switched to dark, a chart in the canvas was almost invisible — the
axis and legend labels took G2's default (light) theme, black text on a dark ground. Everything
outside the module already went through the token layer by then (ADR 0055); only the patch the module
drew still stood on the old theme.

Two roads were on the table, and the user ruled on 2026-12-02:

1. the module reads the host's CSS variables (`--fg` and the like) and follows the page's tokens;
2. the frame declares the theme, and the host does as the frame says.

## Decision

**The second: the frame declares.**

The reason is not ease of implementation but ownership: ADR 0020/0025 already settled that "a renderer
is a url and its data is the spec" — the framework does not know what a module is, and should not know
what it ought to look like. That being so, by what right would the host decide its theme for it? The
token layer (ADR 0055) describes the host's own interface; it has no opening into a module's inside,
and should not have one. The frame is the one place a producer can speak, and the producer is exactly
the one that knows "what page this content is drawn on".

**Shape**: `theme` travels as a top-level key of the chart spec — G2's own names (`classic` /
`classicDark`) — hot-applied through `chart.options()` like the rest of the spec, with no remount
needed. `g2chart` already treated it as a view-level key in `VIEW_KEYS` (`coordinate`, `axis`,
`scale`, `interaction`, `animate`, `padding`, `theme`, `legend`), so this is not a new mechanism but an
entrance that already existed and had never been used, written down as a contract.

**What it does not do**: the host does not read CSS variables on a module's behalf, and
`canvas.options` gains no `theme` — `options` is mount-time, one-off, module-private configuration
(ADR 0017), whereas the theme has to travel with the spec so that it changes together with the data
update.

## Consequences

- A frame that writes no `theme` keeps G2's default (`classic`, light). That is an explicit contract,
  not a defect: a dark page's producer has to say so itself.
- The module's own chrome (legend, mark-switch buttons) still goes through tokens and follows the
  page. So the frame's declaration should agree with the page; a disagreement means the producer wrote
  it wrong, not that the renderer holds two truths.
- A theme change needs no remount: `update` goes through `chart.options()`, and theme and spec redraw
  together.

## Evidence

On 2026-12-02 a real-machine probe (chromium + chromedriver, the module and `g2.min.js` in a temporary
directory) measured two things:

- the frame's `theme` really reaches G2: with a recorder installed on `Chart.prototype.options`, the
  two mounts recorded `classic` and `classicDark` respectively;
- it really changes the drawing: same data, same module, `classic` rendered 1472 opaque pixels at mean
  brightness 60.3 (919 dark pixels, 0 bright), `classicDark` rendered 2757 at mean brightness 226.9 (4
  dark, 2197 bright) — the labels flipped from black to white.

The probe script does not enter the repository (it depends on a temporary copy of the module and on
the G2 package); the numbers are recorded here, and how to rerun it is written in the same handover
record: start a static server, put `assets/modules/g2chart/{index.js,cbor.js}` and
`crates/ui_leptos/assets/g2chart/g2.min.js` together, mount twice in a page with the shape above, and
read pixels.