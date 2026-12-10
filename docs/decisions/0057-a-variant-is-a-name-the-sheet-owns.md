# 0057 — A variant is a name the sheet owns; the page writes the name only

Status: **Accepted** (2026-12-08).

## Background

MVVM's `variant=` is a table of "variant name → class string": the page states an intent only
(`muted`, `heading-1`), and the class string belongs to the stylesheet. This repository has utility
classes only today — `text-xl` is a size step, `is-card` is an effect, `secondary text` is a
two-word combination of "role + where it is drawn" — and none of them maps one table entry to one
class. A page composing `secondary` + `text` itself degrades the variant channel into the page
writing class strings, and then the token table has no reason to exist.

## The decision

**A semantic variant is named by this repository's stylesheet, one cell one class, beside `.text`.**

- Where: inside `@layer components`' `:where(.text)`, in the same column as `.bold`. A text node
  always carries `.text` (`widgets/text.rs` puts it in the class list), so a variant class
  appearing in `attrs.class` on its own takes effect.
- Names: `heading-1` / `heading-2` / `heading-3` / `muted` / `danger`.
- Why not `is-*`: in this repository's grammar the `is-` prefix promises "does not change the
  layout"; a heading changing its font size does change the layout, so it takes the `.bold` road —
  a modifier that only means something when used with its base class.
- Sizes read tokens: `--size-sm/md/lg/xl/xxl` go into `@layer tokens`, and the `text-*` utilities
  and the headings read one set. Before, each `text-*` size was its own bare value, and a heading
  copying it again would have been a second source of truth.
- Colour goes through roles only: `muted` → `var(--secondary)`, `danger` → `var(--error)`, not a
  single colour value written.

## Consequences

- The token table maps one to one, faithfully (`text.muted → "muted"`), and a class string never
  appears in a page.
- `crates/ui_core/tests/type_variants.rs` pins the names to how they are drawn: rename one, change
  a step, write a bare colour value, and it goes red.
- `code` was not done: the repository has no monospace font stack, and inventing a font family
  adds up to deciding the design on the designer's behalf. When it is wanted, add the font stack as
  a token into `@layer options` first, then the variant.
- The variant table itself (who declares it, how it ships with a venue) is the venue side's
  business and is not in this record.
