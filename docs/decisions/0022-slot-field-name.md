# 0022 — The slot field is named `slot` on the wire; `event` is only for event names

Status: **Accepted** (2026-10-29, implemented after the user's ruling).
Date: 2026-10-29
Repo: fluxen

## Background

Among `content`'s five actions, the **address** inside the tree had always been called `event`:

- `Influx.event` (`create` / `set`) — the data slot name; `create` always writes `""`
- `AppendOp.event`, `RemoveOp.event` — the list slot name
- `PatchOp.event` — the layout root, some row, or a data slot (`""` = root)
- `InjectOp.slot` was the exception: it had been `slot` all along, with a separate optional `event` that was "the name of the local event being simulated"

The same word meant something else on the uplink side: the uplink envelope of the time also carried `event` (the event name), and a control's `bind.<key>` then carried
`{kind: event, event: "row.remove"}`. So both halves of one frame used `event`, with opposite meanings: downlink it was an address,
uplink it was a name. The user's words on 2026-10-29 were "so the names don't collide when the backend handles it — too confusing" — the handler reads
`frame["event"]` (the uplink event) on one side and writes `{"action": "set", "event": "summary"}` (the downlink slot) on the other, meeting the same word
and having to switch mental gears.

## Decision

**The address inside the tree is called `slot`; `event` appears only on events.**

1. `Influx<T> { slot, data }`: `set` writes a named data slot; `create` uses `slot: ""` to point at the layout root — the same
   convention as `patch`'s root (`slot: ""` = root), so there are no longer two.
2. `AppendOp<T> { slot, position, data }`, `RemoveOp { slot, id }`, `PatchOp { slot, id?, path, op, value }`.
3. `InjectOp { slot, event?, id?, data }` **unchanged at the time**: its `slot` was a `vals` table channel and `event` was the simulated
   event name (same shape as `Outflow`, ADR 0011). (`inject` has since been withdrawn by ADR 0038, so this item is only a record of the time:
   it is the counter-example to "one word, one meaning" — it was never mixed up.)
4. A breaking change, with no alias: `"event": "<slot name>"` in an old frame no longer decodes (`content`'s ops do not deny unknown fields,
   so the old key is ignored and the missing slot name means a missing `slot` → decode failure). Producers (stage's YAML, reflux's
   `wire.py` and SDKs, prism) must switch in the same batch.
5. `RenderEvent` and the like **do not change** — they are DOM and backend event names; the uplink envelope has no `event` field today (ADR 0023 §5).

## Cost

- The rename touches every example YAML (the top-level `event:` in 31 of 35 files) and the frame layer of both SDKs; it is a mechanical but
  wide breaking change. The semantics of `append` / `patch` are untouched — only the field name of the address.
- An old producer gets no "friendly message" — it gets a decode failure (`missing field \`slot\``). This differs from ADR 0021
  decision 6 (there the old shape was rejected by name, because the frame's **level** changed and could be recognised at a glance); a rename at the same level cannot be
  recognised, so it is written only in the docs and the ADR, and no runtime compatibility layer is built.

## Why Not

- **Keep `event` and explain in the docs that "a downlink event is a slot and an uplink event is a name"**: that was the state of the day, and the very point the user judged
  "too confusing". Documentation cannot fix one word with two meanings.
- **Rename it to `name` / `key` / `address`**: `name` is just as ambiguous next to `tmpl` (template name) and `id` (row identity); `key` collides with
  `source`/`sink`'s key; `address` is too long and does not say "what things have an address". `slot` is what the word already means in this repo
  (`ctx.slot_for_data`, reflux's "slot", DESIGN's "root tree and three tables"), so the rename converges rather than invents.
- **Give `create` a separate variant that carries no address**: `slot: ""` is already the uniform way to write the root (`patch` has used it all along), and one more
  variant would only be one more rule to learn.