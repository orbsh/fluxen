# 0060 — Addon updates are a normal list slot of deltas

Status: **Accepted** (2026-12-09).

## Context

ADR 0059 collected the Addon's data entrance into the `data` slot, but the host implementation still re-encoded the complete payload on every change to that slot and called the module's `update(cid, full)`
(`components/addon.rs`). With growing data that is O(current total) repeated transmission: one full state at init, then every appended row carrying all the rows already sent once more.
User ruling (2026-12-09): a runtime update may only be a delta; retransmitting "full + new data" is forbidden; init plus update, fine-grained operations.

Typewriter text may still use `patch`: it sends only the new characters, is a delta on the wire, and the payload is small. That exception does not extend to an Addon's structured data.

## The decision

### 1. `data` is init only

The `Addon.data` slot supplies one complete payload before mount only; the host uses it in `mount(el, data, host, options)` to establish the module's state.
After mount the slot is no longer watched for a full `update`.

### 2. `updates` is an ordinary list slot

```rust
Addon {
    data: Option<Source>,       // init, the complete payload
    updates: Option<Source>,    // deltas, an ordinary list slot
    sink: Option<Sink>,         // the uplink dest
}
```

| `updates` has no reserved name and opens no new table; it is an ordinary `Source` whose slot name the layout/producer picks freely, e.g. `chart_updates`.
Choosing a list slot rather than a data slot is because `append` keeps every update; a data slot's `set` is last-write-wins, so consecutive deltas would drop the ones in between.

**The slot's table is not a parameter**: `data` always reads a data slot, `updates` always reads a list slot; the field itself decides. Ordinary components work the same way — `text` reads a data slot, `tiles` reads a list slot, and `Source` on the wire has no `kind` field. Which table a slot lives in is decided jointly by the writing operation and the component that reads it; declaring it a second time on the component only produces two sources of truth. A module that needs "keep only the latest" uses a data slot; a module that consumes item by item in order uses a list slot.

Each update is one row, and row identity still comes from `data.id` by the ordinary list-slot rule:

```yaml
- action: append
  slot: chart_updates
  data:
    type: frame
    id: trend-09-18
    source:
      default:
        data:
          - {day: 09-18, avg: 4.12, dept: R&D}
```

A row's `payload` is the delta that module understands; the core neither interprets nor merges it. The Addon host passes only the not-yet-consumed new rows to the module, by cursor, and replays no old row.

### 3. The module gains one `apply`

```js
mount(el, data, host, options) -> ctx   // the complete initial state, once
apply(ctx, delta)                       // once per updates row, receives only the change
resize(ctx, w, h)
unmount(ctx)
```

- `apply` is an optional export: a module that does not support deltas simply does not declare `updates`; with `updates` declared but no `apply`, the host warns and drops the update, never falling back to a full `update`.
- `update` stays in the module contract for old modules' sake, but the host no longer uses it to re-push the `data` slot in full; new modules should implement `apply`.
- The host does no diff and re-encodes no old state; the delta's shape is defined by the module (g2chart currently accepts `{data: [row, ...]}` and appends).

### 4. Not done

- No second `data` table, and no `vals` table introduced.
- `updates` is not made a special operation name or a reserved slot name; it stays an ordinary slot + `append`.
- The host is not made to guess the delta's meaning; the module's `apply` is the only place that interprets it.
- No forced migration for typewriter text: token-level `patch` is already a delta; the status quo stands.

## Consequences

- Initial data goes through `data`, what follows through `updates`; a producer no longer resends history on every append.
- `updates` is a list slot, so a row must have an `id`; deleting or rebuilding the whole update stream should switch slots or clear explicitly, not rely on overwriting.
- g2chart gains `apply`, appending rows to `{data: [...]}` only and redrawing; it does not receive the full history through `update`.
- An old module implementing only `update` behaves as before when there is no `updates`; `apply` must be added before declaring `updates`.