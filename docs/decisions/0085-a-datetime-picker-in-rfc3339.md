# 0085 — A date-time picker: RFC 3339 text, a calendar panel, a time-second panel

Status: **Accepted** (2026-12-23, implemented). Verified: `cargo test --workspace` green (4 parser /
calendar tests in `widgets/datetime.rs`); a real-browser probe against the dev build opened all four
example pickers, checked the Chinese and English headers/weekdays (`2026年12月`, `日 一 二 三 四 五 六`;
`December 2026`, `Wednesday, Dec 23, 2026`), a date-precision day click that closes the panel, a
minute-precision day click that opens the two wheels (`Hour`, `Min`) and selects `15:45` into the
trigger, Esc closing, and a range's two side-by-side panels selecting `10:00` and keeping the end's
`18:30`, with zero console errors.

## The problem

A form had no way to pick a date or a date-time: `input`'s `kind` is only HTML element types, and
`picker`'s kinds are menu / slider / switch / colour. Applications wanting a date were left with a
free-text `input` and a host-side validator, so the page could not say "this is a date", could not
show a calendar, and could not choose day vs second granularity.

The value has to stay text, and RFC 3339 is the text every server and SDK already speaks — not a
composite object with year/month/day fields (that would be a second value shape the host would have
to learn).

## The decision

1. **One more `picker` component, not a new node.** `kind` gains a stated branch:

   ```yaml
   kind: {type: datetime, lang: zh, range: false, precision: second}
   ```

   - `lang`: `zh` (default) or `en` — the calendar's words (month title, weekday names, placeholders,
     wheel labels).
   - `range`: `false` (default) is a point; `true` draws two panels side by side, one for the start
     and one for the end.
   - `precision`: `date` (coarsest: a day), `hour`, `minute`, `second` (default, finest). It decides
     which time wheels appear and which components the control writes.

2. **What makes it a date-time: the declaration, then a strict parser.**
   The picker's `kind` is the declaration — the renderer never sniffs arbitrary text to decide it is a
   date. Inside a declared datetime field the value is read by a strict RFC 3339 parser
   (`widgets/datetime.rs::parse_rfc3339`): a full date `YYYY-MM-DD`, or a full date-time
   `YYYY-MM-DDTHH:MM:SS(.fraction)?(Z|±HH:MM)` (lowercase `t`/`z` accepted, fraction accepted and dropped,
   calendar validity checked including leap years, offsets `±HH:MM` bounded). A value that does not
   parse is **no value yet** (placeholder shown), never a guessed date — the same refusal rule the
   slider and colour field follow.

3. **Value shapes.** A point packs one RFC 3339 string; a range packs `[start, end]` — a two-element
   JSON array of RFC 3339 strings. Range endpoints are read together: a malformed or half-present
   array is no value at all, and a range writes only when both endpoints exist. `loom`'s
   `field_default` keeps the array default (the generic picker string coercion would flatten it to
   `""`).

4. **Precision writes what it shows.** `date` writes a full date `YYYY-MM-DD`; `hour` writes
   `...THH:00:00<offset>`; `minute` writes `...THH:MM:00<offset>`; `second` writes the full timestamp.
   The offset carried by an existing value is preserved (`Z` or `±HH:MM`), so editing a `+08:00` value
   does not silently shift it. Fractions are dropped at the finest precision.

5. **The panel.** The trigger is a field-like line showing the localized value (or placeholder);
   clicking opens a top-layer popover anchored below it (same mechanism as the folded menu, so a
   table row cannot cover it). The panel is:

   - a header with four inline SVG chevron arrows (double-chevron outer pair for year, single-chevron inner pair for month; same obtuse stroke shape, independent of fonts; month title between them);
   - a line showing the current (selected, else today) date with its weekday;
   - a seven-column weekday row and a six-week (42-cell) grid, days outside the month muted, today
     ringed, the selected day filled;
   - when `precision` is finer than a day, clicking a day also opens the second-level time panel: a
     set of scrollable single-choice wheels, one per unit (hour 00–23, minute 00–59 when precision
     allows, second 00–59 at second precision), each column a scrollable list of buttons whose
     selected row follows the value without rebuilding the list (so scroll position survives a click).

   A point at `date` precision closes when a day is clicked; finer precisions leave the panel and its
   time wheels open; Esc and clicking the scrim close it. A range is two of these panels side by side
   (Start/End labels), each with its own month view and time state; picking a day on one side does not
   close the panel. In range mode each panel shades the selected interval on its own side: the start
   panel from the chosen start to its month end (clipped to the chosen end), the end panel from its
   month start (clipped to the chosen start) to the chosen end; when both ends fall in the same month
   both panels shade that same interval simultaneously, while the filled selection button is drawn
   only for the side's own endpoint (start on the left, end on the right). Cells that would cross the
   other endpoint are unselectable and painted muted: in the start panel dates after the chosen end,
   in the end panel dates before the chosen start.

6. **Writing is immediate.** A day or wheel click is a discrete action: it writes the loom's field copy
   and sends with `Emit::IMMEDIATE`, like a menu row or switch. A picker without a tag only displays
   its source (the untagged `source`-following path).

7. **No new dependency.** Calendar arithmetic (days-from-civil / civil-from-days, leap years, weekday,
   month shifts) is pure Rust in `datetime.rs`; "today" comes from `js_sys::Date` in the browser.

## Cost and limits

- The value shape for a range (`[start, end]`) is a list value on the wire; hosts/SDKs must accept an
  array for a datetime field where a point is a string. `source.default` for a range must be the same
  two-string array.
- The control does not validate ordering (`start <= end`), does not convert between offsets, and has
  no min/max or "now" shortcut; those would be new options, not hidden behaviour.
- Two interface languages (`zh`, `en`) only; adding a language is one more `Words` table.
- The time wheels are click-to-select scroll lists, not a drag-snap wheel; keyboard arrows are not
  bound yet (Esc closes).
