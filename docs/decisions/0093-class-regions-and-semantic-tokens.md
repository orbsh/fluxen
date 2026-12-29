# 0093 — Three class regions: own words, traits, external

Status: **Accepted** (2026-12-24, implemented). Verified: `cargo test --workspace` green; unit tests
`class::tests::marker_own_state_separator_traits_external`, `tiles::tests::the_four_directions_become_classes`,
`a_tiles_with_no_dir_is_a_vertical_list`; `tokens.rs` checks both sheets; Chromium probe strings under §Measured.

## Context

ADR 0091 put the component marker `--<wire-name>--` first on every component root and `__` between the component's classes and consumer classes (`attrs.class`). The region before `__` stayed untyped, and it holds two vocabularies with different owners:

- **traits** — `.flex` / `.grid` / `.box`, the axis and layout words `.col` / `.rev` / `.wrap` / `.gap-*`, the traits `.round` / `.bold`, states and effects `.is-*`, `.hide`. `trait.css` defines them and any page HTML may write them directly; that is what makes `trait.css` "CSS without a framework".
- **component words** — `tiles`'s `cols` / `window` / `rot` / `dir-*`, `tree`'s `tree-row` / `tree-twisty`, `picker`'s `is-pill` / `interval`, `input`'s `rough-host` / `input-box` / `is-checkbox`, `text`'s `markdown` / `tail-*`, `frame`'s `open` / `popup` / `layer`. Only one component's DOM carries them and only that component styles them.

`trait.css` was both sheets at once: the trait vocabulary plus the component rules (73 selector lines name a component class today). Nowhere else existed for a component's own look, so it accumulated there. And a multi-mode component cannot be read from `--tiles--` alone: the state that decides its behaviour (one dimension or two, which way items flow, which picker sub-widget it is) has no readable place in the class list.

## Decision

