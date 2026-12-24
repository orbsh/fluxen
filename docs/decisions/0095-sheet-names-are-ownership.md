# 0095 — The two sheets are named for their ownership: `trait.css` and `component.css`

Status: **Accepted** (2026-12-24, implemented).

## Context

ADR 0093 split the one stylesheet by owner into two: one sheet of shared traits and one sheet of
component-only rules. Their first names were `core.css` and `widget.css`. Both names describe
where a file sits rather than what it owns:

- `core.css` is generic — it could mean any base sheet, and it says nothing about the property
  the split established (no component selector; the framework-free trait vocabulary a page may
  write itself). The sheet also carries the semantic tokens, `@property` registrations and the
  reset layer, which are the substrate those traits read, not a second vocabulary.
- `widget.css` is narrower than its contents. In this repo `widgets/` names the field controls
  (`input`, `picker`, `text`, …); the sheet holds the rules of every component, including the
  containers (`frame`, `tiles`, `tree`, `loom`) that are not widgets.
- Read together, `core` / `widget` / `overlay` sound like cascade positions, not ownership.

## Decision

The files are named after their ownership:

    assets/trait.css      — the shared trait vocabulary (ADR 0093: no component selector)
    assets/component.css  — component-only structure and skin
    assets/overlay.css    — fluxen's own skin override mirror

The symlinks under `crates/ui_leptos/assets/`, `index.html`'s order (trait → component → overlay),
`Trunk.toml` proxies, `scripts/ui_dist.py`'s `CSS` tuple, the release file list, tests and docs
use the new names. No alias file is kept: the asset path is part of the published bundle contract,
so the rename lands with one release and its downstream pins move together (reflux's
`tools/vendor.py` `CORE` tuple and page link, company-skills' overlay references).

## Why Not

- **`base.css`** — the CSS community reads "base" as reset/normalize; the reset is one of four
  layers here (`semantic / reset / components / utilities`) and "semantic base" is already the
  token block's own name. It also names a cascade position instead of an ownership boundary.
- **`components.css`** — plural, against the singular adjective-noun pattern of the other sheets
  (`trait.css`, `overlay.css`), and it would mirror the `@layer components` name — a layer that
  trait.css also writes into — rather than the ownership rule.
- **`widget.css` kept** — the narrower word would contradict the sheet's actual scope (containers
  included) exactly after ADR 0093 fixed which rules belong where.

## Consequences

- Published bundles from this release on ship `assets/trait.css` and `assets/component.css`; older
  releases and their pinned consumers keep `assets/core.css` and `assets/widget.css`. Downstream
  repositories must update their vendored file lists and page links in the same round.
- No wire, protocol or schema change; `PROTOCOL_VERSION` stays 12. Devtools is untouched.
- ADR 0093's wording and every doc/comment naming the sheets is updated to the new names; the
  old spellings survive only in this record.
