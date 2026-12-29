# Tag component (`tag`)

Status: implemented as ADR 0111 (2026-12-29). This is the standalone guide for the `tag` node and
its backend protocol; the design record is `docs/decisions/0111-tag-component.md`.

## What it is

`tag` is a path-valued control for one tag tree. Its value is an array of `(id, name)` pairs; its
menu is a cascade whose options are supplied by the producer. It is a native DOM component — no
module URL, no asset directory.

```yaml
- type: tag
  id: "task:t1:tag:tree1"        # uplink id: the producer uses it to find the row/tree
  attrs:
    placeholder: "＋"             # empty-value label (default ＋)
    leaf_only: false             # true: capsule shows only the leaf name
    clearable: true              # draw the × clear control when a path is set
  source: { slot: tag.value, default: [[1, "团队"], [2, "设计"]] }
  options: { slot: tag.options }  # producer writes ["option", level, [[id, name], ...]]
  sink: { dest: jobs.ops }        # add/delete gestures leave here
```

- `source` is the current path: `[[id, name], ...]`. Without a slot its `default` is the literal.
- `options` is the menu channel. Each write replaces one level:
  `["option", <level>, [[id, name], ...]]`; `level` is 1-based (level 1 = roots, level 2 =
  children of the selected level-1 node, ...). An empty option list closes the menu.
- `sink` carries the gesture: one JSON array per gesture, in the `Outflow.data` field; the
  component's `id` is the `Outflow.id`.

## Gestures and protocol

| gesture | `Outflow.data` | producer response |
|:--|:--|:--|
| open capsule / click `＋` | `["add", []]` | write level 1 options to `options` slot |
| click option `b` | `["add", [b]]` | update the association to `b` (the producer may also write the new path to `source`); write level 2 options, or `[]` for a leaf |
| click option `[b, d]` | `["add", [b, d]]` | update to `b/d`; write level 3 options or `[]` |
| clear `×` or delete | `["delete", [b, d]]` | remove the path/prefix from the row; write the new `source` path and close the menu |

The producer identifies the row and tree from the uplink `id` (for example
`task:<job_id>:tag:<tree_id>`), validates permissions and scope, updates its storage, and writes
the value/options slots back. Data slots in Fluxen carry a node whose `source.default` is the value,
so the producer writes:

```json
[{"action": "set", "slot": "tag.options",
  "data": {"type": "text",
           "source": {"default": ["option", 1, [[1, "团队"], [2, "个人"]]]}}},
 {"action": "set", "slot": "tag.value",
  "data": {"type": "text",
           "source": {"default": [[1, "团队"]]}}}]
```

`level` is 1-based. Clicking an intermediate node selects it and asks for its children; a leaf
answers with `["option", level, []]` which closes the menu. The component never writes `source`;
the capsule always follows the producer's value slot.

## Backend integration example

See `examples/tag_backend.py`: a dependency-free Python handler with an in-memory tag tree that
implements `handle(outflow) -> frame`, including `add []`, `add [b]`, deeper `add [b, d]`, and
`delete`. Run it with:

```
python3 examples/tag_backend.py
```

It prints the frames a backend would send for a sample click sequence. The shipped visual example
is `examples/yaml/44.tag.yaml` (requires `00.main.yaml` first in the stage shell).

## Styling

`assets/component.css` owns `.tag`, `.tag-trigger`, `.tag-label`, `.tag-placeholder`, `.tag-clear`,
`.tag-menu`, `.tag-menu-level`, `.tag-option`, `.tag-option.is-selected`, `.tag-empty`. The root
class is `--tag-- tag [<id>] _ __ <external>`.
