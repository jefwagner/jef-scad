# Unsupervised run 3 — 2026-10-19 (M5.c coplanar-group pass)

**Tier: 1.5 accepted, M5 partial.** M5.c is not complete. The spec change
(§7.1/§7.3) and the 2D outline algebra landed; the 3D wiring is blocked and
reverted.

- Branch `agent/run-2026-10-19`, start `e9055d3`, approved goal at `fffe53f`.
- Spend at stop: **$4.8497** of $10.00 (freeze $8.50, stop $9.25). Stopped on
  context, not budget.

## What landed

1. `spec/boolean-ops.md` §7.1 restated as outline algebra (union / intersection
   / difference / symmetric difference), intersection split by alignment with
   the anti-aligned case emitting no face, and §7.3 defining the coplanar-group
   pass (2D region, one face per group, crossings computed once in uv).
2. `src/coplanar.rs`: union / intersection / difference / symmetric difference of
   footprints in one plane's uv, boundary half-edges classified by the predicate
   on their left side so holes fall out naturally; collinear outlines split and
   deduped. Six tests including the §7.3 reference checks and the flush-style
   contained case.
3. Spec arithmetic fix: `A \ B` for the offset unit squares is 0.5, not 1.0.

## What is blocked

Wiring a group region back into b-rep coedges. The regions are right — cube
minus a box with a coincident top cap gives 7640, watertight and manifold, and
the offset-cube difference yields the expected six faces — but vertex/edge
identity across the two operands defeats the mapping: A's split vertex at a
crossing and B's corner are two vertices at one point, so a region segment
either matches no edge or matches one whose parameterization disagrees with the
attached pcurve. Three attempts (vertex-pair lookup, snapped splitting,
proximity weld with orientation and pcurve reversal) each moved the failure.

## What works / what does not

- Works: Tier 1 and 1.5 unchanged; curved primitives, cube−cylinder, cylinder
  cut in two, selection operators; the new 2D outline algebra.
- Does not work: union/intersection of partially overlapping solids. The two
  Python tests stay `xfail(strict=True)`, the two Rust tests stay `#[ignore]`d.
  Nothing was weakened or deleted.

## Tests

- `cargo test`: 58 passed, 0 failed, 2 ignored.
- `pytest`: 57 passed, 2 xfailed.
- `cargo fmt --check` clean; `cargo clippy --all-targets` warning-free.

## Next step (the fix that is actually needed)

Give the group pass a **canonical vertex/edge table** it owns: assign each
unique 3D point one vertex exactly once, register every boundary segment as an
edge in that table (splitting existing member edges once, deterministically),
then build all coedges from the table with explicit orientation and a
full-domain pcurve. Replace the current per-segment lookups against mutable
global state. Then remove the xfails/ignores and add the kissing-cube cases.

## Wiki proposal (not written; wiki read-only this run)

A lab note would say: the coplanar patch-matching problem is not geometric but
an identity-management problem; 2D region algebra is easy, and the cost lives in
agreeing which vertex and edge each boundary piece is, across two operands that
were built independently.
