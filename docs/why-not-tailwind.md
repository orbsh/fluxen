# Why not Tailwind

Tailwind is a good tool for a front-end team that writes pages by hand. This note is not an argument against it in general; it records why the renderer ships its own stylesheet, and what that stylesheet is for. `core.css` is not a smaller Tailwind: it answers a different question — how a server-driven UI gets a complete, static, host-configurable style layer with no build step.

## 1. Composition is the principle

`core.css` has no `.card`. A card is `.box` with `.is-card` — the surface and its border — and its layout, spacing and emphasis are further classes on their own axes: `.flex`, `.grid`, `.tiles` for structure; `gap-*` and `pad-*` for space; `.is-shadow` for elevation; `.tone-*` and `.accent` for colour; `.is-*` for state. Each class is one property and one value; none of them carries a look the others have to defeat.

Composition is the contract, not a convenience. A host that wants squarer cards replaces `--round` and the composition still holds; a page that wants no shadow omits `.is-shadow` and nothing else moves; a utility never has to beat a component bundle, because there is no bundle — it adds a trait and the layer order does the rest.

Modern CSS is what makes a composed vocabulary safe. Native nesting scopes a trait to the container that gives it meaning: the six flex knobs (`ac`, `ai`, `as`, `jc`, `ji`, `js`) and the direction subclasses (`col`, `rev`, `wrap`) are written inside `:where(.flex)`, so they take effect only when the container is a flex container; `.grid` comes after `.flex`, so a container carrying both reads as a grid. A class that means nothing on its own is not a mistake — its meaning is the container it is nested in, not a rule the page has to remember.

That is also why the utility names are suffix-shaped rather than semantic: `gap-md` is only a gap, `pad-md` is only padding, `text-md` is only a font size. One prefix per dimension, so two classes read as one statement instead of a guess.

## 2. Zero build is a requirement

Tailwind is a compiler. It scans template strings at build time and emits the classes it finds. A renderer whose layout arrives over the wire has no template to scan: a combination the build never saw is a class that does not exist, and the page renders as if the rule had never been written.

`core.css` is one static file. The browser loads it; no Node, no PostCSS, no pipeline sits between the protocol and the pixels. Nothing is generated per deployment, so nothing can be missing from it.

## 3. Thirteen knobs, not a palette

Tailwind's freedom is the product: hundreds of scales, a colour for every step. For a whitelabel host that freedom is a liability — taking over the skin means overriding a vocabulary rather than a variable, and the result drifts from the original instead of replacing it.

`core.css` exposes thirteen options in `@layer options`: `--primary`, `--secondary`, `--accent`, `--warn`, `--error`, `--disabled`, `--font-family`, `--font-size`, `--round`, `--input-round`, `--border-width`, `--border-style`, `--focus-width`. Everything else is derived from them: surfaces, the hover wash, borders and shadows are computed with `oklch()` and `color-mix()`. A host overrides a handful of values and the rest follows; it never chooses a colour per component.

## 4. Dark mode is a token property, not a second class

In Tailwind, dark mode is a variant: every declaration gets its `dark:` twin, and the protocol has to carry colour decisions it has no business knowing.

Here `color-scheme: light dark` and `light-dark()` make each token a pair at the definition. Components name roles (`.box`, `.text.muted`, `.is-shadow`) and the browser flips them. No class per theme, and no colour is ever stated at the page level.

## 5. Layer order ends the specificity war

Six layers, declared before the imports because order is decided by first appearance: `options` < `tokens` < `reset` < `components` < `utilities` < `custom`. A higher layer beats a lower one regardless of selector weight, so a utility needs no `!important` and no pile-up of classes to win.

Components are wrapped in `:where()`, so their specificity starts at zero. A host's `custom.css` overrides a component with a plain selector; it does not have to out-specify it.

## 6. Components, not pixels

Tailwind has no components. A tree with guide lines, a stepper, a switch, a numeric interval selector — each is dozens of nested elements and tool classes, written again by every team that needs one.

The primitives here are the protocol's nouns. `.tree` draws its guides from `--depth`, `.stepper`, `.switch` and `.interval` are controls with structure, and `.tiles.cols` uses CSS subgrid: one track list declared once, so a header and every row line up without JavaScript measuring anything.

## 7. Types where a bad value would otherwise leak

An unregistered custom property accepts anything: `--depth: hgih` inherits as a string, `calc()` returns nonsense, `--leave-ms: 350` never transitions, and nothing complains.

`@property` registers the typed singletons here — two `<integer>`, one `<time>`, one `<color>`, four `<length>`. A bad value is rejected at computed-value time and falls back to the initial value at the definition, instead of propagating down the tree meaning something else.

## When Tailwind is the right answer

| Situation | Tailwind | `core.css` |
|---|---|---|
| static pages, a design handed over as pixels, a team that owns the markup | the right tool | out of place |
| server-driven UI, zero build, whitelabel hosts | heavy, and it needs a compiler | what it was built for |

In one sentence: Tailwind is a brush for drawing a page; `core.css` is a typesetting engine for rendering a protocol.