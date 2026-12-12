# Unsupervised run 5 — 2026-10-19 (contact and loop topology)

**Tier 2, contact and loop-topology gaps closed.** All four planned steps are
green, and the two long-standing gaps — kissing-face union and curve/point
contact — are fixed without a detection pass.

- Branch `agent/run-2026-10-19`, start `f9aede4`, final spend **$5.2147** of
  $11.00.

## What landed

1. **Acceptance page**: contact cases by dimension — `(5,0,0)` volume,
   `(10,0,0)` face, `(10,10,0)` curve, `(10,10,10)` point contact — plus the
   nested-region case.
2. **Nested regions**: `emit_patch_face` was returning only the first face it
   built, so an island inside a hole was created but never joined to the shell.
   It now returns all faces and attaches holes to the innermost containing
   outer. Winding already encodes nesting parity (the 2D pass keeps the region
   on the left), so the >2-loop fallback is gone. Cube minus a square annulus
   (depth 0/1/2) gives 7904, watertight, one solid.
3. **Abutting coplanar neighbours**: merged only when the operands share a
   positive-area patch. Kissing-face union is one solid of 2000 (was `xfail`).
   Anti-aligned abutments are folds and stay separate.
4. **Curve/point contact (§7.5)**: anti-aligned difference re-emits A's
   footprint; anti-aligned intersection emits nothing; step-1 snapping is gated
   on positive-area contact so the two components share no vertex or edge.
   Union is two solids of 2000 total, intersection empty, difference 1000.

## Results

- `(5,0,0)`: union 1500 (1 solid), intersection 500, difference 500.
- `(10,0,0)`: union 2000 (**1 solid**), intersection empty, difference 1000.
- `(10,10,0)` and `(10,10,10)`: union 2000 (**2 solids**), intersection empty,
  difference 1000.
- `cargo test` 64 passed, 0 ignored. `pytest` 66 passed, **0 xfailed**.
  fmt clean, clippy warning-free.

## Surprises

- The 2D winding already carries nesting parity, so "even-odd loop assignment"
  needed no depth computation at all — only the missing `extend` of the face
  list and choosing the innermost containing outer.
- Every failure in this run was the same shape: a boundary piece created twice.
  Gating creation on "reuse an existing edge between these vertices" in all
  three creation paths (splitter, member fallback, synthetic edges) fixed it;
  no weld pass was needed.
- The dimension test needed one non-obvious refinement: merging abutting
  coplanar faces is only valid when the operands already share a positive-area
  patch. Otherwise the merge glues curve- or point-contact solids into a
  non-manifold single shell.

## Next steps

M5.d (native cylinder/cone, uv-grid curved meshing), then the §7.4 curved
extension (surface uv map, seam windows, polyline sampling with exact
provenance), then M6.

## Wiki proposal (not written; wiki read-only)

"Contact is not a special case to detect, it is what the ordinary rule table
produces once abutting coplanar faces are handled and cuts that cannot split a
face are ignored." The practical follow-on: when a boolean result is invalid,
look for a boundary piece that was created twice, not for a wrong classification.
