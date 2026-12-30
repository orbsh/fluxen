# 0117 — Slot and dest maps: one channel shape per node

- Status: accepted (implementation pending; ADR 0116's picker ask naming follows this shape)
- Date: 2026-12-30

## Context

Channel bindings are spread over `source`, `sink`, `options`, `placeholder`, `data`, `updates`, and two hidden sources (`TilesAttr.view`, `Frame.open`'s `Bound(Source)`). They are all the same kind of value (a read binding) or the same kind of write (a destination), but each field was added where the node happened to need it because `source`/`sink` were single fields, not maps. Static configuration (`kind`, `multiline`, `emit`, `accept`, ...) also sits beside channels at the top level. This record makes one channel shape for every node.

## Decisions

1. **Two maps, keyed by the component's own name for the channel.** A node carries optional `slot` and `dest` maps, omitted when empty. The map key is the semantic channel/event name (`value`, `options`, `placeholder`, `updates`, `view`, `open`, or an event name such as `pick`, `load`, `remove`), not a global slot name. The binding inside names the target: **`name`** is the slot name (read) or destination route (write); `id` stays the emitting node's identity and `tag` stays the loom field key, so neither is reused for a target.
2. **One read binding shape.** `SlotBind` (`Source` in code) carries `name`, `scope`, `path`, `default`; absent `name` means a literal `default`. Every current read channel moves into `slot`: `source` → `slot.value`; picker/tag `options` → `slot.options`; input/upload `placeholder` → `slot.placeholder`; chart/addon `data` → `slot.value` and `updates` → `slot.updates`; `TilesAttr.view` → `slot.view`; `Frame.open`'s `Bound(Source)` → `slot.open` (`Fixed`/`Toggle` become `attrs.open`). No `Source` remains inside `attrs` or another enum.
3. **One write binding shape.** `DestBind` (`Sink` in code) carries `name`, `id?`, `scope`, `merge`. The old `sink` field becomes `dest.value`; components with several events declare one `dest` entry per event name (picker's live plane is `dest.query`, `dest.load`, `dest.pick`; tree gestures are `dest.move`, `dest.delete`, `dest.check`). `op` does not live inside value data: the event is the `dest` key, and its payload is pure arguments.
4. **Static configuration folds into `attrs`.** `kind`, `multiline`, `newline`, `emit` (input/picker), `accept`, `multiple` (upload), and `open`'s Fixed/Toggle (frame) move into the component's `attrs` type. `attrs` is static declaration (its values may include data, but it holds no read/write binding). The node-specific exceptions that are neither channels nor config stay top level: `id`, `tag` (loom field key), `children`, `Frame.head`, `Tiles`/`Picker.roles`, `Stamp.name`/`data`, `Payload.value`, and the Addon's module contract (`url`, module `options` bag; its DOM placeholder `tag` is renamed `element` so `tag` has one meaning).
5. **Actions target slots; events target dest keys.** Downlink list actions keep targeting global slot names, matching the `name` inside a node's `slot` map. Uplink events use a node's `dest` key as the event name and carry arguments as data; there is no outer action with an inner `op` in the payload. Wildcard subscription (aura, reflux) is a receiver-side routing sugar over explicit `dest` keys; generated `@island` bindings keep one typed method per explicit event and need no wildcard.
6. **Breaking migration, no aliases.** The wire changes (positional fields differ, Source/Sink target keys become `name`, maps replace single fields), so `content::PROTOCOL_VERSION` bumps, the decoder wasm and schema/SDK regenerate, and examples/llms/ADR 0115/0116 are rewritten to the final shape. Old field names are removed rather than kept as aliases; accrete's node structs shrink to the shared `slot`/`dest` map fields plus the exceptions above.
7. **Pending tasks are expressed on this base.** The shaped-loom `removable` × click becomes a `dest` event (its key settled when the click protocol is decided); picker live options use `slot.options` + `dest.query`/`load`/`pick` + path/token fills (ADR 0116); picker tree menus and chips use the same maps and node channels.

## Consequences

- Every node's wire definition becomes `id?`, `tag?`, `attrs?`, `children?`, `slot?`, `dest?` plus its recorded structural/data exceptions — fewer top-level names to learn, and a channel's role is readable from its map key.
- Renderer and host code read channels by map key instead of per-kind fields; channel validation becomes uniform (a frame naming an undeclared channel key is refused at load as before).
- Cost is one large migration: all 19 node types, renderer call sites, stage checks, examples, llms, reflux SDK and reSKILL emitters move together; tests and browser e2e verify the final shape.
