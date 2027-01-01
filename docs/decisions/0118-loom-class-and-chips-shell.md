# 0118 — Loom's base class is `loom`; the `chips` shell owns its children's frames

Status: **Accepted** (2027-01-01, implemented).

## Context

`loom` still emitted the legacy base class `case` in its component own words (ADR 0091 kept the
wire marker `--loom--` while the old base noun survived; ADR 0093's vocabulary listed `loom` with base `case`). That name was left over from before the frame node took the `frame` name: `.case` in
`component.css` selected the loom root, while every loom helper already used `loom-*` names
(`loom-tail`, `loom-add`, `loom-remove`). A page that wants to skin a loom could not write the
obvious `.loom` selector, and the capsule/chip shell requested for a role list had to work around
the legacy name.

Separately, a boxed loom (`attrs.box: true`) only drew its own border and 0.75rem padding; inner
`chips`/`button`/`tag` children kept their own borders, so a group of chips looked like a box
inside a box. The desired shell is one tight border around bare inner items, with an optional
pill form.

## Decision

1. **The loom root's own base class is `loom`** (`.loom` in the DOM class list), replacing the
   legacy `case` own word. `component.css` selectors and the `trait.css` grow comment use `.loom`;
   `loom.rs` emits `loom` instead of `case`; current docs/llms and tests follow. No wire, schema
   or protocol change.
2. **`.loom.chips` is a compact shell in `component.css`.** The outer loom owns the only border,
   background, radius, padding and gap (`--chips-pad: 2px`, `--chips-gap: 2px`,
   `--chips-radius: var(--round, 7px)`); direct `.chips`, `.button` and `.tag` children (including
   those wrapped in `.loom-removable`) lose their own border/background/shadow, inherit the inner
   radius and sit tight; `.loom.chips .chip + .chip` drops its divider. `overflow: visible` keeps the removable `×` outside the edge. A removable item wrapped in
   `.loom-removable` gets `--chips-item-bg` (`var(--bg)`) as an inner capsule. The picker's
   submenu `.picker-caret` is likewise flat chrome, with hover/focus wash.
3. **`.loom.chips.round`** sets both `--chips-radius` and `--chips-item-radius` to `999px` and a
   slightly tighter inline padding: shell and inner items become one pill capsule.
4. The shell belongs in `component.css`, not `trait.css` (which has no component selectors) and
   there is no `core.css` any more (ADR 0095 renamed it). The selector is scoped to `.loom` so the
   existing `.chips` display node keeps its own class.

## Why Not

- **Keep `.case` and only add `.loom.chips` compatibility**: keeps a legacy noun that no longer
  names anything, contradicts the `loom-*` helper names and leaves two ways to select a loom.
- **Put the shell in `trait.css`**: a trait selector may not name a component; `.loom.chips`
  depends on the loom root and its child components.
- **Style bare `.chips` / `.chips.round`**: collides with the `chips` node's own class; a loom
  carrying external `chips` already matches the base `.chips` rules, so the shell overrides are
  scoped to `.loom.chips`.

## Consequences

- Loom DOM classes become `--loom-- loom _ flex ... __ ...`; downstream CSS that names `.case`
  should move to `.loom` (current repos have no such selector outside fluxen's own sheet).
- Pages can write `classes=["chips"]` or `["chips","round"]` on a loom; inner chips/buttons/tags
  become bare items inside the shell.
