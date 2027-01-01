# Why not Tailwind

Tailwind is a good tool for a front-end team that writes pages by hand. This note is not an argument against it in general; it records why the renderer ships its own stylesheet, and what that stylesheet is for. `trait.css` is not a smaller Tailwind: it answers a different question — how a server-driven UI gets a complete, static, host-configurable style layer with no build step.

## 1. Composition is the principle

`trait.css` has no `.card`. A card is `.box` with `.is-card` — the surface, its corner and soft shadow; a drawn edge is `.is-border`, opted in when a host asks for it — and its layout, spacing and emphasis are further classes on their own axes: `.flex`, `.grid` for structure; `gap` / `gap-*` and `pad-*` for space; `.is-shadow` for elevation; `.tone-*` and `.accent` for colour; `.is-*` for state. Each class is one property and one value; none of them carries a look the others have to defeat.

Composition is the contract, not a convenience. A host that wants squarer cards replaces `--round` and the composition still holds; a page that wants no shadow omits `.is-shadow` and nothing else moves; a utility never has to beat a component bundle, because there is no bundle — it adds a trait and the layer order does the rest.

Modern CSS is what makes a composed vocabulary safe. Native nesting scopes a trait to the container that gives it meaning: the six flex knobs (`ac`, `ai`, `as`, `jc`, `ji`, `js`) and the direction subclasses (`col`, `rev`, `wrap`) are written inside `:where(.flex)`, so they take effect only when the container is a flex container; `.grid` comes after `.flex`, so a container carrying both reads as a grid. A class that means nothing on its own is not a mistake — its meaning is the container it is nested in, not a rule the page has to remember.

That is also why the utility names are suffix-shaped rather than semantic: `gap-md` is only a gap, `pad-y-md` is only vertical padding (`.pad-x-*` is the other axis), `text-md` is only a font size. One prefix per dimension, so two classes read as one statement instead of a guess.

## 2. Zero build is a requirement

Tailwind's vocabulary is produced by a preprocessor: the build scans template strings and emits the classes it finds. A renderer whose layout arrives over the wire has no template to scan: a combination the build never saw is a class that does not exist, and the page renders as if the rule had never been written.

`trait.css` (the shared traits) and `component.css` (component-only rules, ADR 0093) are two static files. The browser loads them; no Node, no PostCSS, no pipeline sits between the protocol and the pixels. Nothing is generated per deployment, so nothing can be missing from them.

## 3. Modern CSS is the precondition

Zero build is only possible because the browser absorbed the jobs a build step and a runtime script used to do. Every feature below is here for one reason: to derive a value at runtime from a single source, instead of enumerating it at build time.

Custom properties are the theming mechanism. A token is defined once and read everywhere; a preprocessor variable is substituted at build time, so a host could not override it afterwards. The thirty-two knobs (§4) work because of this, not in spite of it.

`color-mix()` and `oklch(from …)` derive the rest from them: surfaces, the hover wash, shadows and focus rings are computed, not listed. A skin is a few values, not a palette.

`@property` gives the tokens that need one a type, so a bad value fails at the definition instead of propagating down the tree (§8).

Geometry that a page would otherwise measure in JavaScript is now declarative: `subgrid` lends one track list to a header and its rows (§7), `aspect-ratio` keeps a swatch square, `100dvh` keeps the shell at the real viewport height when a mobile toolbar appears, and `max()` and `minmax()` size the focus ring and the tile tracks.

Where engines still differ, the difference is declared rather than detected: WebKit pseudo-elements carry the painted scrollbar, and an `@supports not selector(::-webkit-scrollbar)` block carries the standard `scrollbar-color`/`scrollbar-width` fallback — one intent, two spellings, no feature-detection script.

Dark mode, layer order and nesting are the same story, argued where they belong (§5, §6, §1).

The common thread: variables, nesting, colour functions, theme pairs — each was a preprocessor's job and is now the platform's, at the cascade level where a host can override it. Every feature the platform added is meant to be used directly; a preprocessor today is paying a build step for work the browser already does.

That is the sharpest way to state the position. A framework that still needs a preprocessor is not evidence that CSS is insufficient — CSS grew the feature. It is evidence that the framework has not moved off its workaround; and where the workaround was never needed, it is the chooser's failure too. The failure is never CSS's.

## 4. Thirty-one knobs in four blocks, not a palette

Tailwind's freedom is the product: hundreds of scales, a colour for every step. For a whitelabel host that freedom is a liability — taking over the skin means overriding a vocabulary rather than a variable, and the result drifts from the original instead of replacing it.

