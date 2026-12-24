# The shared edges: the base

Measured 2026-12-24 on `dev` at `9a1d646`, in the container, before any change, in a separate
worktree with its own venv. Method: `pre-release-cleanup-base.md`; hash script:
`rename-base.md`.

| What | Result |
|---|---|
| `cargo test --release` | 281 passed, 2 ignored |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean |
| `pytest`, collected | 3935 tests (sorted IDs, sha256 `5b6ba85b3929dac7`) |
| `pytest`, results | 3912 passed, 23 skipped (sorted `ID outcome` lines, sha256 `3b984884ced47387`) |
| `pytest -m grid`, collected | 8388 cells (sha256 `c3d5459370de423a`) |
| `pytest -m grid`, results | 8383 passed, 5 xfailed (sha256 `3f3c9f58939b91db`) |

`pytest` ran three times over at once, by a mistake in the script that was to split it; the
three runs agree.

The times (18 min 51 s and 17 min 22 s) aren't a time check: other work ran beside them.

## The survey

`tests/first_try_survey.py` on the same code. `--set first` is the survey as it was;
`--set turned` is new: the survey's round pairs with the second solid turned about its own
axis by 0.7 and by π/2, round-ended rods, and stacked and equal-wall cylinders.

| Set | Right | Wrong |
|---|---|---|
| `first` (588) | 489 | 99 |
| `turned` (764) | 483 | 281 |

The first set's 588 results equal those the goal quotes.
