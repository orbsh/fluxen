# 0011 — Remote Vars injection: a controlled write into the `vals` table

Status: **Withdrawn** (2026-11-24). The deletion order under ADR 0031 §2 was carried out by ADR 0038: `inject`, `InjectOp`, the consuming arm, the same-value guard, the unit tests and `examples/yaml/00.inject.yaml` are all deleted; there is no longer a remote gate that writes page values, and page-level options are carried by a separate `config` namespace instead. The original acceptance record is kept below.
Date: 2026-10-02
Repo: fluxen

## Background

Since ADR 0008 split it out, the `vals` table (bare Value slots) has had exactly one writer: the Local branch of `Ctx::emit` inside the browser (ctx.rs). The `layout` root tree and the `data` / `list` tables both have remote write entries (create / set / append / remove / patch, addressed by where they land); `vals` has none.

Two real needs forced it out:

- Forcing view state: an important message has been sent in a chat application and the user should see it at once — the producer switches to the channel the user is in (the `page` slot). In essence this is "synthesizing an interaction in the user's name", and the user has explicitly ruled that this pattern is not encouraged.
- Page-state snapshot/restore: a val slot holds page-internal state (current page, filters and so on), and exporting then feeding it back is the necessary half of "save and restore the whole page" (the other half is renderer-private DOM state, such as container scroll).

ADR 0008 §5 listed "two-way sync" as a separate later unit, on the grounds that it "needs an origin flag or a same-value short circuit to stop a write-read loop". This ADR finishes that road without introducing an origin flag: the write-read loop is blocked head-on by the same-value short circuit.

## Decision

### 1. A new Content variant, Inject (wire `action: inject`)

```rust
pub struct InjectOp {
    pub slot: String,                 // `vals` table key (= channel name)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,        // event name of the wrapper object; default = slot
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub data: Value,                  // payload (bare JSON)
}
```

- The payload is ADR 0010's `Outflow {event, id?, data}` (content/src/lib.rs:52) laid onto the op field by field, with no `value` wrapper: `slot` picks the key, and the other three fields are the wrapper object's fields. A subscriber (`kind: local, slot, path`) sees exactly the shape the browser writes when it emits — "who wrote this switch" is indistinguishable on the subscriber side, and that is the property wanted.
- `event` defaults to the slot name, matching local landing (today it is written as `sink` with `scope: local`, where `dest` is the slot name; the slot is the channel).
- The variant is not generic: the other `Content<T>` variants carry T, while the currency of the `vals` table is a bare `serde_json::Value` (ADR 0008: event data is not a display form), so `InjectOp.data` is a `Value`, not T. The difference between the two tables lands in the type for the first time.
- No new table, no new addressing syntax, no new switch: one operation, one branch in dispatch, writing through `slot_for_value(slot)` (ctx.rs:196).

### 2. Write semantics: whole-value overwrite + same-value short circuit

- A write is always whole-value (as with emit): the payload is the slot's new value, with no pointer-level increment — that is the `data` table's semantics.
- Same-value short circuit: when the slot's current value equals the incoming one, the write is skipped (no set, no notification). This is the head-on solution to the write-read loop — when the producer echoes a value back, the loop ends at the first hop. Consistent with ADR 0008 §4, "a value slot is level-semantics" (two writes of the same value leave the subscriber seeing no change); the difference is that this time not even a notification is sent.

### 3. Observability (a pattern that is not encouraged must show itself)

- Every inject logs one line (slot name + value): a state change must be traceable.
- The operation name `inject` carries its own cost signal: in the frame stream and in the stage console it is obvious at a glance that "this is a forced injection", with no flag, switch or permission bit — choosing the right word beats adding a constraint.
- Documentation stance: the normal writer of vals is the browser; remote writes are only for restore and for forcing view state, and data display always goes through the `data` table.

### 4. Keeping the wire side in step (the standing checklist for a new operation)

