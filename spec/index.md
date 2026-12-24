# jef-scad — normative specification

This directory is the **sole source of truth** for the jef-scad implementation
(the from-scratch rewrite formerly called jefscad2; the hand-written v1 is at
the tag `archive/v1`).

Read this page first, then the pages it links. `goal.md` controls scope and
process; the spec controls design.

## What is being built

An analytic boundary-representation (b-rep) solid-modeling kernel:

- **Rust core** — geometry, topology, CSG compilation, booleans, meshing, export,
  font outline ingestion.
- **Python API via maturin + PyO3** — CSG authored as ordinary Python, not a DSL.
- **Delayed meshing** — primitives keep exact surfaces until a mesh is requested.
  A circle is a circle (or an exact ellipse) under affine transforms; mesh
  smoothness is a mesh-time parameter.
- **Tolerance-aware booleans** — coincident faces resolved by rule, global
  relative tolerance with an absolute floor.
- **Target application** — a 3D-printable D&D die face with a font glyph engraved
  into one cuboid face.

The design is deliberately **STEP-mappable** (surface taxonomy in
`geometry.md`); **STEP export** (`Node.export_step`, AP242) is implemented
(`meshing-export.md` §6.4). STEP import is out of scope.

## Normative language

- **MUST / MUST NOT** — required for the tier in which it appears. A violation is
  a bug.
- **SHOULD** — expected, but may be deferred if recorded in
  `notes/design-decisions.md`.
- **MAY** — optional.
- “Tier 1/1.5/2/3” refers to the acceptance tiers in `goal.md`.

## Tiers at a glance

| Tier | Content | Spec pages |
|---|---|---|
| 1 (must) | cuboid, Path2D, extrusion, planar + ruled-surface boolean, mesh, STL/OBJ, font glyph, dice | all |
| 1.5 | Path2D and Mesh anywidget viewers | `python-api.md` §8 |
| 2 | cylinder/cone/sphere, revolution, curved SSI, PIS, selection, multi-solid | `geometry.md`, `boolean-ops.md` |
| 3 | torus, constrained NURBS fallback, degeneracy corpus, refinement breadth | `geometry.md`, `meshing-export.md` |

## Repository layout

```
/workspace
├── Cargo.toml                  # root package; [lib] name = "_jef_scad"
├── pyproject.toml              # tracked; maturin build config + pytest config
├── uv.lock                     # tracked
├── src/
│   ├── lib.rs                  # module wiring, public Rust API
│   ├── linalg.rs               # Point2/3, Mat4, vector helpers
│   ├── geom.rs                 # curves, surfaces, pcurves, transforms
│   ├── predicates.rs           # sign / orient2d / orient3d seam
│   ├── tolerance.rs            # Tolerance, fuzzy_eq, ref_scale helpers
│   ├── path.rs                 # PathData persistent contour-set builder + arena
│   ├── brep.rs                 # Context, IDs, topology, side-tables
│   ├── compiler.rs             # CSG node -> Model + SolidSet (primitives, extrusion)
│   ├── pip2d.rs                # 2D point-in-polygon-with-holes
│   ├── dcel.rs                 # half-edge graph + cycle enumeration
│   ├── raycast.rs              # ray vs each surface type
│   ├── pis.rs                  # point-in-solid, trinary
│   ├── boolean.rs              # SSI, splitting, classification, reassembly
│   ├── mesher.rs               # b-rep -> DCEL mesh, refinement
│   ├── quality.rs              # triangle/mesh quality metrics for refinement
│   ├── refine.rs               # constrained Delaunay legalization, refinement
│   ├── solver.rs               # FEM/BEM error estimate -> size-field adapter
│   ├── export.rs               # STL + OBJ writers/readers (readers for tests)
│   ├── step.rs                 # STEP (AP242) export
│   ├── curvefit.rs             # B-spline fit of numeric curves, for STEP only
│   ├── font.rs                 # ttf-parser outline -> Path2D
│   └── py.rs                   # PyO3 bindings
├── python/jef_scad/
│   ├── __init__.py             # re-exports from ._jef_scad + viewers
│   ├── viewers.py              # Tier 1.5 anywidgets
│   └── _jef_scad.pyi           # hand-written stub
├── tests/                      # Python acceptance tests (tier b)
│   └── data/DejaVuSans.ttf
├── examples/dice.py
├── notes/
└── spec/
```

