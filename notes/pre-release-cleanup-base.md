# The pre-release cleanup: the base

Measured 2026-12-24 on `dev` at `1079eb1`, in the container, before any change, in a
separate worktree with its own venv. Method and hash script: `rename-base.md`.

| What | Result |
|---|---|
| `cargo test --release` | 281 passed, 2 ignored |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean |
| `pytest`, collected | 3723 tests (sorted IDs, sha256 `91fdef74150c0c68`) |
| `pytest`, results | 3700 passed, 23 skipped (sorted `ID outcome` lines, sha256 `48dfd0d2a552eb1f`) |
| `pytest -m grid`, collected | 8388 cells (sha256 `c3d5459370de423a`) |
| `pytest -m grid`, results | 8383 passed, 5 xfailed (sha256 `3f3c9f58939b91db`) |
| the sdist | 1,836,035 bytes, 271 files |

The default set ran one file per process, six at a time, in 7 min; the grid then took
14 min 43 s, with light work beside it. The default set's hashes differ from
`rename-base.md`'s only by the one test renamed there.

## What the sdist held

By top-level name, from `maturin sdist` (1.15.0). `PKG-INFO` is maturin's.

| Name | Files |
|---|---|
| `.devcontainer/` | 6 |
| `.github/` | 1 |
| `.gitignore` | 1 |
| `AGENTS.md` | 1 |
| `Cargo.lock` | 1 |
| `Cargo.toml` | 1 |
| `LICENSE` | 1 |
| `PKG-INFO` | 1 |
| `README.md` | 1 |
| `THIRD-PARTY-LICENSES` | 1 |
| `agentkit.toml` | 1 |
| `backlog.md` | 1 |
| `changelog.md` | 1 |
| `examples/` | 5 |
| `notes/` | 118 |
| `pyproject.toml` | 1 |
| `python/` | 5 |
| `scripts/` | 1 |
| `spec/` | 8 |
| `src/` | 34 |
| `tests/` | 79 |
| `todo.md` | 1 |
| `uv.lock` | 1 |
