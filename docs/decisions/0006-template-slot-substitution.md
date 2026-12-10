# 0006 — `template` becomes pure slot substitution

Status: **Accepted** (**the definition side is superseded by ADR 0037**, 2026-11-19: the template body is no longer a JSON text with
`{{key}}` holes but a node tree; a slot went from text interpolation to whole-value substitution `"$name"`. What follows records
the reasoning of the time and the trade-offs outside the wire)

## Background

minijinja came in before ADR 0005, deliberately without prejudging the question at the time (0005, line 98:
"a separate ADR (0006)". Current state: an `Accrete::template { name, data }` node is, before
create/set/append land, rendered through `Accrete::expand` — the template body is Jinja
text, `data` is the render context, the product is Accrete JSON.

Re-examined after ADR 0005, the two kinds of work template carried had already split:

1. **A local change to a component already finished** (token-stream splicing, field-level edits) — replaced by
   Patch's JSON Pointer paths; a template is no longer a necessary means of addressing.
2. **Structural reuse** (one skeleton + different data each time) — still needed, but what is really
   used is only Jinja's `{{ var }}` interpolation; control flow (`{% for %}` /
   `{% if %}`) is used by one example, 01.segment, and that little logic could just as well be done on the producer
   side while assembling the payload.

Carrying a 2.19 dependency chain (accrete's `template`
feature, ui_leptos, stage's feature-combination pitfalls, wasm size) for a template language nobody uses does not pay.

## Decision

**Remove minijinja. template shrinks to pure slot substitution; the wire shape does not change.**

### 1. What does not change (zero change on the wire)

- Registration: `Content::Tmpl { name, data: String }` (`action: tmpl`) —
  `data` was a string already, so the slot text fits.
- Application: `Accrete::template { name, data: Map<String, Value> }` —
  names the template and the data, the same shape as the existing node.
- The KDL/YAML carriers, schema export, and classify/ops derive all stay as they are.

### 2. Substitution semantics (all of what expand newly does)

- The template body = **Accrete JSON text with `{{key}}` slots** (not strict JSON;
  it only is once substitution is done).
- Dispatch by value type:
  - **String value → injected as text, verbatim** (interpolation semantics; the slot sits inside a JSON string,
    the same as Jinja `{{ x }}` — the shape of the existing `00.chat_layout` example). A value containing quotes
    breaks the JSON: the producer's obligation, the substitution layer does not escape.
  - **Any other JSON value (object/array/number/boolean) → compact serialization** injected; the slot takes
    a whole JSON node position (splicing a subtree or an array fragment — the shape of `01.segment` after the change).
- After substitution, `serde_json::from_str::<Accrete>`; on success the node is replaced,
  on failure **the node is left as it was**.
- Not supported: `{% %}` control flow, filters, default-value syntax, `{{ a.b }}` path lookup
  (the value is already complete JSON; there is no need).

### 3. Error policy (fixing an existing defect)

Today `expand` swallows a render failure silently with `Err(_) => {}`. The new implementation: an unregistered template
name, or a parse failure after substitution — `tracing::warn` + the node keeps its `template` original form (the
renderer's existing fallback display for an unknown variant). Aligned with the ev channel's fail-loud convention. The warn is emitted on
the ui_leptos calling side (accrete keeps zero logging dependencies; `expand` returns a result for the caller to
decide on).

### 4. Removing the feature gate

The `template` cargo feature existed to isolate the cost of the minijinja dependency. The replacement implementation
has zero dependencies, so the gate has no reason to exist: the `Accrete::template` variant is always on. Deleted along with it:
accrete's self-dev-dependency feature combination, stage's `template` feature list entry and the matching Pitfall (stage had to
carry template or KDL rejected template nodes — with it always on, that disappears by itself).

### 5. Example migration

- `01.segment.tmpl.yaml`: the logic that built the `children` array with `{% for %}` moves upstream
  — the body becomes `{"type":"frame","children":{{kids}},...}`, the registration frame is rewritten, and
  `01.segment.render.yaml`'s `data` carries the complete `kids` array from the producer.
- `00.chat_layout.yaml` / `12.placeholder.yaml`: `{{var}}` interpolation has the same shape,
  zero change.

## Consequences

- Dependencies removed: minijinja from the root Cargo.toml, from accrete (two places), from ui_leptos;
  `crates/accrete/src/template.rs` rewritten as ~40 lines of pure std + serde_json.
- `ui_leptos`'s `static TMPL: RwLock<Environment>` becomes
  `RwLock<HashMap<String, String>>`.
- The main package's wasm size drops (how far minijinja stays out of the wasm side is not measured; the direction is
  certain).
- Narrowing the template language surface is deliberate: fluxen's philosophy is a closed vocabulary + assembly on the producer
  side, and a template engine's control flow runs against that principle. If loop reuse is ever genuinely needed, the right answer is `tiles`
  + a data slot (an existing mechanism), not grammar added back to templates.
- `stage schema` is unaffected (with the template variant always on the schema is if anything more stable: it no
  longer varies with the feature combination).