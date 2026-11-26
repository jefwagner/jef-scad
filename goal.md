# Approval status

**Approved.**
2026-11-25 20:10 local time
jef

Branch: `agent/non-uniform-scale` (create it from `main` before the first commit
if it does not exist). Work on this branch. Do not merge to `main`; push the
branch.

Budget (Claude Code on jef's Pro plan — dollar spend is not observable; see
`AGENTS.md` → Budget): **7 ordered steps, at most 16 commits, at most 4.5 hours
wall-clock** from the recorded start time. Do not use `~/tools/spend.py`.

# Goal

Make `scale(sx, sy, sz)` work on the shapes users draw: extrusions (including
glyphs and arc/rounded profiles) and cylinders, so that an oval boss, a stretched plate with rounded ends or a flattened
cylinder can be built and take booleans. Today `node.scale(2, 1, 1)` on an
extrusion or a cylinder fails with
`non-uniform scale of an extrusion is not supported before Tier 3` /
`non-uniform scale of a curved primitive is not supported before Tier 3`
(`src/compiler.rs`: `build_extrusion`, `uniform_frame`). Only cuboids and convex
hulls accept a non-uniform scale (a hull is re-hulled from its transformed
points; a cuboid stays a cuboid).

The spec's plan (`spec/geometry.md` §3.6): a non-uniformly scaled cylinder is a
linear extrusion of an **ellipse**. That needs an elliptical-arc profile segment
(`Path2D` has line, circular arc, quadratic and cubic Bézier only) and the
machinery the circular arc wall got last month (`ProjectSurface::ArcWall`, plane
× arc wall, strip meshing of partial-height walls).

Scope: **axis-aligned scale of extrusions and cylinders** (the scale axes are the
profile's own x, y and the extrusion direction z of the node's frame — i.e. what
`node.scale(sx, sy, sz)` means before any rotation of the node, and also after a
rotation when the node's frame is rotated: the composed transform must be a
rotation times a diagonal scale). A shear in disguise (a non-uniform scale applied
*after* a rotation about a non-axis, giving an ellipse not aligned with the
profile axes) must give a clear `Unsupported` error naming what is missing, not a
wrong solid. A sphere, a cone or a revolved shape under a non-uniform scale needs
a new quadric (ellipsoid, elliptic cone) and stays unsupported with a clear
message — that is a separate, larger run.

# Starting state

- `/workspace`, branch from `main` (`3cd56b9`). Baseline: `cargo test` 200 passed
  / 2 ignored; `cargo test --features extension-module --lib` 207 / 2; `pytest`
  985 collected = 961 passed / 24 xfailed (~1m40s: the extension is built
  optimised since `pyproject.toml` sets `profile = "release"`; the first
  `uv run maturin develop --features extension-module` takes ~35 s); fmt and clippy
  clean. Re-measure and record numbers and the start time (`date`) in
  `notes/run-status.md`.
- Read first: `notes/coverage/` (README, 01, 02, 03), the run reports
  `notes/unsupervised-2026-11-25-arc-extrusion.md` (how arc walls were built: the
  reversed-parameter bottom edge, `ArcWall`, strip meshing) and
  `notes/unsupervised-2026-11-25-curved-curved.md`, `notes/design-decisions.md`
  (arc mirroring), `spec/geometry.md` §3.6 and §6, `spec/boolean-ops.md` §3.2
  (plane × arc wall).
- Relevant code (search by name; lines drift):
  - `src/compiler.rs`: `build_extrusion`, `build_extrusion_impl`, `uniform_frame`,
    `orthogonal_frame`, `build_cylinder_exact`, `build_cone_exact`,
    `build_sphere_exact`, `map_curve_to_3d`, `mirror_v` and the bottom-edge
    construction for arcs.
  - `src/linalg.rs` (`Mat4::uniform_scale`, `axis_x/y/z`), `src/py.rs`
    (`TransformOp::Scale`, `compile_node_uncached`, the compile cache keyed by
    (id, transform bits)).
  - `src/path.rs` (`PathData`, segments, `scaled`), `src/geom.rs` (`Curve2`,
    `Arc2`, `Profile2`, `Curve3`, `Arc3`, `Ellipse3`, `ProjectSurface::ArcWall`,
    `Extrusion`), `src/boolean.rs` (`plane_arc_wall_cuts`,
    `plane_extrusion_cuts`, `project_to_surface`), `src/mesher.rs`
    (`try_mesh_strip`, the trimmed-arc-wall refinement), `src/raycast.rs`,
    `src/numeric.rs` (closest point / normal on extrusion walls), `src/brep.rs`
    (pcurve consistency, winding).