1. **Sheets by owner.** `assets/trait.css` holds traits only — a selector in it names no component word and no marker. `assets/component.css` (new) holds component-only rules: one component's structure and skin (tiles' track wiring and header/cells, picker shells — colour field bars, datetime buttons, pill —, the input box and stepper, text's markdown typography and tail glyphs, the sketch rough host). Its selectors anchor on the component's own classes (`tiles`, semantic tokens), never required in `trait.css`. `assets/overlay.css` keeps its role (skin override mirroring the sections). Every sheet list (`index.html`, `scripts/ui_dist.py`, Dockerfile, README) gains `component.css`, linked after `trait.css` and before `overlay.css`.
2. **Three regions with two boundary tokens** on every component element:

       [--<wire-name>--] <own words> _ <traits> __ <external>

   Left of `_` are the component's own words (base noun, node id, semantic tokens); between `_` and `__` are trait words spelled exactly as a page may write them; after `__` external classes (ADR 0091). The marker is only on component roots. `_` and `__` are always emitted, even when their region is empty, so the shape is stable: split at the first `_` and the first `__`.
   `_` is the separator token because a class name is a CSS ident (`._` is valid without escaping; `:` `|` `/` are not class-name characters); `--` is rejected (it is the marker's own delimiter and custom-property syntax); `__` is already the external boundary and the count keeps the two apart.
3. **Why the boundary is needed.** Two plain words can be nearly one word — `cols` (own) against `col` (trait) — so token shape alone does not say which vocabulary a class came from; the region does. Inside a region a semantic token must not be the exact string of a trait word (no state `flex`), but near forms need no avoidance rule.
4. **Semantic tokens are the component's state words.** A token exists when a mode has to be read off the DOM: dimension, direction in the two-dimensional mode, the picker sub-widget, `window` / `rot`. A token is either a hook with `component.css` rules (the mode needs declarations no trait expresses — `d2`'s subgrid track wiring, `pill`'s shell and thumb) or a pure placeholder with no CSS (traits already say everything — the one-dimensional list is `flex` + its direction trait). Behaviour a trait already provides is emitted as the trait and never duplicated as a semantic token: `tiles` in one dimension emits the direction as flex traits (`col`, `rev`, `col rev`); in two dimensions the direction changes the grid's axes, which no trait says, so `dir-row` / `dir-col` / `dir-row-reverse` / `dir-col-reverse` are semantic tokens with `component.css` rules. Order inside the own region: noun first, semantic tokens after (marker, noun, state — the reading order a debugger wants).
5. **`class.rs` changes.** `component_class(component, own, traits, external)`, `root_class(component, own, traits)`, `inner_class(own, traits, external)`. Every call site classifies its emitted words as own or trait — one array no longer mixes them, and a mixed call does not compile. Node ids (which double as class hooks) are own words.
6. **Vocabulary as shipped**: `tiles` — `d1` / `d2`, `dir-*` (`d2` only), `window`, `rot`, row/slide state `active` / `off` on inner elements; `picker` — `menu` (absent kind), `pill`, `slider`, `interval`, `switch`, `color`, `datetime`, `folded`, `multiple`; `text` — `markdown`, `tail-dot` / `tail-bar` / `tail-sparkle` / `tail-ring` / `tail-block` / `tail-dots`, `live`, `beat-a` / `beat-b`; `glyph` — `preset-tool` / `preset-workflow` / `preset-search` / `preset-thinking` / `preset-streaming` / `preset-document` / `preset-code` / `preset-database` / `preset-voice` / `preset-browser` / `preset-image` / `preset-inference` / `preset-memory` / `preset-done` / `preset-retry` / `preset-retry_warn` / `preset-rate_limit` / `preset-upload` / `preset-download` / `preset-cloud_sync` / `preset-save` / `preset-verify` / `preset-send` / `preset-export` / `preset-reconnect` / `preset-live` / `preset-record_mic` / `preset-record_video` / `preset-notify` / `preset-locate` / `preset-delete` / `preset-connect` / `preset-boost` / `preset-pairing` / `preset-pay` / `preset-bill` / `preset-analytics` / `preset-metrics` / `preset-write` / `preset-sort` / `preset-translate` / `preset-archive` / `preset-approve` / `preset-delivery` / `preset-deploy` / `preset-security` / `preset-biometric` / `preset-alert` / `preset-merge` / `preset-container` / `preset-key` / `preset-polish` / `preset-swipe` / `preset-maintenance`; `input` — `boxed`, `checkbox`, `multiline`, `rough-host`, `input-box`, `stepper`; `frame` — `open`, `popup`, `layer`, `panel`; `loom` keeps `case` as its base noun; `upload`, `entry`, `svg`, `path`, `addon`, `image` carry the base noun. `is-pill`, `is-checkbox`, `is-slider`, `is-live` become `pill`, `checkbox`, `slider`, `live`: `is-*` is the public trait-state namespace, and a one-component state lives in the own region. `drop` / `drop-armed` / `drop-over` / `drag-source` and `is-fade-in-and-out` stay in the trait region (generic interaction states, `trait.css` rules).

## Why Not

- **Anchor component rules on the marker** (`.--tiles-- { … }`): turns `trait.css` into an appendage of the component library instead of a framework-free trait sheet; a page without fluxen could not reuse the rules, and component look would still live in `trait.css`.
- **Wrap semantic tokens in underscores** (`_d2_`, the earlier draft): one underscore pair per token to carry what one region separator says once, and a near-word token (`_cols_` against `col`) is still read by name.
- **Native CSS mixins** (`@mixin` / `@apply`) to avoid emitting trait classes: no such feature exists in CSS (nesting and `:is()` / `@scope` combine selectors, custom properties carry values only), and a preprocessor would add a build step to sheets that ship as plain files. Framework-free composition happens in the DOM: the renderer emits the trait class next to the own words, and `component.css` writes only what no trait covers.
- **Keep `cols`**: the region already separates it from `col`, but `d1` / `d2` also says the dimension is what the word names.

## Consequences

- Every component root class string becomes `--<wire>-- <own> _ <traits> __ <external>`; `class.rs` unit tests and ADR 0091's measured examples are rewritten to the three-region shape.
- Component rules leave `trait.css` for `component.css`; `tests/tokens.rs` applies the same literal checks to both sheets.
- Docs naming classes (`llms.txt` / `llms.zh-CN.md`, READMEs, `docs/why-not-tailwind`) updated: the public vocabulary is the trait region; own words belong to the component.

## Measured (Chromium probe, stage :3102, trunk release dist)

    --frame-- frame root _ flex col __ box gap-md
    --text-- text t1 markdown tail-dot _ col __
    --tiles-- tiles d1 _ flex col wrap __ gap
    --tiles-- tiles d2 dir-col _ grid wrap __
    --picker-- picker menu _ flex col __
    --picker-- picker pill _ flex col __
    --picker-- picker slider _ flex __
    --picker-- picker interval _ __
    --picker-- picker switch rough-host _ __
    --picker-- picker datetime _ flex col __
    --input-- input rough-host checkbox _ / multiline / boxed / bare rough-host

`getComputedStyle` on the `d2` tiles: `display: grid`, `grid-template-columns: 120px` (the 6rem
track from `fields[].width`); its rows `display: grid`, `grid-template-columns: subgrid`; the `d1`
tiles `display: flex`, `flex-direction: column`. The component rules moved to `component.css` are
therefore live (grid wiring and all), not orphaned in trait.css.
