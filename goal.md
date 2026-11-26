# Approval status

**Approved**
2026-11-26 09:30 local time
jef

Branch: `agent/step-export` (create it from `main` before the first commit if it
does not exist). Work on this branch. Do not merge to `main`; push the branch.

Budget (Claude Code on jef's Pro plan — dollar spend is not observable; see
`AGENTS.md` → Budget): **6 ordered steps, at most 14 commits, at most 3 hours
wall-clock** from the recorded start time. Do not use `~/tools/spend.py`.

# Goal

Add **STEP export** of a compiled `Node`: `node.export_step(path, units="mm")`,
writing an ISO 10303-21 file in the **AP242** schema that a CAD tool (FreeCAD,
Fusion, OpenCascade) reads as one or more exact solids with their analytic surfaces —
planes, cylinders, cones, spheres, tori, linear extrusions of lines / circles /
ellipses / Bézier curves — not as a mesh. Today only STL and OBJ exist
(`export_stl`, `export_obj`, `src/export.rs`); `spec/index.md` still says STEP is out of
scope. Decisions made with jef:

- **Schema: AP242** (`AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF`, edition-1 OID
  `{ 1 0 10303 442 1 1 4 }`). Advanced B-rep: `ADVANCED_BREP_SHAPE_REPRESENTATION`
  with `MANIFOLD_SOLID_BREP` (and `BREP_WITH_VOIDS` for a solid with inner shells).
- **Units: millimetres by default**, written as `SI_UNIT(.MILLI., .METRE.)` with plane
  angle in radians and solid angle in steradians. The kernel is unit-free: **`units` only
  labels the numbers, it never scales them**. Accept `"mm"` (default), `"cm"`, `"m"`,
  `"in"`; anything else is `ValueError`.
- **Entry point: `Node.export_step` only** (no `Mesh` exporter): the point of STEP is
  the analytic geometry.
- **Anything not representable gives a named error** (`ValueError` from
  `Unsupported(...)`) naming the entity; never an approximation, never a skipped face.
  The only entity of the current b-rep that cannot be written exactly is the **numeric
  curved-curved intersection curve** (`Curve3::Numeric`, e.g. the edges of a Steinmetz
  solid); it gives `Unsupported("STEP export of a numeric intersection curve (<surface
  kinds>)")`. Everything else has an exact STEP counterpart (below).

Colors (`Face.color`) are written as styled items. Names: the product name defaults to
`"jefscad"`; `export_step(path, units="mm", name=None)`.

# Mapping (the contract; check each row against ISO 10303-42 / AP242 and fix this
table in `spec/geometry.md` / `spec/meshing-export.md` where the file proves it wrong)