- Debugging aids: `JEF_DEBUG=1` (candidate classification, `CUT`, `SPLIT`,
  `CYCLES`, `PLPL`, `BRANCH`), `JEF_DEBUG_DCEL=1` (payload edges and cycles),
  `JEF_DEBUG_ORIENT=1`, `JEF_DEBUG_MESH=1` (mesh faces and triangles at a pole).
- The spec in `spec/` is normative; the original jefscad repo is unavailable.
- Scale rules (`spec/boolean-ops.md` §11.1): tolerances relative to the geometry,
  per-axis uv tolerances, dimensionless thresholds never multiplied by a length,
  angles never used as lengths; unit-scaled uv for any ranking or distance on an
  angular chart. New code must follow them; every new case must also pass at 1e-3
  and 1e3.

# Required reading

`AGENTS.md`, `notes/coverage/*`, `notes/remaining-work.md` (track 5),
`notes/design-decisions.md`, the two run reports above, `spec/geometry.md`
(§3.6, §6), `spec/boolean-ops.md` (§3.2, §5–7, §11.1),
`tests/test_plane_arc_extrusion.py`, `tests/test_primitives.py`.

# Steps (do in order; each ends with a green, committed tree)

Green means: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
`cargo test --features extension-module --lib`, and, after
`uv run maturin develop --features extension-module`, `pytest -v` all pass
(existing xfails may stay). New tests expected to fail until a later step are
marked `xfail`/`#[ignore]` with a reason naming that step and un-marked in it.

## Step 1 — Probes and failure matrix (tests first, no kernel changes)

New `tests/test_non_uniform_scale.py`, with analytic expected volumes (1% curved
tolerance), watertight + manifold + `num_solids`, and the *desired* behaviour:

- **Should work** (xfail today with the observed error): scaled extrusion of a
  polygon, of a rounded rectangle and stadium (arc profiles), of a glyph; a cylinder
  scaled `(2, 1, 1)`, `(1, 3, 1)`, `(1, 1, 2)`, `(2, 3, 4)`; a rotated cylinder or
  extrusion then scaled / scaled then rotated (diagonal scale composed with a
  rotation about z and about the axes); a full ellipse from `scale`; a scale of a
  boolean *operand* before the boolean (the usual pattern; a scaled boolean
  *result* is a separate existing limitation, "transform of a boolean result is
  not implemented", note it, do not fix it).
- **Must give a clear error, not a wrong solid**: non-uniform scale of a sphere,
  a cone; a rotated non-axis-aligned non-uniform scale of a cylinder; reflection
  (negative scale) of an extrusion. Assert the error text names the missing piece.
- **Controls that work today**: cuboid and hull non-uniform scale, uniform scale
  of everything.

Write the table case → error in `notes/run-status.md`, grouped by root cause.
Update the ❓/❌ cells in `notes/coverage/02-primitives-transforms.md` with the
probe results.

## Step 2 — Elliptical-arc profile segment

Add an elliptical arc to `Path2D` (`ellipse_arc_to(cx, cy, rx, ry, rotation,
start, end)` or the shape you judge best consistent with `arc_to`; document it)
and the geometry under it: a `Curve2`/`Profile2` variant (or an `Arc2` generalised
with a second radius and an axis angle — choose the least invasive, say why in
the run report), its `Curve3` counterpart for the cap edges (`Ellipse3` /
`Arc3` generalisation), `eval`, `dt`, `bbox`, `closest_point`, `reversed`,
`subcurve`, 3D lift (`map_curve_to_3d`), the reversed-parameter bottom edge used
for arcs (the mirror problem: `Curve2::Arc` cannot express `t → -t`), the winding
and nesting tests in `path.rs`, and the wall's face sense for clockwise segments.
Build, mesh and validate an extrusion of an elliptical profile (a full ellipse
from two arcs, a half ellipse, an ellipse with a hole): volume `π a b h`,
watertight, rotate / uniform scale work. Un-xfail what this fixes.

## Step 3 — Non-uniform scale of extrusions and cylinders

In the compiler: a node's accumulated transform that is a rotation times a
positive diagonal scale (decompose the matrix; check orthogonality of the
columns, the existing `orthogonal_frame` does part of it) is applied to an
extrusion by scaling its *profile* by `(sx, sy)` — each line/Bézier control point
by `(sx, sy)`, a circular arc becomes an elliptical arc, an elliptical arc stays
one — and the height by `sz`; a cylinder becomes the extrusion of a two-arc
ellipse. Anything else (the transform is not rotation × positive diagonal about
the profile axes, a sphere, a cone, a revolved shape) returns `Unsupported` with a
message that names the reason. Edge classification of the vertical edges
(`profile_vertex_class`) must stay right for scaled tangent joins. Un-xfail what
this fixes.

## Step 4 — Plane against an elliptical wall

Extend the plane × arc-wall path to the elliptical wall: the section of a plane
with an elliptic cylinder is an ellipse (or two rulings), clipped to both faces,
with a natural-uv projection for the wall (the elliptical analogue of
`ProjectSurface::ArcWall`, unwrapped angle around the wall's middle) and exact
endpoints on the boundary (`refine_to_boundary` handles circular and straight
boundary edges; extend it to elliptical rim edges). Meshing of partial-height
elliptical walls (strip meshing or the refinement path). Matrix like
`tests/test_plane_arc_extrusion.py`: box through a straight side, a round end,
the middle, tilted and steep cuts, pockets, tool-in-plate (oval slot, oval hole,
oval boss overlapping), at 1, 1e-3, 1e3. Un-xfail what this fixes.

## Step 5 — Elliptical wall against curved surfaces and coincident cases (time-boxed)

Probe an elliptical wall against a sphere, a circular cylinder, a cone and another
elliptical wall: expected result is a clean `unsupported surface pair` (as for the
circular arc wall); record the table. Check the coincident cases that the circular
case already supports (stacked equal elliptical extrusions: union, intersection,
difference; an oval boss on a plate: the footprint rules of `spec/boolean-ops.md`
§7.6 apply to any planar face with a curved outline; the rim weld
`weld_equal_rims` and `edge_trace_on_surface` know only `Arc3`/`Line3` edges):
extend them to the elliptical rim if cheap. Two attempts per sub-problem; what
stays failing remains `xfail` with a diagnosis.

## Step 6 — Scale checks and end-to-end examples

Run every case from Steps 3–5 at 1e-3 and 1e3 (volume `s³` for a uniform change
of units; the *anisotropy* is already in the case) and a few over 1e-6 … 1e6
(`tests/test_scale_curved.py`). Fix scale-dependent failures as mixed-unit bugs
(§11.1), not with epsilons. End-to-end: a stretched plate with rounded ends and an
oval hole; a flattened cylinder boss on a cuboid with a label engraved on the
cuboid face next to it; a dice body (hull) with an oval boss unioned onto a face.

## Step 7 — Docs, notes, report

- `spec/geometry.md`: the elliptical segment and the non-uniform scale rule (what is
  supported, what gives which error); `spec/boolean-ops.md` §3.2: the elliptical
  wall section; `spec/python-api.md`: `scale` semantics and the new path method.
- `notes/coverage/` (01 path→surface rows, 02 transform×solid table, 03 pair
  table, README gaps), `notes/remaining-work.md`, `notes/tolerance-audit.md` if
  thresholds changed, `notes/run-status.md`, and a run report
  `notes/unsupervised-<date>-non-uniform-scale.md` (what changed, matrix
  before/after, decisions, stalls, open items, suggested next work).
- Python type stubs / docstrings for the new method if the repo has them.
- Final full green check; push the branch; send the summary email.

# Definition of done

- The Step 1 "should work" cases pass except those explicitly documented as still
  unsupported (each an `xfail` with error text and a one-line diagnosis); at
  minimum: a cylinder scaled `(a, b, c)` and a polygon / rounded-rectangle
  extrusion scaled non-uniformly build, mesh and take a box through the middle and
  a pocket.
- The "must give a clear error" cases give errors that name the missing piece.
- No previously passing test regresses; the new cases pass at 1e-3 and 1e3.
- fmt and clippy clean; docs and notes updated; branch pushed; summary email sent.

# Non-goals

- Ellipsoid, elliptic cone or any new quadric; NURBS fallback; revolve and torus.
- Shear or reflection support; scaling a boolean *result*.
- Elliptical wall against curved surfaces beyond a clean error (Step 5 is a probe).
- Tangent-section contact, curved outline algebra for partial overlap, STEP export.
- Viewer changes; Python API changes other than the new path method and error
  messages; performance work.

# Constraints

- Follow `AGENTS.md` (unsupervised mode, stall rule: two failed attempts at the
  same sub-problem → record in `notes/` and move on). Keep the tree green and
  commit after each step; commit style is a short summary plus a body, ending
  with the Claude co-author line.
- Do not merge to `main`; do not rewrite history; do not touch `.devcontainer/`.
- If a usage or rate limit message appears, stop starting new work, commit, and
  send the summary email immediately.

# Stop and report

Stop when all steps are done, the budget is exhausted, or work is blocked. Write
`summary-email.txt` (what was done, what was learned, current state, next steps,
budget consumed: steps, commits, wall-clock) and send with
`msmtp -t < summary-email.txt` to jefwagner@gmail.com, subject
`[jefscad2] unsupervised run <date> — non-uniform scale`. Do not commit
`summary-email.txt`.
