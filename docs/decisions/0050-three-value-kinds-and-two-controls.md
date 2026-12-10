# 0050 — Three value kinds and two field nodes: the forms of one behavior, and several components under one name

Status: **Accepted** (type layer 2026-11-26; all three components are drawn — menu 2026-11-25, slider and switch 2026-12-08; the number box's `−` / `+` and the switch's two words 2026-12-09)

## The problem

Only two places in a form can hold a value: `input` and `picker` (the `select` of before the rename). Each recognises only one kind of value:

- `input`'s `kind` is six bare words (`text` / `number` / `bool` / `password` / `button` / `submit`); the forms are complete, but a number
  is just `type="number"` handed to the browser: the native spinner's plus and minus buttons are only 12px high on most systems, cannot be hit, and on the page
  amount to no plus or minus at all.
- `picker` has no `kind`: it is always a row of options, one per line. When a number or a boolean borrows `picker` it can only pretend to be a string.

So "adjust a number" and "toggle a boolean" have two faces on a page, and which one you get is the page's own call; and "what range should this number be in" cannot be written down
anywhere.

## Decision

### 1. Two nodes, two ways of cutting vocabulary

The two nodes look alike but are two quite different trade-offs, and this is the spine of the ADR:

| | `input` | `picker` |
|---|---|---|
| What it is | **one behavior** (put a value in a cell) in six forms | **three different components** (menu, slider, switch) sharing one name |
| What it saves | memory: learn one behavior, six appearances | vocabulary: learn one name, three components |
| Cost | the difference between forms can only be expressed by appearance and parsing | each component's own parameters have to fit inside `kind` |
| Criterion | the difference is "another appearance of the same behavior" | the difference is "another component" |

So both nodes have a field called `kind`, of different types, answering different questions: `input`'s `kind` answers only "which appearance", while `picker`'s
`kind` answers the **domain** as well — a slider needs to know its interval, a menu needs to know its vocabulary, a switch needs nothing.

### 2. `input`'s kind is a form (`InputKind`)

Six bare words, not one fewer, word for word as before this ADR: `bool` / `number` / `text` / `password` / `button` / `submit`.
There is no `min` / `max` / `step` in it — **an interval is not a form**; it is something only the "drag along a track" component has, and it belongs to `picker`.

Only one behavior changed, and it is not about forms: an empty number box (or one holding something unparseable) packs **`null`**, no longer `0`. "Not written" and "written
as 0" are two different things to a person, and `0` is a value. The host takes "empty value = not set" (ADR 0001 §3–4), so the field does not decide
for the person the first time it is drawn.

The number box needs one more rule: **what the box shows is the person's draft, not the spelling of the parse result**. The previous version bound the signal straight to the element's `value`, so
every keystroke wrote the parsed value back: type `1`, the box writes back `1.0`, the cursor lands at the end, and typing `8` gives `1.08`. Text survives that round trip;
a number does not. The draft is now a local `RwSignal`, replaced by an outside write only when the parsed value and the draft disagree (a reset, another writer),
so the cursor does not move and `18` is `18`.

The number box also has a gesture: one button on each side, `−` on the left and `+` on the right (2026-12-09). The native spinner cannot be hit, so this is not a styling problem but a
capability one — before it there was nothing on the page that could "add one". A click is a discrete action and lands at once (unlike dragging, it does not wait for
`debounce`); an empty box pressed once gives `0 ± 1` rather than staying empty — empty is "not written", and pressing a button writes a number; the difference between `null` and `0` is already guarded in the parse, and must not get
mixed back here.

**Orientation is not a variable of `input`.** `input` binds the act of "writing", and writing has one direction: left to right, write as far as you read. So the two
buttons' positions are fixed by the number line, with no `dir` field — not because the difference is too small to be worth a field, but because there is no second value to take. **Orientation belongs to `picker`**,
because what it does is "enumerate": a row of buttons, a vertical list, reversed order — all of them shapes the act of choosing itself can have.

### 3. `picker`'s kind is a component (`PickerKind`)

```rust
pub enum PickerKind {
    Bare(PickerBare),        // Text (menu) | Bool (switch)
    Stated(PickerStated),    // Number { min, max, step? } | Text { candidates }
}
```

