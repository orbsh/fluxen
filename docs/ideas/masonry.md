# Masonry — batch-loaded, row-major, no reflow

Status: **idea only**, nothing scheduled. Companion to the `min_column` card wall (ADR 0096): the wall is for bounded, same-shaped cards (an LLM answer with a fixed number of cards); masonry is for infinite feeds where cards differ in height and batches keep arriving.

## The contract

- **Row-major / source order.** Items are appended in their list order; the existing CSS `column-count`/`column-width` trick (column-major fill) is not the contract.
- **No reflow of placed cards.** A new batch is appended after the existing columns' tails; cards already placed keep their column and position. Rebalancing all columns on every append is out of scope.
- **Batch assignment.** Each arrival is a batch. The layout computes where the new batch attaches to the current columns; a probabilistic/heuristic algorithm is allowed, global optimality is not required.
- **Incremental column state.** Per-column statistics must be cheap to update per appended card, not recomputed from all historical cards.

## Starting sketch (from discussion)

Each column keeps two kinds of statistics:

1. The **height distribution** of the cards already in it — standard deviation or a similar dispersion metric — maintained incrementally (e.g. Welford's online `count / mean / M2`).
2. Its **absolute height average** and its **height difference from the average column height** (`current total − mean total`).

For a new batch, compute the batch's standard deviation (and mean), then match each incoming card's deviation from the batch mean against a column whose height difference is close to it. Whether the per-column standard deviation is worth keeping, and whether the incoming side only needs the mean, is still open; the intuition is that a simple height-difference match may be enough.

## Refinement to test first

Let each column `c` hold `total_c` (sum of card heights incl. gaps) and `count_c`; globally `mean = Σ total_c / C` and `offset_c = total_c − mean` (positive = too tall, negative = short). A batch's card heights have mean `μ_b` and deviation `e_i = h_i − μ_b`.

To reduce column spread, a tall card should go to a **short** column, so the cheap greedy score is:

    choose c minimizing |offset_c + e_i|

(if `offset_c` keeps the opposite sign convention, the signs meet the same way — the card's deviation should cancel the column's offset, not match its sign). This is the same intuition as longest-processing-time list scheduling, in input order; it needs only `total_c`, `count_c` and the batch mean. The per-column card-height stddev is probably not needed for height balance — it describes variation inside a column, not how much room it has left; keep it only if a secondary visual metric is wanted. The batch stddev can be used to detect a nearly homogeneous batch (fall back to round-robin) or to scale/tie-break the match; raw `|offset + e|` works without it.

A probabilistic variant is acceptable: score every column, then sample among the best few (or add a small random tie-break) so batches do not produce mechanical patterns. Fixed batch seed is enough for replay if needed.

## Open questions

- **What "row-major" means with uneven heights.** Input/DOM order is column-appended (shortest-column assignment in source order); strict left-to-right visual row order is not meaningful when column tops drift. Decide which one the API promises.
- **Responsive columns.** When the container width changes, the column count changes; does "no reflow" hold across resize (snap to a new batch boundary / keep fixed column count) or is a resize the one allowed relayout?
- **Measuring heights.** Card height may change when an image or a module loads. Existing cards must not move between columns; whether cards below them in the same column shift (natural flow) or heights are reserved before placement needs a rule.
- **Implementation seam.** Not CSS columns (column-major) and not native grid masonry (not a dependable baseline); likely per-card placement in the renderer with measured heights, or a small layout helper whose positions ride existing grid/absolute placement. This is the main cost compared with `min_column`.
- **Interaction with `tiles`.** It would be a separate 1D arrangement (not `fields`/2D, not a different node); `min_column` stays the bounded wall, and any masonry word must reject `fields`, headers, rules and `dir`/`wrap` combinations by the same load-time pattern as `min_column_conflict`.
