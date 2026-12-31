# 0111 — A `tag` node: path value with a producer-fed option menu

English | [简体中文](0111-tag-component.zh-CN.md)

- Status: Accepted (2026-12-29); implemented 2026-12-29
- Amends: protocol 20 → 21 (new Accrete node type)

## Context

The product needs a tag control whose value is a **path** of `(id, name)` pairs — one tag tree per
component instance — and whose menu is loaded lazily from the producer: clicking the capsule asks
for level 1, clicking a level-1 option selects that path and asks for level 2, and so on. Tags are
not a flat scalar picker: there are multiple levels, a producer-owned value slot, a producer-fed
option slot, and `add`/`delete` operations whose destination carries the row/component id.

ADR 0063 established `tree` as a native DOM component (path C, no JS module, no URL). `tag` follows
the same route: it is a native DOM component in `ui_core`, not an external module.

## Decision

1. **New root node `tag` (not a `picker` kind).** `Tag` has `id`, `attrs: TagAttr`, `source`
   (current value path), `options` (producer-fed menu channel), `sink` (uplink). `TagAttr` is
   `{class, selector, placeholder, leaf_only, clearable}`; unknown keys are refused. `picker` keeps
   its scalar/flat-list semantics; sharing its popover styling is a CSS detail, not a node merge.
2. **Value shape is an array of pairs.** `source` carries `[[id, name], ...]` (ids are JSON values,
   names strings), in `source.default` or a slot. The control is one outer pill; the path is drawn
   as connected, unboxed segments with 1px dividers (no `/` text), or just the leaf name when
   `leaf_only: true`. The empty value shows a drawn `+` (not a text character; `placeholder` is
   its aria-label/title).
3. **One options channel per component instance.** The producer writes
   `["option", level, [[id, name], ...]]` into the `options` slot (1-based level). A non-empty list
   opens that level; an empty list closes the menu. The component keeps only browser-local menu
   state; it never writes `source` itself — the producer writes the new path into the value slot
   and the capsule follows it.
4. **Built-in operation vocabulary on `sink`.** The component emits one JSON array per gesture with
   the node's `id` in the uplink envelope:
   - `["add", []]` — open the root menu;
   - `["add", [id, ...]]` — select/drill path (also selects the clicked node; the producer answers
     with the next level or an empty list);
   - `["delete", [id, ...]]` — remove the current path (or the path prefix);
   - the clear × emits `delete`.
   The producer finds the row/component from the uplink's `id` and answers by writing the options
   and/or value slots. Payload ids keep their JSON kind (number or string).
5. **Rendering and styles.** `ui_core::components::tag` renders one bordered outer pill (18px high
   by default, matching the picker capsule's 18px control height), inner path segments (14px high,
   10.5px text, dividers between segments, tinted leaf), a self-drawn SVG `+`, and a self-drawn SVG
   `×` that floats over the left edge and appears only on hover/focus-within. Size is tunable via
   the `--tag-height`, `--tag-inner`, `--tag-font` and `--tag-mark` custom properties. The menu and
   a transparent click scrim are top-layer popovers (`popover="manual"`, CSS anchor positioning
   against the capsule, same mechanism as `.picker-pop`); Escape closes the menu.
   `assets/component.css` owns `.tag*` rules (native DOM, no module asset). Class marker:
   `--tag-- tag [<id>] _ __ <external>`.
6. **Docs and example.** The standalone component guide is `docs/tag.md` (+ zh-CN), the runnable
   producer handler is `examples/tag_backend.py`, and the shipped frame example is
   `examples/yaml/44.tag.yaml`. `llms.txt` / `llms.zh-CN.md` list the node and its wire shape.

## Rejected options

- **Make it a `picker` kind (`kind: path`).** `picker` reads one list slot and packs a scalar/list of
  keys; a path with lazily loaded levels and add/delete uplinks is a different role, and an overloaded
  picker would make every form reader learn two value shapes.
- **A JS module component.** The behavior is a small DOM capsule/menu and needs no third-party
  library; a native component follows ADR 0063 and avoids an asset/deploy/version chain.
- **Let the component own the path and only notify the producer.** The producer is the source of
  truth (permission checks, scope validation, tag-forest storage); a local value would diverge on
  rejected operations and concurrent row updates.
- **Hard-code the tree in the component.** Different teams own different tag trees; the tree is
  producer data, so only the protocol (`option` tuples) is fixed.

## Consequences

- `content::PROTOCOL_VERSION` moves 20 → 21 and the DevTools decoder artifact is rebuilt.
- Producers must send slot writes as data nodes (`{"type":"text","slot":{"value":{"default": ...}}}`) in
  Fluxen's existing data-slot convention; `examples/tag_backend.py` shows the helper.
- `tag` depends on the producer to validate paths and permissions; the component accepts any
  well-formed `option` tuple and only renders it.