The wire keeps that asymmetry because it carries information: what declares nothing is one word, what declares something is a map.

```yaml
kind: bool                                       # switch
kind: text                                       # menu; option rows come from the options slot
kind: {type: number, min: 0, max: 64, step: 1}   # slider, steps along
kind: {type: text, candidates: [solid, dashed]}  # menu with the vocabulary written into the frame
```

- **`kind` absent = menu.** Adding this field moves no old frame: ADR 0049's three shapes (`expand` / `dir` / `multiple`) take effect as they were,
  because they say how a menu is laid out, not what it is.
- **`min` / `max` are not `Option`.** A slider has to state which numbers it accepts — the previous version wrote the bounds into the host's validation table, so a field on the page did not
  know its bounds, the browser could not help, and 99.5 could enter the network and be stored in state, only to be dropped at the last step. Now "a slider with no interval" cannot be written.
- **`step` is `Option`**: `None` is continuous (write `step="any"` on the element, drag smoothly), `Some(n)` steps. HTML rejects
  `step="0"`, so a declaration of `0` reads back as `None`, instead of leaving the browser an attribute that does nothing.
- **Bare `bool` has no branch**: "needs no parameters" shows up as having no fields, not as an all-empty struct. And a switch can report its two words —
  `kind: {type: bool, labels: [关, 开]}`: the array itself is the pairing, index `0` is `false` and `1` is `true`, and one word cannot be written,
  so "cannot say it fully" does not exist in the shape. The bare word `bool` is still legal (a switch without words), and the asymmetry therefore remains: a bare word declares nothing,
  a map declares something. The words describe these two values, not the component — so it is not a new component, it is the same switch saying two more words.
- The menu's closed vocabulary (`candidates`) is a dead declaration that travels with the frame; the `options` slot still supplies option rows "from data" (ADR 0049 §incidental).
  The two share one shape but the two sources are not merged: when `candidates` is non-empty it is the rows (one word per row; declaring the vocabulary means these words),
  and only an empty one falls to the `options` slot. This is not an optional detail — not drawing `candidates` would mean a field a frame can declare and nobody reads.

### 4. Naming: `select` → `picker`

The name `select` cannot be searched for in this repo: `selector` has 224 occurrences across 52 files (a field's landing attribute, probe selectors, CSS),
while this node name has only 8. Searching `select` equals searching `selector`; the rename is not for prettiness, it is to make search usable.

Choosing `picker` rather than `control`: all three components satisfy "pick one value" — a slider picks a number, a switch picks true or false, a menu picks a word — and the name favours none of
them; `control` is the **genus name** of the two (the "two field nodes" in this ADR's title), and naming a species with the genus makes it unclear which one it
means.

The rename is done once, with no alias: `Select` / `SelectAttr` / `Accrete::select` / the CSS class `.select` / wire `type: select` all
change. An old frame with `type: select` now **fails to decode**, which is intended — keeping a silent alias amounts to keeping a second road nobody maintains.

## Not done yet

- The switch's two words can be written now (§3), but only those two: no `dir` for the switch, no option list hung on it. A switch is "pick one of two values", not
  a narrow version of a menu; for a row of switches, put a row of switches, do not turn it into a list.
- `color` is not merged into `picker`: its value is an `L C H` triple, not any of the three kinds, and a different domain means it stays a separate node (ADR 0052).

## Cost

- The wire is breaking: `type: select` no longer decodes, and `input` no longer accepts a `kind` carrying a range. Examples, reflux's SDK and demo change in
  the same batch.
- A value going from string to number/boolean now lands on `picker`: the host's member table has to know three types instead of one "everything is a string".
- The menu's, slider's and switch's parameters all live in the same `kind`, so whoever reads the code has to remember which branch is which component — that is the vocabulary
  bill, and it is recorded in §1's table.
- A switch has only two states and overlaps with "pick from a group" only when the upper bound is 2; do not let anyone think a menu's option count can go from 5 to 2 without changing
  `kind`.
- The name `picker` overlaps in speech with `color` (a colour picker); the latter's domain is not one of the three kinds and it stays a separate node, so that overlap only needs
  context to resolve when someone says "picker".