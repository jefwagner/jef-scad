# Flush unions: the base

What the kernel did before the run of 2026-12-24 (`goal-2026-12-24-flush-unions.md`), at `e6e5966`, the
tip of `dev`. Measured in a separate worktree. Other work ran beside it, so its times mean nothing; those
of the docs-site run, on the same source, are 13 min for `pytest`, 7.5 for the grid, 88 s for the fast set.

| Check | Base |
|---|---|
| `cargo test --release` | 283 passed, 2 ignored |
| `pytest` | 4022 passed, 23 skipped |
| `pytest -m grid` | 8387 passed, 1 xfailed |
| `pytest -m "not slow and not grid"` | 1512 passed, 1 skipped (a subset of `pytest`) |
| `first_try_survey.py --set first` | 588 of 588 right |
| `first_try_survey.py --set turned` | 764 of 764 right |
| `shared_edge_sweep.py --count 200` | 6397 of 6400 right |

`tests/flush_union_sweep.py --count 375`, 3000 models, six results each:

| | Right | Wrong without an error |
|---|---|---|
| **all** | **10400 of 18000** | **7** |
| union, base first | 1611 of 3000 | 2 |
| union, base last | 2012 of 3000 | 0 |
| union, shuffled | 1979 of 3000 | 1 |
| base - parts | 1586 of 3000 | 2 |
| parts - base | 1606 of 3000 | 0 |
| intersection | 1606 of 3000 | 2 |
| *one box* | 2243 of 2250 | 0 |
| *floor and wall* | 1136 of 2250 | 3 |
| *not flush* | 2228 of 2250 | 0 |
| *stacked* | 749 of 2250 | 0 |
| *end to end* | 1415 of 2250 | 0 |
| *wall on floor* | 802 of 2250 | 4 |
| *T* | 1311 of 2250 | 0 |
| *box corner* | 516 of 2250 | 0 |

The seven wrong ones come from two models, `floor and wall` 209 and `wall on floor` 122: a part's volume
is missing from the union, or not cut, with no error.
