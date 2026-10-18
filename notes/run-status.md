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
| M1 walking skeleton | done | pending | $0.1185 | cargo 40/40, pytest 15/15 | cube/prism/annulus volumes, STL/OBJ round-trip |
| M2 planar boolean | done | pending | $0.2714 | cargo 46/46, pytest 21/21 | cube−box (axis-aligned and 30° rotated) volume 7875, watertight; containment probes |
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

## M1 details

- Modules: `linalg`, `tolerance`, `predicates`, `geom`, `path`, `brep`,
  `compiler`, `mesher`, `export`, `py`.
- B-rep topology with side-tables, `validate()`, persistent `PathData` builder,
  extrusion topology (caps + one ruled face per profile segment), edge-sample
  reuse for watertight meshing, ear clipping with hole bridging, ruled strip
  triangulation, STL binary/ASCII + OBJ writers and readers (with import weld).
- Python: `Path2D`, `Node` (translate/rotate/scale/mesh/export/num_solids),
  `Mesh`, `cuboid`, `extrude`, `read_stl`, `read_obj`.
- Acceptance: cube 8000, prism 500, annulus 420; STL/OBJ round-trip; exact
  `Path2D` value-semantics test from `acceptance.md`.
- Decision: arc profile segments in extrusions are `Unsupported` in Tier 1
  because the mirrored bottom-cap pcurve needs a parameter-reversing arc
  representation. Lines/quadratics/cubics are supported. Recorded in
  `notes/design-decisions.md`.
- Decision: transform of a boolean/select node is `Unsupported` before M2; the
  Tier 1 acceptance transforms wrap primitives.
- Clippy reports 8 warnings (style), no errors; `cargo fmt --check` clean.

## M2 details

- `pip2d` (even-odd, fixed ray sequence, half-open crossing rule),
  `predicates`, plane–plane SSI, edge–face splitting, per-face uv DCEL with
  cycle enumeration and hole assignment, per-candidate PIS classification,
  shell reassembly, and planar divergence-theorem volume.
- Planar ruled surfaces (extrusion of a line segment, as produced for cuboid
  sides) are treated as planes for SSI; pcurves stay in the face's natural uv.
- Python: `difference`, `union`, `intersection`, `Node.contains`.
- Acceptance: cube − box and cube − rotated box both watertight, volume 7875,
  one solid; containment probes; STL round-trip.
- **Deferred:** union/intersection of overlapping coplanar-faced boxes needs
  Phase 4.5 coincident-face resolution; the M2 tests cover difference and the
  disjoint cases only. This is required again for M3's flush glyph and M5.
- `validate_set` checks only entities reachable from a result set, because the
  working context retains the operands (abandoned structs).

## Next action

M3 (Tier 1): plane–extrusion SSI (isoline and affine cases), glyph font
ingestion with winding normalization, `examples/dice.py`, and the flush
coincident-cap rule.
