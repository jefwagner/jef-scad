# STEP pcurves: the base (2026-12-18, step 0)

Goal `goal-2026-12-18-step-pcurves` (decision 8's base), on `dev` at 82f5b56 (PR #29,
the `gh` extra, after PR #28, gap 4 run 2), measured in the container before any change.

| suite | result | time |
|---|---|---|
| `cargo test --release` | 273 passed, 2 ignored | 3 s (tests only) |
| `pytest` | 3478 passed, 23 skipped, 12 xfailed, 0 failed (JUnit: 3513 tests) | 10 min 50 s |
| `pytest -m grid` | 7646 passed, 742 xfailed, 0 failed (with the mesh check) | 12 min 2 s |
| `python grid_runner.py run --all` | 7646 of 8388 cells pass: clear 1929 of 1956, other 2783 of 3498, out 2934; kinds ok 4200, empty 560, error 3625, mesh 3 | 847 s (not a clean time: builds ran alongside) |

Both bars are 15 minutes. The JUnit results and the per-cell results are kept outside
the tree (`worktree/pcurves-run/base.xml`, `base-grid-pytest.xml`, `base-grid.json`, the
last from a frozen copy of the base package); every code commit is compared with them by
script (`worktree/pcurves-run/compare.py`): no test or cell that passed may fail.

## G-5's cells

24 clear overlaps, all two spheres of radius 0.5 in the `overlap` placement, under the
`none` and `rotate` transforms; each reads back through OCP off its closed form by the
same amount, 1.14e-5 of the operands (2.8e-5 of the lens), over the 1e-6 bar:

| pair | ops | transforms | OCP's error (of the operands) |
|---|---|---|---|
| `sphere:sphere` | union, intersection, a-b, b-a | none, rotate | 1.14e-5 |
| `sphere:rv-arc-on` | union, intersection, a-b, b-a | none, rotate | 1.14e-5 |
| `rv-arc-on:rv-arc-on` | union, intersection, a-b, b-a | none, rotate | 1.14e-5 |

(`rv-arc-on` is a half disc revolved about its diameter: the same sphere.)
