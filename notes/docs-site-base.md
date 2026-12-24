# The docs site: the base

Measured 2026-12-24 on `dev` at `09e2d88`, in the container, before any change, for
`goal-2026-12-24-docs-site.md`.

| What | Result |
|---|---|
| `pytest`, collected | 4026 tests (sorted `classname::name` lines of the JUnit files, sha256 `0085c913cf4837a5`) |
| `pytest`, results | 4003 passed, 23 skipped (sorted `ID outcome` lines, sha256 `209db93c9d6fa8c0`) |
| `pytest`, time | 12 min 14 s |
| `pytest -m "not slow and not grid"` | 1499 passed, 1 skipped; 1 min 26 s |

The results come from a run split into five parts side by side, in a worktree of its own. The two
times come from plain runs alone on the machine, the same afternoon, on `bea7ae2`: the last code
commit before `09e2d88`, which only changes documents after it.
