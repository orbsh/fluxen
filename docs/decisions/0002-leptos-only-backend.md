# 0002 — Leptos is the only render backend; Dioxus is removed

Status: **Accepted** (2026-09-25).

## Background

fluxen was split out of fluxora carrying two render backends at once: `ui_dixous` (Dioxus) and
`ui_leptos` (Leptos), chosen by feature through the `fluxen` facade. The two shared one data
model: the Accrete DSL (closed type enum + Bind system), streaming merge
(Replace/Concat/Delete), the CBOR/JSON codec, the `Transport` trait.

What triggered the removal was one build failure: in a workspace-wide build the Dioxus feature
pulls `dioxus_signals` (which carries `generational_box::UnsyncStorage`, a RefCell
implementation, not `Sync`) into `accrete`, while Leptos's `RwSignal` requires the slot value to
be `Send + Sync`. The two cannot both hold at that intersection, to the letter, and `ui_leptos`
reported 18 errors. Built alone each passed; built together they always broke — the two backends
were not self-consistent even at the feature level.

## Decision

Delete `ui_dixous` / `ui_dixous_macro`; Leptos is the only render backend. Clear every Dioxus
trace out of the accrete DSL in the same pass: `feature = "dioxus"`, `derive(Props)`, and the
`Signal<Value>` field embedded in the form layer of the day (today a field is a node with a
`tag`, packed by `loom`, ADR 0032).

## Reasoning

1. This project's render mode is fully dynamic and data-driven: there is no compile-time UI
   tree, `gen_dispatch!` expands Accrete's plain data into a view at run time, and the structure
   itself is the data of the downlink frame. In that mode the framework is used for three
   things only — signals, closures re-run on subscription, event handlers. Dioxus's relative
   advantages (component model, rsx templates, VNode diff) take no part at all: the component
   tree is built afresh from data every time, so diff gains approach zero, while fine-grained
   subscription (Leptos) lines up naturally with streaming merge semantics (one token's Concat
   re-runs only the text node it touched).
2. `accrete` carrying `Option<Signal<Value>>` (a Dioxus runtime handle) is a layering
   violation: the shared DSL is polluted by a render framework's runtime type. This is not a
   porting blemish but a structural one — it is also the root of the build conflict in 1. With
   it removed, accrete is plain data again, and the form signal travels down the render clone
   chain through `Ctx` (a mechanism internal to the view layer).
3. The two backends had no consumer: the far side (stage mirror / a future Prism / an Aura
   realm) sends Accrete operations only and does not know the render framework. "A swappable
   backend" was never exercised, while the maintenance cost was charged double (two widget
   sets, two hook sets, a feature matrix).

## Why Not

- Why not "fix" the two backends into coexistence (e.g. split accrete into a framework-free
  plain-data core plus a framework binding layer)? — That adds a crate boundary and a type
  conversion for an optional axis nobody ever exercised, which violates Occam; and see
  Reasoning 1: even if coexistence held, Dioxus would have no structural gain left to preserve
  in this mode.
- Why not keep Dioxus and drop Leptos? — Leptos signals require `Send + Sync`, the very same
  criterion as "the shared DSL must not carry non-thread-safe handles", and it forces the
  correct layering out of the types; Dioxus's `Signal` (UnsyncStorage) permits pollution and in
  fact produced it. Fine-grained updates fitting streaming render (Reasoning 1) likewise favour
  Leptos one way.
- What is the facade crate kept for? — With a single backend the facade is nearly an empty
  shell; it stays for now as an assembly alias and a future wasm entry aggregation point. If it
  keeps having no content, deleting it is the fallback.

## Consequences

- The workspace-wide build is green again; `cargo test --workspace` and the wasm target build
  both pass (verified 2026-09-25).
- Forms no longer have a signal-carrying variant: a field is a node with a `tag`, and its
  ownership travels down the `Ctx.form` clone chain (see the ui_leptos hooks/ctx
  implementation).
- ADR 0001's statement that "`transport-ws` is the default dependency of both UI crates" is out
  of date from here on; the historical text is kept unedited and this record governs.
- If a second backend is ever really wanted, the precondition is that its render model fits the
  same "no compile-time structure" constraint and no longer asks the DSL to carry runtime
  handles — review it again by this ADR's criterion.