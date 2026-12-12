# 0064 — A loom reads an object slot

Status: **Accepted** (2026-12-12).

## Context

A `loom` holds a group of fields, packs them into one object and sends it (ADR 0032). Until now the only thing that could put a value into a field was a person typing: each field's `source.default` decided what it showed at mount, and nothing afterwards could change it from outside. That made two ordinary wishes impossible — open a form pre-filled with record `n`, and drive a form's values from data that changes while it is on screen (`draft`, `filter`, a selection) — and left "put the record into the slot" with no consumer.

The question this ADR answers: what does it mean for a loom to read a `source`?

## The decision

1. **`loom.source` is an object slot** (`{slot: "draft"}`), not a subtree address. The value read from it is a JSON object; the loom distributes it over its fields and its nested looms, by `tag`.

2. **Distribution is one rule at every level** (ADR 0032 §4 already fixed what a key is):

    a field takes `object[field.tag]`
    a nested loom takes `object[loom.tag]` and distributes that sub-object the same way

   A field whose key is absent keeps what it has. A nested loom that declares its own `source` reads that address instead of the enclosing object — the nearest declaration wins, and nothing is both read and ignored by accident.

3. **Precedence**: a value from the slot wins over the field's `source.default`; the default wins over the kind's zero (`null` for a number field, `false` for a switch, `""` otherwise — ADR 0032 §3). So declaring `source` makes the object the source of truth for the fields it names, and `source.default` becomes what they show before the slot is first written — or instead of it, when the slot never is. That is also the convenient way to write a form's initial values: put the record in the slot, write no defaults.

4. **Values, never structure.** `children` stay the static shape they are; a slot cannot add, remove or re-parent a field or a nested loom. This is the boundary against `frame`: a frame's source replaces *content*, a loom's source fills *values*. A page that needs its fields to change with data that also changes shape writes a new frame, not a new object.

5. **The renderer never writes back.** The slot is read; the only exit from a loom stays `sink` + `attrs.submit`. A form that echoes every keystroke into the slot it reads from would be a feedback loop with no defined ordering.

6. **Timing.** The distribution runs when the loom mounts (so a slot already written at page draw shows up) and whenever the slot is written afterwards. A write overrides whatever is currently in the named fields, including text someone is in the middle of typing — that is what "the form's data moves" means; a page that wants to be careful writes the slot between edits.

7. **No source, no cost.** With no `source` declared anywhere above it, no effect is created and no signal is subscribed: the fields behave exactly as they did, and a test or a page that never used the feature pays nothing.

8. **Reset is unchanged.** `attrs.reset` (ADR 0032 §4) returns fields to their declared `source.default`, not to the slot's last value; the slot re-applies on its next write. Reset is about what this form does after sending, not about where its values came from.

## Consequences

- "Prefill a form" no longer needs a second mechanism: it is one slot write, and the same slot keeps the form live.
- A loom's `source.default` reads as "what this field shows when nothing has been written", which is precisely the distinction the field needs; the two ways of setting a value meet at one precedence rule.
- A nested loom's values can be set from the enclosing object, so a record with sub-structures (a person with several addresses) needs no per-field addressing syntax — the tags already describe the shape.
- The slot is not a two-way binding: reading a form's edited values out of the slot does not work, and that is deliberate. Uplink is `sink`; the slot is a downlink.
- A slot write during typing overrides the field. For a search box driven by a filter, that is the point; for a text area, a page should write the slot at moments it can name.

## The alternatives, explicitly not done

- **A `mode` (`replace` / `append`) on the loom, like `tiles`**: those modes are about a *list* of items. A loom's object is a map; merging a map is per-key and has no order to append in, so a mode would be a word without a second value.
- **Let the source carry a subtree** (the loom re-rendering its children from the slot): that is `frame`. Two containers that both rebuild structure from a slot would be the "two components that differ by a prediction" mistake ADR 0027 removed.
- **Make the slot two-way** (typing writes the slot, the slot updates the fields): a loop with no ordering story, and it would move the write direction out of `sink`, which is the one place ADR 0039 keeps it.
- **A separate `prefill` / `initial` field**: it would do what `source.default` already does, and a prefill that only applies once is the same thing with a hidden flag.