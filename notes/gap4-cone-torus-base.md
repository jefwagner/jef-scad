# Gap 4 run 2: the base (2026-12-18, step 0)

Goal `goal-2026-12-18-gap4-cone-torus` (decision 9's base), on `dev` at c01fd12
(PR #27, gap 4 run 1), measured in the container before any change.

| suite | result | time |
|---|---|---|
| `cargo test --release` | 266 passed, 2 ignored (run 1's end, the same tree) | |
| `pytest` | 3312 passed, 23 skipped, 27 xfailed, 0 failed (JUnit: 3362 tests) | 9 min 30 s |
| `pytest -m grid` | 7016 passed, 1372 xfailed, 0 failed | 11 min 42 s |
| `python grid_runner.py run --all` | 7016 of 8388 cells pass: clear 1713 of 1956, other 2369 of 3498, out 2934; kinds ok 3640, empty 478, error 4267, mesh 3 | 676 s |

Both bars are 15 minutes. The JUnit results and the per-cell results are kept
outside the tree (`worktree/g4r2-run/base.xml`, `base-grid-pytest.xml`,
`base-grid.json`); every code commit is compared with them by script: no test
or cell that passed may fail.

## The 708 run-2 cells

All are under the `scale` transform (1, 1.3, 0.7). What each needs: the
elliptic cone (`cone`, `rv-angled`), the elliptic torus (`torus`,
`rv-arc-off`), and decision 4's affinely coaxial rule (a placement where both
shapes are revolved about one axis: `touch`, `equal-radii`, `contained`,
`coincident`, `same` between two revolved shapes).

| needs | clear | other | cells |
|---|---|---|---|
| cone | 184 | 188 | 372 |
| cone + coaxial | | 130 | 130 |
| cone + torus + coaxial | | 32 | 32 |
| torus | 32 | 32 | 64 |
| torus + coaxial | | 110 | 110 |
| all | 216 | 492 | 708 |

By placement: overlap 108 and cross 108 (all clear); touch 176, equal-radii
120, contained 108, coincident 76, same 12 (all other).

By pair (clear, other): `box` × `cone` 20 (8, 12), × `rv-angled` 20 (8, 12),
× `rv-arc-off` 16 (8, 8), × `torus` 16 (8, 8); `cone` × `cone` 27 (8, 19),
× `ex-arc`, `ex-cubic`, `ex-line`, `ex-quad` 20 each (8, 12), × `rv-angled`
24 (8, 16), × `rv-arc-off` 8 (0, 8), × `rv-arc-on` 20 (8, 12), × `rv-par`
and `rv-perp` 24 each (8, 16), × `torus` 8 (0, 8); `cylinder` × `cone` and
× `rv-angled` 24 each (8, 16), × `rv-arc-off` and × `torus` 8 each (0, 8);
`ex-arc`, `ex-cubic`, `ex-line`, `ex-quad` × `rv-angled` 20 each (8, 12);
`ex-line` × `rv-arc-off` 16 (8, 8); `rv-angled` × `rv-angled` 27 (8, 19),
× `rv-arc-off` 8 (0, 8), × `rv-arc-on` 20 (8, 12); `rv-arc-off` ×
`rv-arc-off` 11 (0, 11); `rv-arc-on` × `rv-arc-off` 8 (0, 8); `rv-par` and
`rv-perp` × `rv-angled` 24 each (8, 16), × `rv-arc-off` 8 each (0, 8);
`sphere` × `cone` and × `rv-angled` 20 each (8, 12), × `rv-arc-off` and
× `torus` 8 each (0, 8); `torus` × `ex-line` 16 (8, 8), × `rv-angled`,
`rv-arc-off`, `rv-arc-on`, `rv-par`, `rv-perp` 8 each (0, 8), × `torus` 11
(0, 11).
