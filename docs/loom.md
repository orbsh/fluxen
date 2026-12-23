# Loom: fields, one exit, one object

A loom is the unit of behaviour around a group of fields. It gathers the fields it claims, names them
by their `tag`, packs their values into one object, and owns the exit — when the object leaves, where
it goes, what the fields become afterwards, and how many sends remain (ADR 0032). A field has no exit
of its own: no sink, no Enter-to-send, no clearing. That single rule is what makes a control with
several behaviours a set of looms instead of a component with mode flags.

The field kinds and their controls are mapped in [forms](forms.md). This document is the loom
mechanism itself: the field walk, trigger resolution, packing, reset, counts, prefilling, nesting,
and how buttons and input templates sit inside the loom tree.

## 1. The node

```yaml
- type: loom
  id: subscribe
  tag: group              # read only when this loom sits inside another loom
  sink: {dest: account.subscribe}
  source: {slot: draft}   # value-plane object slot, optional
  attrs:
    submit: [enter, button]
    reset: clear
    sends: 3
    flatten: true
  children: [...]
```

- `sink` is where a packed object goes. `sink.dest` names a remote uplink; a `scope: local` sink writes the page's `vals` table (with an optional `path`). Without a `sink` the loom is a grouping and never sends.
- `attrs.submit` is the set of triggers: `enter`, `button`, `change`. Absent means `[enter]`; a bare string is accepted for the one-mode case; modes combine.
- `attrs.reset` is `keep` (absent), `clear` or `default` — what the packed fields become after a send.
- `attrs.sends` is a count, not a rate limit: absent or `-1` is unlimited, `0` is locked from the start, and every send that actually leaves takes one off.
- `attrs.flatten` pulls the keys of direct child looms into this loom's own scope (ADR 0072).
- `id` is this submission's identity — the `id` an outgoing frame carries so a producer can match the answer. It is never a field key.
- `tag` is the key this loom contributes to an enclosing loom when nested. On a top-level loom `tag` is not read.
- `source` fills the loom's fields from a value-plane object slot; it carries values, never structure.

## 2. Fields opt in by `tag`

The fields are `input`, `picker` and `upload`. A field carries `tag` to become part of its enclosing loom: the tag is the key it packs under. A field without a tag is display-only (or local editable state with no uplink): it is not in the packed object, and Enter on it has no exit. Fields have no `sink`.

A field owns what is about the value itself: `source` (what it shows), `kind` (element and parse, and the empty value that shape names), `emit` (how often a keystroke reaches the loom), `placeholder`, and — for `input` — `children` (the in-box layout template, ADR 0082). Layout and value are separate questions; `children` never enters packing or `reset`.

The empty values `clear` writes follow the field kind: number → `null`, bool → `false`, upload → `null` (or `[]` with `multiple`), multiple picker → `[]`, everything else → `""`.

## 3. What a loom gathers: the field walk

`collect_scope` walks the loom's children in order. Its rules are part of the wire contract, not a
detail of one widget:

- A field node with a non-empty `tag` contributes one field under that tag.
- A field node is a **stop** for the walk. `collect_scope` does not descend into an `input`'s `children`. The input template is layout, not scope: a tagged field inside `children` is not collected, and a nested loom inside `children` contributes no key to the outer loom's object. That nested loom still renders and is still its own sender when it has a sink.
- Without `flatten`, a direct child loom adds one field named by its `tag`, whose value is that child's own packed object. A child loom with no `tag` contributes nothing: it renders, and the parent neither packs it nor descends into it.
- With `attrs.flatten: true`, the parent instead descends into its direct child looms and pulls their scope keys into its own scope. Only one level: a deeper loom stays one key under the child's scope unless that child also sets `flatten: true`. A pulled child adopts the parent's field entries — the same signals hold the values — so typing, `reset` and `source` distribution travel one path. A pulled child that declares its own `source` keeps reading its own address and its keys are skipped by the parent's distribution.
- A flattened scope is one key space: a duplicate key (two pulled fields, a pulled field against an own field, or a pulled key against a nested loom's tag) is refused at load; the renderer also logs `loom flatten: duplicate key …` if such a frame arrives without the load check and keeps the first key.
- Other containers (`frame`, `panel`, `case`, etc.) recurse through their children. `id` and `dest` are never keys; only `tag` names a field or a nested group.

So `loom(submit: [enter, button]) > loom(submit: [change], tag: mention) > input(tag: q) + picker(tag: pick)` packs `{mention: {q: "…", pick: …}}`. With `flatten: true` on the outer loom it packs `{q: "…", pick: …}`, while the inner loom keeps its own `change` exit.

## 4. Triggers: nearest declaring loom wins

A trigger walks up the `Ctx.loom` parent chain — from the field's or button's own loom, through
`parent` links — and stops at the **nearest enclosing loom that declares that mode**. One interaction
is therefore one send: a nested loom cannot make its parent send again, and a parent's mode cannot
steal an inner exit. The lookup walks the loom tree, not the Accrete child tree, though `ctx.loom` is
passed down as a node renders its children.

**Enter (`enter`)** is the default mode. On a tagged `input` or `textarea`, Enter resolves `enter`
from the field's own loom upward. A multiline field submits on Enter and inserts a newline on
Shift+Enter; a single-line field has no newline behaviour. An untagged field has no exit, so Enter
does nothing.

**A button (`button`)** finds the nearest enclosing loom whose `submit` set includes `button` when
the button renders. Outside such a loom a `button` node renders nothing — a press there would have
nowhere to send. A press calls that loom's submit: the packed object is the loom's, and the Outflow
`id` is the loom's `id`; the button's own `id`, when present, is node identity, not request identity.

A button's **placement inside `input.children` does not change which loom owns it**. The template
children are rendered with the same `Ctx`, so the button sees the same `ctx.loom` chain as a sibling
outside the input box: moving it into the box is a layout change, not a scope change. The corollary
is that a second action in the same box needs its own exit — wrap its `button` in a nested `loom`
with its own `sink` and `submit: [button]`, and leave the nested loom untagged so it reads as an action, not a field. It contributes no packed key because the input already stopped the outer field walk; the tag would be unread there. The button then finds the nearer loom, and the outer send loom is untouched. A button
that is not wrapped in that nested loom would find the outer send loom and submit it.

**Change (`change`)** is driven by the field. On each edit the field writes its own value at once
(typing never waits), then its `emit` settles when the loom hears it: absent means
`{debounce: 250}`; `{debounce: 0}` sends on every keystroke; `{throttle: ms}` sends the first change
immediately and then at most once per window with the last value landing at window close. The
change resolves the nearest loom declaring `change`. A submit of any mode cancels pending
debounce/throttle timers before packing, so Enter or a button never carries a value older than the
screen; a reset cancels them too, so a late keystroke cannot resurrect a cleared value.

## 5. Packing and the outgoing frame

On submit the loom cancels pending timers, refreshes its nested mirrors, packs every field it owns
in walk order, and — when it has a sink — emits one frame. The packed object is `{tag: value, ...}`:
each own field's current signal value; each nested loom's packed object under its `tag` (or its
pulled fields directly in the parent's scope when the parent flattens). A field without a tag is
not present; `id` and `dest` never become keys.

The outgoing Outflow is `{dest, id?, data}`: `dest` comes from the loom's `sink.dest`, `id` is the
loom's `id` when present, and `data` is the packed object. A local sink writes the packed object
into the page's value plane instead of sending an uplink. If the loom has no sink it emits nothing;
fields inside it remain its own scope.

## 6. After the send: reset, sends, busy

**Reset** asks every field the loom packed — nested looms included — what it becomes after a send:

- `keep` (absent): leave the values as they were.
- `clear`: each field's own empty value (`""`, `null`, `false`, `[]`, `{}` by kind).
- `default`: the value it started with (`source.default` as the field types it).

A submission is one object, so its aftermath is one decision: a parent that clears clears the
boxes its nested looms own. A nested loom that sends on its own applies its own reset to its own
subtree and never reaches upward. Reset runs post-order, so a child's cleared pack lands in the
parent's slot before the parent refreshes. `clear` only makes sense with `enter`/`button`; on a
`change` loom it would empty the field on every keystroke. It is documented, not enforced.

**Sends** is a local page count. Each send that actually leaves (a sink exists) takes one off. At
zero the loom's fields are disabled, its submit refuses, and a button driven by that loom renders
disabled. A nested loom with its own sink is its own owner: its own `sends` (or unlimited) governs
it and an ancestor's spent grant does not silence it. A nested loom with no sink packs into its
parent and never sends, so the nearest ancestor that has a sink (or declares `sends`) owns the
count. The count is local state, not a permission: reloading resets it, and the server remains the
authority.

**Busy** is the upload case: while an `upload` field has a transaction in flight it marks every
enclosing loom busy; submit refuses and buttons render disabled until the batch finishes or fails.
`submit` checks locked and busy before doing anything, then cancels pending timers, refreshes,
emits and counts, and resets the fields.

## 7. Sources: filling fields from an object slot

`loom.source` names a slot on the value plane (`vals`), which the page writes with a `scope: local`
sink. Distribution descends by tag: the loom takes the object itself, a field takes `object[its
tag]` and stops, and a nested loom takes `object[its tag]` and repeats. A missing key leaves the
field as it was — a partial record is a partial prefill, not a reset. A nested loom that declares
its own `source` reads its own address and is skipped by its parent's walk. Distribution sets the
field signals, so a record written while the form is on screen behaves like typing. It never writes
back: a field's value lives in the loom's field signal and leaves through `sink`. With no `source`
declared there is no effect, no subscription and no mount-time packing. `refresh` publishes the
packed object at mount and after each distribution so an outer loom can pack an inner one before
anything is typed into it.

## 8. Composing several behaviours

Because one loom has one sink, one id and one exit, a control with several behaviours is several
looms around the same fields. The canonical shape is a search box that suggests while typing and
sends on Enter or a button:

```yaml
- type: loom
  attrs: {submit: [enter, button], flatten: true}
  sink: {dest: compose.send}
  children:
  - type: loom
    tag: value
    attrs: {submit: [change]}
    sink: {dest: compose.suggest}
    children:
    - type: panel
      attrs: {place: anchor, direction: D}
      shown: {slot: compose.menu, scope: remote}
      children:
      - type: input
        tag: q
        emit: {debounce: 250}
        children:
        - type: frame
          attrs: {horizontal: true, class: [flex, ac, gap-sm]}
          children:
          - type: input            # the hole: real control goes here
          - type: button           # finds the outer [enter, button] loom
            source: {default: 发送}
      - type: picker
        tag: pick
        options: {slot: compose.rows, scope: remote}
```

Typing reaches only the inner loom's `change` exit and uplinks `{q, pick}` to `compose.suggest`.
Enter and the button in the input's template resolve the outer loom and uplink the same shape to
`compose.send`. `flatten` keeps the outer object flat while the inner loom still owns `change`.
The picker draws whatever the producer wrote to `compose.rows`; the panel opens because the
producer wrote `compose.menu`. Delete the picker and it is a search box; delete the inner loom and
it is a form that submits.

The same composition puts a **停止** button beside the send button inside the same input box:
it is its own nested loom with `sink` and `submit: [button]` and no `tag`, so the outer object
gains no key and the press resolves the nearer stop loom. A chip's × in the input template is the
same small nested loom (`id` + `sink`, `submit: [button]`), uplinking `Outflow {dest, id, data: {}}`
so the producer rewrites the slot. `24.compose.yaml`, `28.input-tags.yaml` and
`30.input-template.yaml` are the runnable examples.

## 9. What a loom does not do

- **No form element or native submit.** A loom draws a `div`; `sink.dest` is the uplink address and `tag` is the field name. There is no URL, method, or browser form submission.
- **No structure from data.** A loom fills values; only `frame` replaces content. A slot's tree cannot distil a new field into a form.
- **No client-side validation language.** Bounds live in the control's `kind` and the control enforces what it can; arbitrary text is the producer's judgement when the object arrives.
- **No per-field send.** The smallest thing that leaves is the loom. That is what gives a submission an identity and makes `sends` and `reset` expressible.
- **No second state.** There is no shadow copy outside the field signal: `source` fills it, the person types into it, `sink` reads it, `reset` rewrites it, and nothing else holds a copy.
- **No errors or completion as node state.** Refusals, busy messages and completion are the application's drawing, not loom states.

## Reference

- ADRs: [0032 — a loom gathers fields](decisions/0032-a-loom-gathers-fields.md), [0072 — a flattening loom pulls its child looms' keys](decisions/0072-a-flattening-loom-pulls-its-child-looms-keys.md), [0082 — children inside the input box](decisions/0082-children-inside-the-input-box.md), [0030 — a panel is two axes](decisions/0030-a-panel-is-two-axes.md) for the anchored menu.
- Related documents: [forms](forms.md) maps the field kinds and controls; [interaction patterns](interaction-patterns.md) §4 shows the field-with-several-looms composition; `llms.txt` / `llms.zh-CN.md` is the short author guide.
- Code: `crates/ui_core/src/components/loom.rs` (`collect_scope`, packing), `crates/ui_core/src/hooks.rs` (`nearest`, `submit`, `enter_pressed`, `field_changed`, reset), `crates/ui_core/src/widgets/input.rs` (field + template + Enter/change), `crates/ui_core/src/widgets/button.rs` (button → nearest `[button]` loom), `crates/ui_core/src/components/panel.rs` (anchored shown panel).
