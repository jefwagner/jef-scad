# Checks after absorbing jefscad2 (2026-12-12)

On `absorb-jefscad2` after Part 2's commits, in v1's container (hand-written,
Python 3.12.3). Brief: `notes/from-control/brief-2026-12-12-absorb-jefscad2.md`,
Part 2 item 6. Baseline: jefscad2's last run (`notes/run-status.md`, 2026-11-26).

| Check | Baseline | Result |
|---|---|---|
| `cargo test` | 222 passed / 2 ignored | 222 passed / 2 ignored |
| `maturin develop --features extension-module` | — | builds (release profile), installs as editable |
| `pytest` | 2448 collected: 0 failures, 22 xfailed, 8 xpassed, 42 skipped | 2376 passed, 42 skipped, 22 xfailed, 8 xpassed (2448), 3 min 41 s |

No difference from the baseline.

Setup before the checks: the container's `.venv` was v1's, without `anywidget`
and others the merged `uv.lock` pins, so it was synced first with
`uv sync --locked --no-install-project` (93 installed, 76 removed); the
extension then came from `maturin develop`, as the brief names it.
