# Unsupervised run: print-ready dice (mesh quality, the real d4)

Goal: `notes/goal-2026-12-14-print-ready-dice.md` (control
`dispatch/jefscad/goal-2026-12-14-print-ready-dice.md`, approved by jef
2026-12-14). Branch `agent/2026-12-14-print-ready-dice` from `dev` at
`7ea2ed7`. Agent: Claude Code on jef's plan (no spend tracking; limits are
commits and wall clock). First commit 01:00 UTC, last work about 02:40 UTC:
well inside the 10 h; 8 commits of 30 (this note's count fix included). **Status: done** — the floor on every
die, the target on 30 of 32 (the two misses recorded, as decision 2 allows).

## What was done

### Step 1: mesh quality

1. **Units (`f7b9dae`).** The quality metric was checked against a 3-4-5
   triangle (Rust `right_triangle_metrics` now asserts atan(3/4); new
   `tests/test_angle_units.py` on a 3-4-5 prism). **Before the run the metric
   was radians in Rust (`TriangleQuality::min_angle_rad`) but Python's
   `Mesh.quality()` reported degrees** (`min_angle_deg`, `max_angle_deg`), and
   refinement took degrees (`RefineOptions::min_angle_deg`,
   `Mesh.refine(min_angle_deg=...)`). Now `min_angle` / `max_angle` and
   `min_angle` (radians; default 5π/36 = the old 25°). The earlier notes'
   "minimum angle" values (0.000–0.016°, 0.104–1.613°) were degrees.
2. **Measure (`14e02ec`).** The probe refines each result and reports angles
   in radians, triangle counts, refined closed/manifold/volume, refine stats
   and the times of boolean, mesh and refinement. First table: with the R2–R4
   refiner the floor bound inserted nothing on any die (every circumcenter
   encroached a locked b-rep edge); 4 of 28 runs were above the floor only
   because their Delaunay mesh was; at π/9 two dice ended with a degenerate
   triangle.
3. **Floor (`4cdaa39`).** New opt-in `split_brep_edges`: whole-mesh Ruppert
   refinement (Shewchuk's formulation) whose segment splits use the DCEL's
   `split_edge`, splitting both b-rep faces' triangles at once with the new
   vertex on the b-rep curve, so watertightness holds by construction.
   Concentric shells at acute input corners and the narrow-wedge exemption.
   Refines planes and extrusions only (a cylinder cascaded). Spec decision
   recorded (`notes/spec-decisions.md`) and spec `meshing-export.md` §4.4
   added in the same commit. All 28 runs above the floor.
4. **Target (`994f79c`).** `Mesh.quality(sharp_corner=θ)` implements decision
   2's measure. Locating on curved walls: a point within 2% of an edge's length
   from the shared edge two disagreeing tangent charts bounce between is taken
   as on it (the small d20s then reach π/9). Stall rule: the small d100s
   stopped after two attempts (a uv-chart walk, dropped because it cascaded;
   and this one); π/10 does not help them.
5. **Pin it (`180bc6c`).** `dice.print_mesh` (opt-in; `mesh()` unchanged) and
   `tests/test_dice_refined.py`: the floor, closed/manifold/one solid/volume on
   all 28 standard runs, π/9 pinned on the 26 that reach it.

### Step 2: the real d4 (`ccac224`)

`dice.polytope_vertices`, `vertex_label_layout`, `engrave_vertex_labels`
(`VertexLabelSlot`): each labelled vertex's text on every face around it, in
the face's corner region at that vertex, top towards it, auto-sized to the
region. `tests/test_dice_d4.py` (12 tests: regular/oblique × auto/small engrave
with three glyphs per face; orientation; refined to π/9; errors; the old API).
Probe rows `d4v`; `examples/dice-polytope.py` builds a d4 and uses
`print_mesh`.

### Step 3: docs

`notes/dice-2026-12-print-ready.md` (tables in radians, targets, times),
`notes/mesh-refinement-plan.md` (R7), `notes/remaining-work.md` (Completed;
order now starts at the rotated/mirrored coincident unions), `backlog.md`,
`AGENTS.md` Status, `changelog.md`, `todo.md`.

## Results

| Check | Expect | Result |
|---|---|---|
| `cargo test` | ≥ 231 + new, all pass | 236 passed, 2 ignored (5 new refiner tests) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings | clean (the `extension-module` feature build has one pre-existing lint in `src/py.rs:1170`, unchanged) |
| `cargo fmt --check` | clean | clean |
| `maturin develop`, `pytest` | 0 failed; xfailed ≤ 22 | 2536 passed, 38 skipped, 22 xfailed, 1 xpassed |
| `git diff 7ea2ed7 -- tests/` | decision 7 only | `tests/test_refine.py`: three lines renamed to radians (45 → `math.pi / 4`, 90 → `math.pi / 2`, `min_angle_deg=0.0` → `min_angle=0.0`) plus `import math`; one Rust inline test (`right_triangle_metrics`) gained an assertion. All else new files |
| `rg -n 'deg' src/ python/` | no degree inputs | none; remaining matches are comments, "degenerate", polynomial "degree", and a test's `10f64.to_radians()` |
| refined probe, 32 runs | > π/180; closed, manifold, 1; volume no worse | all 32; volume error ≤ 0.005% (was ≤ 0.006%) |
| new tests | floor, target pinned, d4 | `test_dice_refined.py` (30), `test_dice_d4.py` (12), `test_angle_units.py` (3) |
| `notes/dice-2026-12-print-ready.md` | tables, targets, times | done |

Targets reached: π/9 on all dice and sizes and the 4 real d4s, except d100
regular small (0.197875 rad) and d100 oblique small (0.033783 rad), which reach
the floor (π/10: 0.184181 and 0.033783). No run needed the sharp-corner
exemption. Times: boolean 0.6–3.6 s, mesh ≤ 0.02 s, refinement ≤ 0.1 s.

## Angle audit (decision 3)

Public functions that take or report an angle, Rust and Python:

| Function | Unit before | Now |
|---|---|---|
| `Mesh.refine(min_angle_deg=)` / `RefineOptions::min_angle_deg` | **degrees** | `min_angle`, radians |
| `Mesh.quality()` `min_angle_deg` / `max_angle_deg` | **degrees** (output) | `min_angle` / `max_angle`, radians |
| mesher's coarse-mesh diagnostic `coarse_min_angle_deg` (crate-internal) | degrees | radians |
| `Node.rotate_x/y/z(angle_rad)`, `Node.rotate(axis, angle_rad)`; `Mat4::rotation_*` | radians | unchanged |
| `revolve(path, angle_rad)` | radians | unchanged |
| `Path2D.arc_to(..., start_rad, end_rad)`, `ellipse_arc_to(..., rotation, start_rad, end_rad)` (Rust `arc_to`, `ellipse_arc_to`) | radians (`rotation` too: it feeds `cos`/`sin` directly) | unchanged |
| `Node.mesh(angular_deflection=)` / `MeshParams::angular_deflection` | radians | unchanged |
| `Color.from_oklch(l, c, h_rad)` | radians | unchanged |
| `brep::...::from_angle(angle_rad)` | radians | unchanged |
| `dice.face_frame / face_outline / engrave_labels / face_preview (rotate=)` | radians | unchanged |
| viewer camera `yaw`, `pitch` | radians | unchanged |
| new: `dice.print_mesh(min_angle=)`, `Mesh.quality(sharp_corner=)` | — | radians |

`spec/python-api.md` line 313 still shows `min_angle_deg=25.0`; the goal
allowed spec edits only for step 1.3, so it is left for jef (`backlog.md`).
The spec's own line 7 already says no degree conversion at any boundary: the
code was out of line with the spec, not the reverse.

## What was learned

- **Locked b-rep edges make quality refinement impossible on engraved faces.**
  Nearly every sliver's circumcenter encroaches a glyph outline or rim. The fix
  is not unlocking them per face (that cracks the mesh) but splitting a shared
  edge on both faces in one DCEL operation, with the vertex on the b-rep curve.
- **Ruppert on developable walls works through 3D tangent charts, with one
  patch:** two neighbours' charts can each put a projected point across their
  shared edge. On quadrics the far circumcenters of slivers cannot be walked to
  reliably at all.
- **A walk in the surface's uv chart is not a free win** on curved extrusions:
  consistent, but it accepted insertions the 3D walk refused and the
  refinement cascaded.
- Refinement is cheap (≤ 0.1 s per die); the boolean dominates.

## Current state and next steps

The dice MVP is print-ready: `dice.engrave_labels` / `engrave_vertex_labels`
then `dice.print_mesh`, every triangle above π/180 and almost all at π/9.
Next on the roadmap: coincident unions in a rotated or mirrored frame. Parked
(`backlog.md`): the small d100s' target (a developed-chart walk), refinement on
quadrics, the per-patch refiner's degenerate triangles, the stale spec line.

## Incidents

- **An edit deleted most of `src/refine.rs` (uncommitted).** A scripted
  replacement matched a `},` deep in the test module. Restored from `HEAD`, the
  scratch drafts and the changes reapplied; checked by a diff against `HEAD`
  (only the three intended import lines removed) and the test count (22 old +
  5 new). Nothing was committed in the broken state.
- Several debug runs hung (runaway refinement); each was killed and the cause
  fixed or the change dropped. `maturin develop` was run while a pytest run was
  in progress; the running process had loaded its extension already.
- The worktree used its own venv (`UV_PROJECT_ENVIRONMENT=$PWD/.venv`), as
  learned last run; the main checkout was not touched.
- `~/wiki` was not consulted.

## For the catalog

- jefscad's dice MVP is **print-ready** as of 2026-12-14: every standard die
  (d4–d20, d100) and a real d4 (a number per vertex) engraves into a correct
  solid and refines (`dice.print_mesh`) to a minimum triangle angle above
  π/180 rad, 30 of 32 probe runs to π/9.
- Technique: **Ruppert refinement on a b-rep mesh splits shared edges in one
  DCEL edge split** (both faces at once, the vertex on the edge's curve):
  watertight by construction, no re-sampling pass.
- Pitfall: **a unit mismatch hidden in a dict key** (`min_angle_deg` from a
  radian metric). Check a metric against a known triangle before measuring.
- Pitfall: **scripted text replacement keyed on a short token** (`},`) can
  match far from the intended place; anchor on unique text, and diff against
  `HEAD` before going on.
