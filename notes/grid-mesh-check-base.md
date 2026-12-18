# Grid mesh check: the base (2026-12-18, step 0)

Goal `goal-2026-12-18-grid-mesh-check` (decision 4's first base), on `dev` at
5374dd5 (PR #25, gap 2), measured in the container before any change.

| suite | result | time |
|---|---|---|
| `cargo test --release` | 253 passed, 2 ignored | |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean | |
| `pytest` | 3184 passed, 32 skipped, 47 xfailed, 0 failed (JUnit: 3263 tests) | 9 min 16 s (pytest's own: 554 s) |
| `pytest -m grid` | 6415 passed, 1973 xfailed, 0 failed | 7 min 46 s |
| `python grid_runner.py run --all` | 6415 of 8388 cells pass: clear 1444, other 2037, out 2934; kinds ok 3107, empty 410, error 4871 | 447 s (7 min 28 s) |

The JUnit results and the per-cell results are kept outside the tree for the
run's comparisons (`worktree/mesh-run/base.xml`, `base-grid.json`); every code
commit is compared with them by script: no test or cell that passed may fail.