`trait.css` exposes thirty-two semantic base options in `@layer semantic`, in four blocks: **theme** (fourteen colour roles: `primary`/`on-primary`, `secondary`/`on-secondary`, `accent`/`on-accent`, `disabled`/`on-disabled`, `warn`/`on-warn`, `error`/`on-error`, `border-color`, `canvas`), **typography** (`fg`/`bg` as paired `light-dark()` endpoints, `font-size`, `font-family`, `line-height`, `indent`, `pad`), **decoration** (`round`, `input-round`, `border-width`, `border-style`, `focus-width`, `shadow-opacity`, `blur`), and **motion** (`motion-duration`, `motion-easing`, `frame-fade-duration`, `frame-fade-easing`). Everything else — surface, muted text, wash, ring, shadow ink, whitespace steps, type steps and the fast/slow motion steps — is computed from that base. There is no hue-named primitive layer: a host overrides semantic roles and the rest follows; it never chooses a colour per component.

Spacing follows the same split. There is no `margin`: siblings are separated by the container's `gap` (flex/grid), centring is alignment, hit targets use minimum sizes, scroll containers use `scrollbar-gutter`. `padding` is typography's own trait (driven by `--pad`): media alone has none, media beside text shares the text wrapper's whitespace; a scroll container's own inset for shadows/focus rings belongs to the scroll trait. Tables are not a component — fluxen's accrete layer deleted the table family and data layouts use grid/tiles; when an accessible table is genuinely needed, emit Markdown instead.

The knobs are also a runtime API, not a build-time theme. A custom property can be written by script, so a host's settings page changes `--primary` while the page is running and every derived surface follows on the next frame — no rebuild, and the choice can be per device. A theme compiled into CSS can only change by rebuilding it.

### Traits, not ad-hoc styles — `style` is the wire's `unsafe`

A node's `style` map bypasses layer order, tokens, the theme and the trait vocabulary, and it cannot compose: nothing downstream inherits or overrides it. Treat it as Rust's `unsafe` — allowed only for a value that is a runtime binding no class can spell (a settings swatch writing `background: var(--<token>)` for the token it is showing, with a comment), never for geometry. Normal code composes classes; a missing trait is added once to `trait.css` (`.span-all` claims every track) so every node inherits it. The producer names a variant, the host maps it to classes.

This also settles flex against grid. A wall of cards is grid: `display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); align-items: start`. Tracks own the width, so columns stay equal, and when the window narrows the track count drops — the extra card flows to the next row without any per-card width. Flex wrap also wraps, but only when each child states its own `flex-basis`; that is exactly where the inline width came from (and why one card's stretched button came out 127 px high while another's was 39 px). Flex wrap is for strips whose children have intrinsic sizes (tags, toolbars).

## 5. Dark mode is a token property, not a second class

In Tailwind, dark mode is a variant: every declaration gets its `dark:` twin, and the protocol has to carry colour decisions it has no business knowing.

Here `color-scheme: light dark` and `light-dark()` make each token a pair at the definition. Components name roles (`.box`, `.text.muted`, `.is-shadow`) and the browser flips them. No class per theme, and no colour is ever stated at the page level.

## 6. Layer order ends the specificity war

Four layers, declared before anything else because order is decided by first appearance: `semantic` < `reset` < `components` < `utilities`. A higher layer beats a lower one regardless of selector weight, so a utility needs no `!important` and no pile-up of classes to win.

Components are wrapped in `:where()`, so their specificity starts at zero. A page's own stylesheet — loaded after `trait.css` and writing into the same layer — overrides a component with a plain selector; it does not have to out-specify it.

## 7. Components, not pixels

Tailwind has no components. A tree with guide lines, a stepper, a switch, a numeric interval selector — each is dozens of nested elements and tool classes, written again by every team that needs one.

The primitives here are the protocol's nouns. `.tree` indents by `--tree-indent` (guide lines are optional), `.stepper`, `.switch` and `.interval` are controls with structure, and `.tiles.cols` uses CSS subgrid: one track list declared once, so a header and every row line up without JavaScript measuring anything.

## 8. Types where a bad value would otherwise leak

An unregistered custom property accepts anything: `--depth: hgih` inherits as a string, `calc()` returns nonsense, `--leave-ms: 350` never transitions, and nothing complains.

`@property` registers the typed singletons here — two `<integer>`, one `<time>`, one `<color>`, four `<length>`. A bad value is rejected at computed-value time and falls back to the initial value at the definition, instead of propagating down the tree meaning something else.

## When Tailwind is the right answer

| Situation | Tailwind | `trait.css` |
|---|---|---|
| static pages, a design handed over as pixels, a team that owns the markup | the right tool | out of place |
| server-driven UI, zero build, whitelabel hosts | heavy, and it needs a preprocessor | what it was built for |

In one sentence: Tailwind is a brush for drawing a page; `trait.css` is a typesetting engine for rendering a protocol.