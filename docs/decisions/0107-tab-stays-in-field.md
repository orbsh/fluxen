# 0107 — Tab stays in the field; picker rows and input autocomplete

Status: **Accepted** (2026-12-28, implemented). Client-only change; no wire or schema change (protocol 19).

## Context

Two keyboard gaps affect text fields with a candidate list:

- An `input` handled only Enter (the loom's `enter` chord and its own `newline` chord). Tab moved the
  DOM focus out of the field.
- A menu `picker`'s rows were plain `div`s with a click handler: not focusable, no active row, no
  keyboard choice. A folded picker opened on click and closed on Escape only. Clicking a row also
  moved focus away from whatever held it (a textarea lost focus on `mousedown`).

Several features want Tab to stay in the focused control: a candidate list whose rows are
candidates for the text being typed, and keyboard choice inside a picker without asking the person
to tab out of and back into the control.

## Decision

1. **Tab belongs to the focused field control.** A text-like input (`input` text/number or a
   multiline textarea; not the bool checkbox, not the slider, colour, datetime or switch pickers)
   consumes Tab and Shift+Tab. With no candidate rows, a multiline field inserts a literal tab at
   the caret (via `setRangeText`, same path `newline` uses); a single-line field swallows the key.
   Shift+Tab is swallowed in both cases; native focus move never happens from a text input.
2. **A picker menu is keyboard-navigable.** The picker root is focusable (`tabindex="0"`), carries
   `data-picker`, and handles keydown:
   - Tab / Shift+Tab move an active row index across the option rows (wrapping; a folded picker
     opens on the first Tab and lands on the first or last row).
   - Enter opens a closed folded picker (active at the chosen row, or the first), chooses the active
     row when there is one, and closes a folded picker after choosing. Escape keeps closing a folded
     picker.
   - The active row carries the `.active` class on its `.picker-row` wrapper (not on the inner
     content node); CSS marks the wrapper with the wash plus an inset primary outline. Rows also
     carry `data-row-index` for lookup and styling, so a row template can style its outer surface.
3. **A picker inside an input's template is that input's candidate list (autocomplete).** The
   template is the existing `children` layout template of ADR 0082. While the input renders its
   template it installs a client-side cell; a menu picker rendered in that scope registers a driver
   and reads the cell's `accept` callback. Such a picker has no loom field (its `tag` does not pack
   a member) and choosing a row does not send its own `field_changed`; it accepts the row instead:
   - Tab / Shift+Tab move the active row while DOM focus stays on the editable control.
   - Enter accepts the active row only when one is active (so a plain Enter still submits the loom
     or inserts a newline; after accept, and on any typing, the active row clears).
   - A mouse click on a row accepts it too; `mousedown` calls `preventDefault` so the editable
     control keeps focus.
   - **Accepting writes the row's visible label** (trimmed text content of `.picker-row`), not its
     option key, as the input's value, replacing the current value. It goes through the normal
     input change path: draft/slot update, loom field signal and `field_changed` with
     `Emit::IMMEDIATE`. A row for a long candidate label therefore needs only a short stable key (e.g.
     `s0`), while the label is the full sentence.
4. **The seam is template-local, not a reference.** A picker in a floating sibling panel anchored
   beside the input is an ordinary standalone picker: it has its own keyboard navigation but is not
   tied to the input's Enter/Tab. The candidate list that the input drives lives in the input's
   `children` template (a caller can place a row-wrapper picker there; CSS lets it take the full
   width of the `.input-box` flex-wrap row above the field row).
5. No wire, schema or protocol change. The renderer is behaviour-only; the same nodes draw as
   before.

## Consequences

- Docs: `docs/forms.md` (picker keyboard, input template picker / autocomplete), `docs/loom.md`
  (Tab policy and template candidate list), `README*` / `llms*` brief mentions.
- Tests: `next_active` unit test in `picker.rs`; a Chromium probe drives a real `input` with a
  template picker and a standalone folded picker (`Tab` / `Shift+Tab` / `Enter`, focus stays in the
  textarea, label fills the value, no console errors).
- Not taken now: ArrowUp/ArrowDown row movement (Tab is the navigation key in this vocabulary),
  multi-value autocomplete, and pointer-driven active highlight on hover.