- content crate: the `Content` closed vocabulary +1 variant, the only change point; `Message<T>` and decode follow automatically.
- accrete and `stage schema`: zero change — the payload is a bare Value and does not enter the Accrete vocabulary.
- The YAML/JSON carriers work automatically (`Content` is a self-consistent enum tagged internally by `action`, and stage's `parse_yaml_to_frame` needs no special case).
- An old UI that receives `action: inject` fails to decode and reports loudly (ADR 0003 fail-loud); it does not drop the frame silently.

### 5. Example and verification

- Example `examples/yaml/00.inject.yaml`: under the 00.main.yaml skeleton it sends one inject frame that switches the main layout's current page to home (nobody on the skeleton's local side writes the `page` slot, so before the injection it falls back to "signal not written = blank", and after it the home page appears).
- Unit test `crates/content/tests/inject_op.rs`: decoding with only slot+data, explicit event/id passed through, default event = slot, event/id omitted on the wire when absent, a structural payload not reshaped, and "carries no T" (`Content<u8>` can hold it too).
- Unit test `crates/ui_leptos/src/ctx.rs` (the pure function `inject_writes` behind the same-value short circuit): write to an empty slot, no write for the same value, write for a different value. The real write path needs a reactive runtime, so the decision is tested as a pure function.
- e2e (stage driving directly, headless chromium reading the DOM): after 00.main.yaml the pages are blank (the `page` slot is unwritten, matching "signal not written = blank"); after one frame of 00.inject.yaml, visible = home; resending the same-value frame changes nothing (short-circuited; the DOM cannot show "no notification", that part is covered by the unit test); an inject of a changed value `page=about` → switches to about (a textarea row, `innerText` empty, judged by the container class); an unmatched key → falls back to blank.
- Three gates: workspace build/test and wasm (`trunk build`) all pass.

## Why Not (the channel shapes that were excluded)

- Merge with data, one unified update: the two tables' currencies (Accrete display nodes / bare Value) and write semantics (pointer increment / whole-value overwrite) differ structurally, and merging leaves two roads — have the producer wrap an Accrete envelope outside (the shape is then no longer defined by the event, which is exactly what ADR 0008/0010 rejected), or loosen the `data` table to Value ("is this value a display node or a bare channel" becomes a shape ambiguity every consumer has to branch on, and a snapshot can no longer tell which values should be restored). The user's criterion of 2026-10-02 is the same: after merging there is "no way to tell an event from a view".
- Only a dedicated dump/restore pair (no general write): forcing view state is a genuine second scenario and has the same shape as restore (both pour a wrapper object into vals), so splitting it into two operations would only add a second syntax. The user's ruling was to go with a dedicated channel, but a channel is itself a cost, so it is not widened.
- A separate `forced` sub-channel (a component must opt in explicitly to accept remote writes): subscribers would then have to tell "who wrote it", and shape consistency is lost; "not encouraged" becomes a repeated per-component declaration, at a higher cost.
- Add an origin / epoch flag: the same-value short circuit already stops the common echo loop, and an alternating-value loop (A→B→A) is not something a mechanism can solve; a flag would only add a wire field and move the responsibility somewhere else.

## Explicitly not doing

- Address bar / history sync (popstate and other environment origins): still a separate unit (ADR 0008 §5).
- Remote local writes to a list slot (local append/remove): waiting for a real need; the semantics are in the same family and can be extended under the same discipline when it comes, not added in advance.
- Snapshot/restore itself (dump payload shape, the identity anchor for scroll and who reads and writes it, the criterion for restorable vs transient): the next unit, riding the same channel; this ADR only defines the channel.
- A CLI subcommand on the stage side: stage only forwards YAML → frames, and injection is the producer's business.

## Consequences

- A new operation = one branch in `dispatch_msg`, writing through `slot_for_value(slot)`; the three existing tables and the subscriber side are unchanged.
- Forced view state is from now on visible and auditable in the frame stream; data display still goes through the `data` table, and the boundary between the two tables does not blur because of this extension.
- The foundation for snapshot/restore is in place: restore = several injects (+ scroll backfill), export = one uplink payload; the latter needs the renderer to read DOM-private state and belongs to the next unit.
- Alternating-value loops are a known residual risk, handled by documentation and producer discipline rather than by a mechanism.