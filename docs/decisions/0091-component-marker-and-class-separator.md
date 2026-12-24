# 0091 — Component marker and the external-class separator

Status: **Accepted** (2026-12-24, implemented); **revised by ADR 0093** — the region before `__` is split by `_` into the component's own words and the shared traits (`--<wire>-- own _ traits __ external`), so the class strings measured here show the 0091 state. Verified: `cargo test --workspace` green; Chromium probe:
frame `class="--frame-- frame f1 flex col __ fclass"`, picker
`class="--picker-- picker flex col __ pclass"`, text
`class="--text-- text t1 markdown col __ tclass"`, input root span `class="--input-- rough-host"`,
boxed input `class="input is-shadow flex input-box __ boxclass"`, input hole
`class="input-inner __ holeclass"`, picker row hole
`class="--text-- text alpha markdown col __ flex as-stretch holeclass"`.

## Context

Component roots assembled their class strings ad hoc: base classes, then `attrs.class` (consumer
classes), then sometimes more component classes (`col`, `markdown`, `tail`, a reactive `open` /
`drop-over` / `is-fade-in-and-out`). There was no way to tell where the component's own classes ended
and consumer classes began — a consumer class sat between component classes, and no class attribute
named which component the element belonged to. Some roots ignored `attrs.class` entirely
(`picker` slider/ladder/switch, `image`; drawer `frame`), and some consumer classes land on an inner
element rather than the root (`input`'s editable control or boxed field box; a row template's hole
class on the row root).

## Decision

1. **`--<wire-name>--` is the component marker and the first class token on every component root.**
   The name is the lowercase Accrete wire kind (`--frame--`, `--tiles--`, `--tree--`, `--entry--`,
   `--loom--`, `--text--`, `--button--`, `--link--`, `--image--`, `--input--`, `--upload--`,
   `--picker--`, `--svg--`, `--path--`, `--addon--`). Picker kinds (`color`, `datetime`, slider,
   ladder, switch, pill) keep `--picker--` because the wire node is `picker`; `loom` keeps its wire
   name even though its legacy base class is `case`. The marker only names the component; it does
   not delimit anything. Only Accrete component roots carry it — internal helper elements and inner
   controls do not.
2. **`__` is the separator token between component-generated classes and external classes.** It
   carries no name. The order on any element that accepts external classes is:
   `[--marker--] <internal classes> __ <external classes>`.
   The marker is present only on a component root; an inner element that accepts external classes
   (a hole's control, a boxed input's `.input-box`) has `internal __ external` with no marker.
   The separator is emitted even when the external list is currently empty, so the extension point
   is visible and stable.
3. **External classes come from** `attrs.class`, an `addon`'s free-form `attrs.class`, a row
   template's hole node `attrs.class` (applied to the row root's external side), and an `input`
   template's hole node `attrs.class` (applied to the editable control / stepper's external side).
   Internal classes are all component classes, including reactive ones (`open`, `drop-armed`,
   `drop-over`, `is-fade-in-and-out`) and `text`'s `markdown`/`tail`; they sit before `__`.
4. **Class-list construction goes through shared helpers** (`ui_core/src/class.rs`:
   `component_class`, `root_class`, `inner_class`, `external_classes`, `common_internal`). The
   `gen_dispatch!` macro cannot append to a component's DOM class after the component builds its
   view, so the marker is produced by these helpers at the point each root is built, not injected
   by the dispatch macro.
5. **Gaps closed so every component root has the convention:** `picker` slider/ladder/switch now
   consume `attrs.class` on their root; `image` consumes `ImageAttr.class` on its root; a drawer
   `frame` consumes `frame.attrs.class`; `addon` merges its attrs-bag `class` after `--addon-- __`
   instead of overwriting the attribute; `input` keeps `--input--` on its `rough-host` root with the
   editable control / `.input-box` carrying their own `__` plus the classes that land there.

## Why Not

- **Marker at the end of the component's classes only** (`classes --frame-- user`): the marker is
  visually buried among layout classes and cannot be used as a "what component is this" hook; with
  the marker first and `__` as the boundary, both facts are visible at the start of the attribute.
- **Reuse `--` as the separator**: `--` is already the marker's own delimiter (`--frame--`) and is
  CSS custom-property syntax; a bare `--` token reads as part of the marker language. `__` is a
  distinct token and a valid class selector without complex escaping.
- **Let the dispatch macro wrap every component in a marked element**: that adds a wrapper DOM node
  to every component, breaking layout (flex parent selecting direct children) and DOM identity;
  the marker belongs on the real root.
- **Move all external classes to the component root**: for `input`, consumer classes historically
  skin the editable control / box; moving them would change styling semantics. Instead the inner
  element gets the same `__` boundary without a marker.

## Consequences

- Root class strings change order and gain tokens (`--frame-- … __ …`); the existing base classes
  are unchanged, so existing CSS selectors continue to match. Consumers can select a component by
  marker or read the boundary from the DOM (`class` split at `__`).
- Every component root now accepts its `attrs.class`; the previously ignored kinds (`picker`
  slider/ladder/switch, `image`, drawer) gain consumer class support.
- `class.rs` becomes the one place defining the convention; new components use
  `component_class("<wire-name>", internal, &external_classes(&node))`.
- Tests that compare whole class strings must use the new order; the marker/separator logic has
  unit tests in `class.rs` and the browser probe above.
