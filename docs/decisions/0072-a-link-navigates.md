# 0072 — A link navigates; a button submits

Status: Accepted (2026-12-16).

## Problem

Navigation entries were buttons inside a loom. A button's default class list carries `is-shadow` and the
reset layer gives every `button` a border and a background; making it look like a nav entry meant adding
`is-borderless`, `is-shadowless` and `is-ghost` opt-outs, a wrapper `div.case` from the loom, and a
`ButtonAttr.route` marker just to find the current entry. The primitive was wrong: a button submits a
form-like group; a navigation entry is a link.

## Decision

1. **A new `link` node.** `LinkAttr` carries a required `href`; `Link` carries `id`, `attrs` and a reactive
   label — `source` is the string fallback, and `children` (ADR 0077) is the composed label when present.
   It renders `<a class="link" href="…">`, with no border, surface or shadow, and it needs no enclosing loom. `trait.css` gives `.link` only text-link behaviour: inherits colour, hover underline,
   focus ring — the host paints the current entry.
2. **Navigation is the host runtime's click.** `reflux.js` intercepts plain left clicks on same-origin
   path links (no modifier keys, no `target`, no `download`): it pushes the address and sends the same
   `reflux:nav` host event the browser's back/forward uses. Modified clicks and external links fall back
   to the browser. The server path (`_on_nav`, `location`, one `routes` slot write) is unchanged.
3. **`aria-current="page"` marks the entry.** `mirror()` compares each `a[href]` path against the page
   path and marks the match; the host CSS styles that state (reSKILL's primary bar paints the current
   link as the inverse of primary). Prefix paths (`/skills/…`) keep their section marked.
4. **The button closes again.** `ButtonAttr.route`, `.is-ghost` and `.is-shadowless` are removed; button
   goes back to being a submit control only. Role `.inverse` stays as a role composition (an inverted
   primary button is `primary inverse`).

## Consequences

- reSKILL's nav entries are `h.link(label, href=…)`; the loom wrapper and click closures are gone.
- Both SDKs expose `link(value, href=…)`; the schema arm list has one more type and the drawable
  fixture includes it.
- A link is usable without the runtime as an ordinary anchor; with the runtime it is a page turn.
