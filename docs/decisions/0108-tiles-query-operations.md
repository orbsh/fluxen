# 0108 — Tiles query operations and the FoF table handoff

Status: **Accepted** (2026-12-28, implemented). Wire/schema change: tiles `attrs.view` (local-default view binding) and the query value.

## Context

`tiles` is fluxen's data-list container: a list slot of keyed rows, optional `fields` projection, `window`/`step` and row templates. `frame` is the single-data-area container; `tiles` is where row data is arranged, so row-level view operations belong here rather than in a consuming application. ADR 0031 §4 already said that sorting and paging follow `fields`; they were never implemented.

FoF's v2 `TableModel`/`TableViewState` currently provides the only table UI integration: the FoF Addon module (`options.table`) builds a DOM `<table>` from `workspace_table_model`, with sort, local filter, paging, column visibility, selection/hover/focus and cell edit. That stays useful as a standalone DOM table and in the FoF gallery, but it duplicates a generic data-view concern in a foreign module and contradicts fluxen's rule that a table is a two-dimensional `tiles`, not a `<table>`.

The user decision is:

- keep the independent DOM table in the FoF Addon/gallery;
- implement generic data operations (sorting, filtering, paging) in fluxen `tiles` itself, for both two-dimensional grids and one-dimensional card walls;
- move the fluxen table rendering onto `tiles`; FoF no longer renders a table in fluxen;
- align the query semantics with FoF so FoF's model and fluxen's tiles do not diverge.

## Decision

1. **Row query operations belong to `tiles`.** `tiles` gains a generic view query over the ordered list-slot rows: sort keys, a filter predicate, and page/page-size (or an equivalent offset/window over the filtered rows). The same operations apply with `fields` (two-dimensional table) and without `fields` (one-dimensional card wall); a card wall sorts and filters rows just as a table does. `frame` does not gain list query operations.
- **Row addressing is generic, not table-only.** In two-dimensional mode a query key names a `fields[].key`, which is an entry child's selector. In one-dimensional mode a query key addresses a value inside the row node through a selector/data-path expression (ADR 0106), so a card wall can sort by a field without pretending every row is an entry grid. Missing or absent values compare as null. A row keeps its id/key through sorting and filtering; filtering is a view, never a deletion or an uplink.
3. **Sort semantics are explicit and shared.** A sort is a stable multi-key list of `{field, order}` with `asc`/`desc` (the FoF table wire vocabulary); later keys break ties; a total order handles numbers, strings, booleans, nulls and mixed types consistently. Null/missing ordering is part of the contract and matches FoF's `Datum::cmp_total` order so the same rows produce the same order in both implementations.
4. **Filter semantics are one closed vocabulary.** The predicate grammar is the FoF table predicate set: compare (`eq`/`ne`/`lt`/`le`/`gt`/`ge`), `and`/`or`/`not`, `is_null`/`not_null`, `in`, `like` (wildcards `*` and `?`, optional `ignore_case`, anchored) and `between` (inclusive numeric bounds). A missing field fails a positive comparison; `is_null` matches missing or null. The vocabulary and edge cases are pinned by shared test vectors rather than implemented twice with drifting rules.
5. **Paging is view state, not a new container.** Page size and page index operate after filter and sort; page size `0` means all filtered rows; an out-of-range page clamps to the last page. The existing `window`/`step` stays the layout/windowing mechanism (a window can show a fixed number of rows and step through keys); the query's page projection is applied before the layout window. The result is local presentation state unless a host chooses to publish a query to a remote source.
6. **The view state is an ordinary slot value.** Sort, filter and page are a value read from a slot through the existing `Source` rules with a local default scope (an absent scope means local), so controls are composed from ordinary `input`/`picker`/`loom` nodes and the far side can pre-seed the view. There is no per-table state hidden in a special control node. Two-dimensional leaf header cells are clickable when `view` is present: a click cycles `asc → desc → off` for that field and writes the same view state (local slot via merge, or local override for a literal view); this is a convenience over the generic query, not a new node kind.
7. **FoF boundary.** FoF keeps `TableViewState`, `TableModel`, `TableSource`/`TableQuery` and the independent DOM table (`options.table`) as its model and standalone renderer. In fluxen, the FoF Addon renders charts only; fluxen pages use `tiles` for table display. FoF's workspace-level capabilities that are not generic list layout — shared chart/table `selection`/`hover`/`focus`, `shared_filter`, `table_page_scope`, remote paging and cell-edit actions — stay in FoF's workspace/host adapter and are exchanged with the host separately. `tiles` owns the local view query; linking a chart and table through shared workspace actions is a host concern, not a `tiles` attribute.
8. **Out of scope for this ADR.** `tree` querying (a hierarchy needs sibling-scoped semantics), remote/server-side sorting or paging, and a complete table editing surface in `tiles`. The closed predicate/sort vocabulary is shared with FoF by specification and test vectors, not by a runtime dependency between the repositories.

## Consequences

- fluxen `tiles` examples and `docs/data-areas.md` gain sort/filter/page behavior for both `d1` and `d2`; existing static `tiles` without a view query are unchanged.
- The FoF Addon table mode remains for the FoF gallery and standalone hosts; fluxen examples (`37.fof.table.yaml`, `walkthrough_fof.py`) move their table surface to fluxen `tiles`, and FoF stops rendering a table in fluxen.
- FoF and fluxen each keep their own implementation of the shared query semantics; parity tests must cover sort order (including null/missing and mixed types), every predicate operator, `like` wildcard/case behavior, page clamping, and `page_size: 0`.
- Implementation will extend the accrete tiles schema/wire with the view query representation and view-state binding; no new component name is introduced.