A **single Rust crate** is intentional: one unsupervised run benefits from fewer
build units. Module boundaries above are the design boundary; splitting into
crates is a Tier 3 refactor and is not required.

## Dependencies

- Rust: `pyo3` (optional, `extension-module` feature), `pyo3-stub-gen` (optional),
  `ttf-parser`. Everything else is `std`. No geometry, NURBS, linear-algebra,
  triangulation, or tolerance crate.
- Python: `pytest`, `anywidget`. Jupyter/marimo are environment-provided.
- No PRNG crate. Degeneracy retry uses a fixed deterministic direction sequence.

## Build and test

```bash
cargo check
cargo test
cargo clippy
cargo fmt --check
maturin develop --features extension-module
pytest -v
cargo run --bin stub_gen --features extension-module   # only if stubs are implemented
```

`pyo3` is optional so `cargo test` works without linking Python. Only
`maturin develop` activates `extension-module`.

## Numeric and modeling conventions

- Coordinates are `f64`. No symbolic or arbitrary-precision arithmetic.
- **Predicates return signs only.** They are never fuzzed by tolerance.
- **Tolerance answers closeness only.** It is never used to derive a predicate.
- **Tolerance is global** (`Tolerance { eps_rel, abs_floor }`); **`ref_scale` is
  local** feature size, derived inside each algorithm.
- **Topology is by ID, never by coordinate.** Coordinates are snapped before IDs
  are created; two IDs are never merged because they are close.
- **Python authoring is immutable values.** `Node` and `Path2D` are handles into a
  hidden append-only arena; every operation returns a new handle. There is no
  user-visible `Context` in Tier 1. This is the marimo reactivity contract.
- **Surfaces are analytic** until meshing. Meshing is the only place a surface is
  approximated by facets.
- **Outer loops CCW, inner loops CW** in the surface’s natural uv frame (right-hand
  rule). Face sense flips the outward normal, not the loop winding convention.
- **Curve-global t.** An edge is `(curve, t0, t1)`. A pcurve uses the same
  t-domain. Coedge orientation controls traversal direction only.

## Spec map

- `architecture.md` — crate modules, Context/arenas, b-rep schema, defining vs
  convenience, lifecycle, CSG model, working-copy booleans, invariants.
- `geometry.md` — points, matrices, curves, surfaces, transforms, tolerance,
  predicates, `pip2d`.
- `boolean-ops.md` — SSI, clipping, splitting, DCEL arrangement, coincident faces,
  classification, PIS, shell reassembly, multi-solid, degeneracy.
- `meshing-export.md` — DCEL mesh, triangulation, curved-surface refinement,
  watertight stitching, STL/OBJ.
- `python-api.md` — Python surface, `Path2D`, errors, mesh API, viewers.
- `font-dice.md` — glyph outline ingestion and the dice application.
- `acceptance.md` — tier checklists, test matrix, analytic oracles.

## Reading order for the run

1. This page.
2. `architecture.md` and `geometry.md` before writing any Rust.
3. `acceptance.md` before M0, so the harness matches the contracts.
4. The remaining pages immediately before their milestone.
5. `boolean-ops.md` is the risk concentration; read it twice before M2.

## Glossary

- **b-rep** — boundary representation: topology plus analytic geometry.
- **CSG** — constructive solid geometry: primitives combined by set operations.
- **SSI** — surface–surface intersection.
- **PIS** — point-in-solid, trinary (inside/outside/on-boundary).
- **DCEL** — doubly connected edge list / half-edge graph.
- **pcurve** — the 2D image of an edge in its face’s surface uv domain.
- **ref_scale** — local feature size used to scale the relative tolerance.
- **candidate face** — a cell of the uv arrangement produced by splitting, before
  classification decides whether it survives.
