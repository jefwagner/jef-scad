# Run status

- **Run:** unsupervised, 2026-10-18, branch `agent/run-2026-10-18`
- **Goal:** `goal.md` (approved), spend cap $24.00, freeze at $18, stop at $22/$24
- **Starting commit:** `5b6960f` (start of work)
- **Spend baseline:** $0.0130 before M0

## Milestones

| Milestone | State | Commit | Spend | Tests | Notes |
|---|---|---|---|---|---|
| Preflight | done | `5b6960f` | $0.0130 | — | devcontainer, tools, font, branch confirmed |
| M0 skeleton | done | pending | $0.0290 | cargo 1/1, pytest 1/1 | `cargo check/clippy/fmt` clean; `maturin develop` + import works |
| M1 | todo | | | | |
| M2 | todo | | | | |
| M3 | todo | | | | |
| M4 | todo | | | | |
| M5 | todo | | | | |
| M6 | todo | | | | |

## M0 details

- Single crate at repo root, lib `_jefscad`, `cdylib`+`rlib`, `pyo3` optional
  behind the `extension-module` feature.
- `pyproject.toml`: maturin backend, `python-source = "python"`,
  `module-name = "jefscad._jefscad"`, `features = ["extension-module"]`.
- `python/jefscad/__init__.py` re-exports the extension; `tests/test_smoke.py`
  is the first acceptance test.
- Commands run: `cargo fmt --check`, `cargo clippy --all-targets`,
  `cargo test` (1 passed), `uv run maturin develop --features extension-module`,
  `uv run pytest -v` (1 passed), `python -c "import jefscad"`.

## Next action

M1: `linalg` (Point2/Point3/Mat4), `tolerance`, `geom` curves, `path`
persistent builder, `brep` topology + cuboid/extrusion, `mesher`, `export`,
and the Python API surface for cuboid/Path2D/extrude/transforms.
