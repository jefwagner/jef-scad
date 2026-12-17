# Unsupervised run: gap 2, a torus against a tilted plane (2026-12-17)

Branch `agent/2026-12-17-gap2-torus-plane` from `dev` (986a569). Goal:
`notes/goal-2026-12-17-gap2-torus-plane.md`. **Status: done.** All 64 clear
cells and all 24 other cells pinned on gap 2 pass; decision 4's special
planes pass at three scales; no regression on either suite at any code commit.

## What was done

- **Step 0** (f81d36c, `notes/gap2-torus-plane-base.md`): the base, pytest 2981
  passed / 34 skipped / 47 xfailed, grid 6327. The 88 cells are box and `ex-line`
  against `torus` and `rv-arc-off` (a half torus), none and rotate: 64 clear
  (32 cross, 32 overlap) and 24 touch.
- **Step 1** (5638570): a plane neither ⟂ nor ∋ a torus's axis is traced by
  `numeric_ssi_cuts` (the torus face first) and exported as an
  `INTERSECTION_CURVE` (decision 3). The fix that made it reach the marcher:
  - `boolean.rs`: pair culling uses `cull_bbox`, a torus face's box from a
    33×33 uv sample (expanded by one spacing), since the stored face box missed
    a half torus's bulge (8 `rv-arc-off` cross cells were culled).
  - Mesher, each with a test through the suites (decision 6):
    - a torus face's uv Delaunay chart is (u·R/r, v), scale-free; the
      R-only chart made slivers at 1e3 that refinement never finished (530 s);
    - `edge_split_metrics` unwraps `v` across ±π, and a chord across the tube
      (midpoint within r/2 of the core circle) splits at its uv midpoint, not at
      an arbitrary projection (the wrong-volume meshes);
    - the mesh builder drops an edge-map entry a Delaunay flip made stale;
    - every edge of a refined curved face is recorded as used, and hole bridges
      avoid used pairs ("mesh edge has more than two incident faces");
    - numeric edges get at least 4 segments ("outer loop has zero area").
  - The 88 xfail lines are deleted. `test_revolve`'s named-error test now uses a
    crossing cylinder (decision 9), and `test_boolean_errors`' two operand-context
    tests run again on an extrusion × torus input with `ValueError` caught
    (decision 9, jef's instruction).
- **Step 2** (bad3053): decision 4's cases. Two fixes:
  - a closed numeric curve whose ends snap to one vertex is contact, not
    "numeric SSI closed curve has no extent" (the outer-equator tangent plane);
  - ear clipping that can only finish on another face's diagonal is retried from
    up to 64 other starts (the Villarceau lune: 3 of 8 ops failed to mesh).
  - A Rust test: a torus minus a tilted half space gives the same b-rep and mesh at
    1 and 1e3 (`cargo test` 252 → 253).
- **Mesh check of the 88 cells** (6e08a4a): the grid doesn't mesh cells. Meshing
  them found 4 (`box:rv-arc-off:a-b:{cross,overlap}:{none,rotate}`) that failed:
  the half torus's cylinder wall is a strip whose diagonals weren't recorded, and
  the torus face's ear clip took one. Every face's triangle edges are recorded
  now. `test_gap2_grid_cell_meshes` meshes 32 such cells.
- **Step 3** (859f607): roadmap, grid report, state, coverage, backlog, AGENTS.md.

## Special cases (decision 4)

`test_gap2_torus_plane::test_special_plane_against_a_torus`: ring torus R 1, r 0.4,
the box on either side of the plane, all 4 ops, scales 1e-3, 1, 1e3; each checks the
solid count, the mesh (watertight, manifold), OCP (valid, solid count) and the
volume against a quadrature oracle.

| case | plane | outcome |
|---|---|---|
| bitangent (Villarceau) | tilt asin(r/R) through the centre | passes (after the ear-clip retry) |
| tangent along a parallel | z = r (the top parallel) | passes: contact, no cut |
| outer equator | ∥ axis at R + r | passes (after the point-contact fix): contact |
| inner equator | ∥ axis at R − r (figure eight, a saddle) | passes |
| tangent at one tilted point | tilt 0.6, tangent | passes: contact |

I read "tangent along the outer and inner equators' parallels" as the top parallel
plus the two planes parallel to the axis tangent at the equators; a plane can't
be tangent along an equator itself. No case ends on a named error or "open
result".

## Tests

- `cargo test --release` 253 passed / 2 ignored; `cargo clippy` and
  `cargo fmt --check` clean.
- `pytest` 3184 passed, 32 skipped, 47 xfailed, 0 failed, 9 min 22 s (base: 2981 /
  34 / 47, 8 min 47 s). Skips went down by the two operand-context tests. The time
  is near the 10-minute bar; `test_gap2_torus_plane` adds about 1 min.
- Grid: 6415 of 8388 (base 6327); no cell regressed; xfail file consistent.
- `git diff 986a569 -- tests/`: `grid_xfail.toml` (88 lines deleted),
  `test_revolve.py` and `test_boolean_errors.py` (decision 9's listed changes),
  and the new `test_gap2_torus_plane.py`. **For jef:** besides decision 4's cases
  and the per-kind tests (convex ring torus, concave grooved washer), that file has
  `test_gap2_grid_cell_meshes`, a regression test for the mesh bug above, built
  from the grid's cell definitions (which it doesn't change). It's a new test, not
  a changed one, but it's outside decision 9's list by its letter.

## For the catalog

- **Cells flipped:** all 88 pinned on gap 2: 64 clear (box / ex-line ×
  torus / rv-arc-off, cross and overlap, 4 ops, none and rotate) and 24 touch.
  None re-pinned. Gap 2 names no cell.
- **Counts:** grid 6327 → 6415 of 8388. Clear overlaps in the matrix 1380 → 1444
  of 1956 (70.6% → 73.8%), 98.4% (1444 of 1468) without the gap cells; other
  placements 2013 → 2037 of 3498 (57.5% → 58.2%), 78.2% without the gaps. What's
  left: gap 4 (1380 cells), G-5 (24), G-6 (527), G-7 (42).
- **Special cases:** all five pass at 3 scales (table above).
- **Mesher changes:** the torus chart R/r; `v` unwrap and the core-chord rule in
  edge splitting; stale edge-map entries; used edges recorded for every face and
  avoided by hole bridges and by ear clipping (with a retry from other starts);
  numeric edges at least 4 segments. **STEP writer:** unchanged; the spiric section
  is an `INTERSECTION_CURVE` like every numeric edge.
- **Kernel:** culling boxes for torus faces; a closed section of no extent is
  contact.
- **Lesson:** the grid checks STEP read-back, not `mesh()`. 4 of 88 newly passing
  cells didn't mesh (backlog, "The grid doesn't mesh its cells").
- **Tolerances:** no global change; new dimensionless constants are in
  `notes/tolerance-audit.md` (the 33×33 cull sample, r/2 core distance, 4
  segments, 64 starts).

## Next steps

- Gap 4 (order items 9, 10), docs (R7), CI wheels (R8a), the release.
- Backlog items from this run: mesh the grid's cells; strip faces meshed after an
  ear-clipped face can't avoid its chords; exact Villarceau circles in STEP.

Spend: not tracked (Claude Code on jef's plan; the goal says to omit it).