| Kernel | STEP |
|---|---|
| `Vertex` | `VERTEX_POINT` of a `CARTESIAN_POINT` |
| `Curve3::Line`, `SsiKind::Line` | `LINE` (point, `VECTOR` of `DIRECTION` and magnitude) |
| `Curve3::Arc` | `CIRCLE` on an `AXIS2_PLACEMENT_3D` (centre, `axis`, `ref_dir`) |
| `SsiKind::Ellipse` | `ELLIPSE` (semi_axis_1 = `a`, semi_axis_2 = `b`, placement from `normal`, `ref_dir`) |
| `Curve3::Quad` / `Cubic` | `B_SPLINE_CURVE_WITH_KNOTS` degree 2 / 3, clamped uniform knots `(0 0 0 1 1 1)` / `(0 0 0 0 1 1 1 1)` (Bézier) |
| `Curve3::Numeric` | **named error** |
| `Edge` | `EDGE_CURVE(v0, v1, curve, same_sense)`; an edge on a sub-range of a curve is the trimmed curve between its two vertices; `same_sense` false when the edge's parameter runs against the curve's |
| `CoEdge` | `ORIENTED_EDGE(edge, orientation)` |
| `Loop` | `EDGE_LOOP`; outer → `FACE_OUTER_BOUND`, inner → `FACE_BOUND` |
| `Face` | `ADVANCED_FACE(bounds, surface, same_sense)`; `same_sense` = `Aligned` (the surface's natural normal is the outward normal) — **verify the natural normal of each STEP surface type against the kernel's `du × dv`** |
| `Surface::Plane` | `PLANE` on `AXIS2_PLACEMENT_3D(p0, normal, u_dir)` |
| `Surface::Extrusion` with a `Line` profile | `PLANE` (it is planar) |
| `Surface::Extrusion` with an `Arc` profile | `CYLINDRICAL_SURFACE` (radius, axis = `dir`, ref along the profile's origin) |
| `Surface::Extrusion` with `Ellipse` / `Quad` / `Cubic` | `SURFACE_OF_LINEAR_EXTRUSION(swept_curve, extrusion_axis)` with the profile as an `ELLIPSE` / B-spline in 3D |
| `Surface::Cylinder`, `Cone`, `Sphere`, `Torus` | `CYLINDRICAL_SURFACE`, `CONICAL_SURFACE` (radius at the placement = 0 at the apex, semi_angle = half angle), `SPHERICAL_SURFACE`, `TOROIDAL_SURFACE` (major, minor) |
| `Shell` | `CLOSED_SHELL` of the faces |
| `Solid` | `MANIFOLD_SOLID_BREP` (outer shell); with inner shells `BREP_WITH_VOIDS` over `ORIENTED_CLOSED_SHELL(.., .F.)` |
| `SolidSet` | one `ADVANCED_BREP_SHAPE_REPRESENTATION` listing every solid (and the context) |
| face `Color` | `STYLED_ITEM` → `PRESENTATION_STYLE_ASSIGNMENT` → `SURFACE_STYLE_USAGE` → `SURFACE_SIDE_STYLE` → `SURFACE_STYLE_FILL_AREA` → `FILL_AREA_STYLE_COLOUR` → `COLOUR_RGB` (sRGB 0..1 from `Color::rgb01`) |

Topology details that decide whether a CAD kernel accepts the file, to be settled by
the probes and the reader (Step 1) rather than assumed:

- A **seam** coedge pair on a periodic surface is two oriented uses of one edge in the
  same loop: legal in STEP, no special handling.
- **Degenerate edges** (a sphere/cone pole or apex, a zero-length edge: `v0 == v1` and a
  constant curve) are *not* written; the loop closes at the shared vertex. A face whose
  only boundary is a degenerate point (a pole cap) needs a `VERTEX_LOOP`.
- A **full circle edge** (`v0 == v1`, one vertex, `t` spanning 2π) is one `EDGE_CURVE`
  with the same vertex at both ends.
- Reflected / mirrored solids already have outward normals and reversed loops
  (`transform_set`); the export writes the b-rep as it is.
- Real numbers must contain a `.` (`1.`, `0.5`, `1.E-07`); use the shortest
  round-trip form; no `NaN`/`inf` (a named error).

# Starting state

- `/workspace`, branch from `main` (`1648b3c`). Baseline: `cargo test` 213 passed /
  2 ignored; `pytest` 2173 collected, 0 failures, 35 xfailed, 46 skipped, ~5 min (the
  extension is built optimised, `pyproject.toml` sets `profile = "release"`; the first
  `uv run maturin develop --features extension-module` takes ~35 s); fmt and clippy
  clean. Re-measure and record numbers and the start time (`date`) in
  `notes/run-status.md`.
- Read first: `spec/geometry.md` (§2–§6: every surface's `eval`, domain and its stated
  STEP entity), `spec/meshing-export.md`, `spec/python-api.md` (export methods),
  `spec/architecture.md` (b-rep), `notes/remaining-work.md` (track 6), the
  `notes/unsupervised-2026-11-26-*.md` reports (surface conventions: torus, revolve,
  elliptic walls, the transform rule table).
- Relevant code (search by name; lines drift): `src/export.rs` (the STL/OBJ writers,
  `io_err`), `src/py.rs` (`export_stl` / `export_obj` on `PyNode` and compile entry
  points: the new method compiles the node and writes its b-rep, not a mesh),
  `src/brep.rs` (`Context`, `faces_of_set`, `Solid { outer, inners }`, `Loop`,
  `CoEdge`, `Edge`, `Face { sense, color }`), `src/geom.rs` (`Surface`, `Curve3`,
  `SsiKind`, `Ellipse3`, `Profile2`, `Extrusion`), `src/color.rs`
  (`Color::rgb01`), `python/jefscad/__init__.py`.
- **No STEP library is available** and none may be added as a Rust dependency. The
  writer is hand-written. Validation therefore needs an independent reader (Step 5).
  If `uv pip install cadquery-ocp` (OpenCascade bindings) works in this container,
  use it **in a throwaway virtualenv outside the repo** as an extra, optional gate
  (tests that import it are skipped when it is missing; it is never added to
  `pyproject.toml`); if it does not, say so in the report.
- Scale rules (`spec/boolean-ops.md` §11.1): coordinates are written as they are; the
  uncertainty value in the context follows the model size (about `1e-9` of the bounding
  box diagonal, never an absolute floor).

# Steps (do in order; each ends with a green, committed tree)

Green means: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
`cargo test --features extension-module --lib`, and, after
`uv run maturin develop --features extension-module`, `pytest -v` all pass
(existing xfails may stay). New tests expected to fail until a later step are
marked `xfail`/`#[ignore]` with a reason naming that step and un-marked in it.

## Step 1 — A STEP reader and the probes (tests first, no kernel changes)

`tests/step_reader.py` (test helper, pure Python): a small Part-21 parser (header and
`DATA` section: `#id = TYPE(args);`, nested lists, `#refs`, strings, reals, integers,
enumerations `.T.`, `$`, `*`, complex entities `( A() B() )` for B-spline-with-knots
and units) and a checker. Checks, each a function: references resolve; the schema and
header are AP242-shaped; units are millimetre / radian / steradian; every
`ADVANCED_FACE` has an outer bound and a known surface; every `EDGE_LOOP` is closed in
3D (consecutive oriented edges meet at their shared vertex, with `orientation` taken
into account); every `CLOSED_SHELL` is closed (each `EDGE_CURVE` is used exactly twice
over the shell, counting a seam's two uses in one loop); every edge's vertices lie on
its curve and on **both** faces' surfaces (evaluate `PLANE`, `CYLINDRICAL_SURFACE`,
`CONICAL_SURFACE`, `SPHERICAL_SURFACE`, `TOROIDAL_SURFACE`, `SURFACE_OF_LINEAR_EXTRUSION`
at the points: a distance function per surface type); the sampled points of each edge
curve lie on both surfaces; the face normal of the surface at an edge midpoint, with
`same_sense`, points away from the solid (compare with the centroid or with the
kernel's own face normals from `node.faces()`); each `MANIFOLD_SOLID_BREP` has
positive signed volume computed by the divergence theorem over a fine tessellation of
the *STEP* faces (or compare the face-set counts and areas with the kernel's own). The
reader is itself tested on a hand-written minimal AP242 file (a unit cube, written
out in the test) and on three deliberately broken variants (an open shell, a vertex
off its surface, a dangling reference) that its checks must reject.

`tests/test_step_export.py` (all `xfail` until Step 3): the probe corpus —
cuboid, cylinder, cone, sphere, extruded polygon, extruded stadium (circle + line walls),
extruded ellipse, extruded Bézier outline (a glyph: `js.font_text` with an `A`),
revolve (rectangle, half disc, off-axis circle = torus, partial sweep), a box with a
cylindrical bore, a sphere minus a box, a torus groove, two disjoint solids, a solid with
an inner void, the engraved die face (`dice.engrave_on_face`), a mirrored and a
non-uniformly scaled part (the previous run's `transform_set`), a Steinmetz solid
(expected named error), a sphere under a non-uniform scale (existing named error).
For each: `export_step` succeeds or raises the named error; the reader's checks pass;
the solid count, face count and, per face, the surface kind agree with `node.faces()`.
Mark everything `xfail` with `export_step is not implemented`.

## Step 2 — The writer core and geometry entities

`src/step.rs` (new): an entity allocator (`#n`), a Part-21 formatter (reals with a
`.`, escaping of strings, line wrapping not needed), the header
(`FILE_DESCRIPTION`, `FILE_NAME`, `FILE_SCHEMA` with the AP242 identifier), the product
structure (`APPLICATION_CONTEXT`, `APPLICATION_PROTOCOL_DEFINITION` for the AP242
protocol, `PRODUCT`, `PRODUCT_DEFINITION_FORMATION`, `PRODUCT_DEFINITION`,
`PRODUCT_DEFINITION_SHAPE`, `SHAPE_DEFINITION_REPRESENTATION`), the geometric
representation context with the unit entities and the uncertainty (`GLOBAL_UNIT_ASSIGNED_CONTEXT`
and `GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT`), and the geometry: points, directions, vectors,
`AXIS2_PLACEMENT_3D`, `LINE`, `CIRCLE`, `ELLIPSE`, the Bézier `B_SPLINE_CURVE_WITH_KNOTS`
(complex-entity form where required). Rust unit tests on the formatter (every real has a
`.`; ids are unique and sequential; a written circle/ellipse/line evaluated by the
reader's formula equals the kernel's `Curve3::eval` at sampled `t`).

## Step 3 — Topology, surfaces and `Node.export_step`

Vertices, edges (trim and `same_sense`), oriented edges, loops, faces with `same_sense`
(verify the natural normal of every STEP surface type against the kernel: the reader's
face-normal check is the oracle), the surfaces of the mapping table, closed shells,
`MANIFOLD_SOLID_BREP` / `BREP_WITH_VOIDS`, the shape representation, pole and apex
handling (degenerate edges omitted, `VERTEX_LOOP` for a point bound), seams, the named
error for numeric curves, `PyNode.export_step(path, units="mm", name=None)` in
`src/py.rs`, and the Python docs. Un-xfail what this fixes; fix what the reader finds
(this is where most of the work is).

## Step 4 — Colors, names and units

`STYLED_ITEM`s for colored faces (one style per color, shared), `units` handling
(`"mm"`, `"cm"`, `"m"`, `"in"`: the `SI_UNIT` prefix / `CONVERSION_BASED_UNIT` for inches
with the 25.4 mm conversion), the `name` argument, validation of arguments
(`ValueError`), refusing `NaN` coordinates. Tests for each.

## Step 5 — Validation corpus, scales, an independent gate

Run the Step-1 corpus at scales 1e-3, 1, 1e3 (coordinates and the uncertainty scale with
the part, the file stays valid). Add the failure corpus (every named error). If the
optional OCP gate is available, add its tests (read the file, `BRepCheck_Analyzer`
valid, volume and bounding box within 1e-6 relative of the kernel's mesh volume / bbox
for planar parts, 1% for curved), skipped otherwise. Write `notes/step-validation.md`: how
to open an exported file in FreeCAD (`freecadcmd` one-liner that imports and prints
volume and validity) as the manual gate jef runs, and what was and was not checked.

## Step 6 — Docs, notes, report, push, email

Update `spec/index.md` (STEP is in scope now), `spec/meshing-export.md` (the exporter),
`spec/python-api.md` (`export_step`), `spec/geometry.md` (the STEP column of the
surface table, corrected where the files proved it wrong), `notes/coverage/*`,
`notes/remaining-work.md` (track 6: done / open), `AGENTS.md` (status counts, the
build/test list mentions `export_step`), `notes/run-status.md`, and the run report
`notes/unsupervised-<date>-step-export.md` (what changed, corpus before/after,
decisions, what was and was not validated, stalls, open items, suggested next work).
Final green check. Commit, push `agent/step-export`, write `summary-email.txt` (steps,
commits and wall-clock used) and send it with `msmtp -t < summary-email.txt` (subject
"[jefscad2] unsupervised run <date> — STEP export"). Do not commit `summary-email.txt`.
Do not merge to `main`.

# Constraints

- Keep the tree green after every step; commit after each step (more commits
  allowed up to the limit). Commit identity is the bot; message style: short
  summary line plus body.
- Stall rule: after two failed attempts at the same sub-problem, record the
  findings in `notes/`, mark the cases `xfail` with the reason, and move on.
- Never trade correctness for a passing test: an unsupported case must give a named
  error, not a wrong or approximated file. Do not claim CAD interoperability that was not
  checked: report exactly which reader (the in-repo one, the optional OCP) accepted
  which files.
- No new Rust dependencies. No network access except the optional throwaway-venv
  install of OCP.
- Do not change the kernel (booleans, meshing, transforms) in this run unless the reader
  proves a b-rep bug (a loop that does not close, a vertex off its surface); then fix it
  minimally, with a test, and say so in the report.
- Do not change the public Python signatures of existing methods.
- If a usage-limit message appears, stop starting new work, commit, and write the
  summary email immediately.

# Definition of done

- `node.export_step(path, units="mm", name=None)` writes AP242 files for the probe
  corpus (planar, cylindrical, conical, spherical, toroidal, extruded line / arc /
  ellipse / Bézier, revolves, booleans, voids, multi-solid, engraved die, mirrored and
  non-uniformly scaled parts), each passing every check of the in-repo reader, with
  per-face surface kinds, face counts and solid counts agreeing with the kernel.
- The numeric intersection curve, `NaN` coordinates and unknown units give clean
  named errors.
- The reader rejects the three broken fixtures; the corpus passes at three scales.
- If the optional OCP gate could be installed, its checks pass; if not, the report says
  so and `notes/step-validation.md` gives the manual FreeCAD procedure.
- Docs, coverage, the roadmap and the run report are updated; the branch is pushed; the
  summary email is sent; and the final counts are reported honestly, including every
  remaining xfail and open item.
