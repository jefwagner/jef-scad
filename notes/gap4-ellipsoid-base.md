# Gap 4 run 1: the base (2026-12-18, step 0)

Goal `goal-2026-12-18-gap4-ellipsoid` (decision 9's base), on `dev` at 0d2e40c
(PR #26, the grid's mesh check), measured in the container before any change.

| suite | result | time |
|---|---|---|
| `cargo test --release` | 254 passed, 2 ignored (the grid-mesh-check run's end, the same tree) | |
| `pytest` | 3199 passed, 32 skipped, 47 xfailed, 0 failed (JUnit: 3278 tests) | 9 min 58 s |
| `pytest -m grid` | 6413 passed, 1975 xfailed, 0 failed | 10 min 18 s |
| `python grid_runner.py run --all` | 6413 of 8388 cells pass: clear 1442, other 2037, out 2934; kinds ok 3105, empty 410, error 4871, mesh 2 | 606 s |

The times ran beside the run's first Rust builds (`cargo build`, `cargo test`
of step 1), so they are high: the grid-mesh-check run measured 8 min 19 s for
`pytest -m grid` and 506 s for the runner. Both bars are 15 minutes.

The JUnit results and the per-cell results are kept outside the tree
(`worktree/g4-run/base.xml`, `base-grid.json`); every code commit is compared
with them by script: no test or cell that passed may fail.

## The 1380 gap-4 cells by decision 11's sets

All are under the `scale` transform (1, 1.3, 0.7).

| set | clear | other | cells |
|---|---|---|---|
| required: an ellipsoid shape (`sphere`, `rv-arc-on`) with `box` or `ex-line`; `rv-par` or `rv-perp` with `box`, `ex-line`, `cylinder`, `ex-arc`, `ex-quad`, `ex-cubic`, `rv-par`, `rv-perp` | 152 | 238 | 390 |
| allowed: an ellipsoid shape with a curved surface (`cylinder`, `ex-arc`, `ex-quad`, `ex-cubic`, `rv-par`, `rv-perp`, another ellipsoid shape) | 120 | 162 | 282 |
| the rest (run 2): every pair with `cone`, `rv-angled`, `torus` or `rv-arc-off` | 216 | 492 | 708 |
| all | 488 | 892 | 1380 |

By pair, the required set: `box` × `sphere` 16, × `rv-arc-on` 16, × `rv-par`
20, × `rv-perp` 20; `ex-line` × `sphere` 16, × `rv-arc-on` 16, × `rv-par` 20,
× `rv-perp` 20; `rv-par` and `rv-perp` each × `cylinder` 24, × `ex-arc`,
`ex-quad`, `ex-cubic` 20 each; `rv-par` × `rv-par` 27, × `rv-perp` 24,
`rv-perp` × `rv-perp` 27. The allowed set: `sphere` and `rv-arc-on` each ×
`cylinder` 20, × `ex-arc`, `ex-quad`, `ex-cubic` 16 each, × `rv-par` 20,
× `rv-perp` 20; `sphere` × `sphere` 23, × `rv-arc-on` 20, `rv-arc-on` ×
`rv-arc-on` 23.
