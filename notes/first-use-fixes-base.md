# The first-use fixes: the base

Measured 2026-12-24 on `dev` at `7855962`, in the container, before any change, in a
separate worktree with its own venv. Method: `pre-release-cleanup-base.md`; hash script:
`rename-base.md`.

| What | Result |
|---|---|
| `cargo test --release` | 281 passed, 2 ignored |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean |
| `pytest`, collected | 3804 tests (sorted IDs, sha256 `6168ab9ff7176834`) |
| `pytest`, results | 3781 passed, 23 skipped (sorted `ID outcome` lines, sha256 `5c74a09e5b3cdb0d`) |
| `pytest -m grid`, collected | 8388 cells (sha256 `c3d5459370de423a`) |
| `pytest -m grid`, results | 8383 passed, 5 xfailed (sha256 `3f3c9f58939b91db`) |

These equal the results the pre-release cleanup ended with. The grid's 17 min 47 s isn't a
time check: the work on steps 1 to 5 ran beside it.
