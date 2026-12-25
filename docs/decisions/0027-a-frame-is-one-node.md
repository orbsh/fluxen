# 0027 — A frame is one node: "will this be filled?" is a binding, not a type

Status: **Accepted** (2026-11-18).

## Background

Two things in the component directory lived in one file (`components/case.rs`) and yet belonged
to two axes:

    case         case.rs:9     structural container: children fixed, bind is only a name (class/id)
    placeholder  case.rs:52    data region: bound to a Source it draws the node tree in the slot with a fade, otherwise draws children

`placeholder` was an implementation superset of `case` — its else branch is what `case` does. The
only difference is "does it read the slot when a source is bound".

Splitting them into two components asks the author, while writing a layout, to predict whether
this area will be filled with data later. And the answer changes: a container that is static
today becomes some region tomorrow. A type cannot be added later; a binding can.

That price was actually paid on prism's outer shell: the pager's rows used `case` + `source`,
which looked entirely correct and always rendered as an empty box — because `case` treats the
binding as a name and does not draw what is in the slot. If one component is "a box that draws
children" and the other "a box that draws a slot", then the rule should be expressed by the
**binding**, not by the node type; otherwise the same box changes type as it moves between the
two usages, and whoever writes the frame does not know whether it will be needed six months from
now.

## The decision

1. `case` is renamed `frame` (struct `Case` → `Frame`, `CaseAttr` → `FrameAttr`).
2. `placeholder` is deleted. Its behaviour merges into `frame`:

       source set     slot holds nodes → draw the tree in the slot (a one-off fade in and out)
       slot empty                      → draw children (the default content)
       no source                       → draw children

3. `attrs` uniformly uses `FrameAttr` (`class`/`selector`/`horizontal`/`grid`), so grid layouts
   that `placeholder` could not support now work the same way.
4. The fade is now a one-off CSS animation (`trait.css`'s `.is-fade-in-and-out`): the element is
   rebuilt with the slot value and the animation replays itself, with no JS having to find the
   id, add a class and remove it again. Its timing and easing are the semantic tokens
   `--frame-fade-duration` (600ms) and `--frame-fade-easing` (ease), exposed in hosts' settings
   surfaces; `--frame-fade-duration: 0ms` turns the flash off, and reduced motion stops it.
   The flash tint is derived from the page's paper: `--fade-in-out-color` is computed in the
   derived token layer as `oklch(from var(--bg) calc(l + (0.5 - l) * 0.22) calc(c * 2) h)` — a
   light cream ground flashes a deeper cream, a dark ground a lighter warm dark grey; a host can
   override `--fade-in-out-color` on the root/theme element. The animated children also carry
   `border-radius: var(--round)`, so the flashed area matches the rounded mounted card.
   `.is-fade-in-and-out` is a general, public utility, not a frame-only behaviour: any container
   can carry it via `class` (a slot-backed frame adds it automatically), and when a background
   update rebuilds that container's direct children the animation replays — the same "content
   changed" cue Discourse gives for live updates. A slot-backed frame is the simplest way to
   trigger it from server writes: bind the frame to a slot and update the slot from the
   background task. It is one-shot on rebuild, not a persistent state style: the children must
   be replaced/re-rendered for the keyframes to run again.

## Migration

    {"type": "case"}         → {"type": "frame"}
    {"type": "placeholder"}  → {"type": "frame"}   (keeps bind, behaviour unchanged)

## Consequences

- A box has one spelling; "static" and "filled with data" are two states of the same node.
- **Remember the hidden coupling**: `use_common_css` (`hooks.rs:12`) decides by type name whether
  to add `col` by default, and the table said `"Case"`. Renaming has to update that string table
  in step, or every frame stops being a column by default — the whole layout falls apart and the
  compiler does not warn.
- The class in the DOM goes from `case`/`placeholder` to `frame`. `trait.css` has no styles for
  those two classes (`.f`/`.g`/`.col` handle layout), so no styling falls back.