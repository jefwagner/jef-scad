# Approval status

**Approved**
2026-11-25 20:51 local time
jef

Branch: `agent/revolve-torus` (create it from `main` before the first commit
if it does not exist). Work on this branch. Do not merge to `main`; push the
branch.

Budget (Claude Code on jef's Pro plan — dollar spend is not observable; see
`AGENTS.md` → Budget): **7 ordered steps, at most 18 commits, at most 5 hours
wall-clock** from the recorded start time. Do not use `~/tools/spend.py`.

# Goal

Implement `js.revolve(path, angle_rad=math.tau)` end to end (spec
`python-api.md` line 24, `architecture.md` `Revolve` node): a profile drawn in
the xz half-plane `(r, z)`, `r >= 0`, revolved about the z axis of the node's
frame, full or partial sweep. Today `revolve` does not exist at all (no Python
binding, no compiler path, no `Torus` or `Revolution` surface in `src/geom.rs`).

Approach (decided up front to keep the run tractable): **a revolved segment
becomes an analytic surface of an existing or one new kind, not a general
`Revolution` surface.**

| profile segment (in r, z) | surface |
|---|---|
| line parallel to the axis (r constant) | `Cylinder` |
| line perpendicular to the axis (z constant) | `Plane` (disk or annulus) |
| line oblique to the axis | `Cone` (apex on the axis, or a frustum) |
| line on the axis (r = 0) | degenerate, no face |
| circular arc centred on the axis | `Sphere` |
| circular arc centred off the axis | **`Torus`** (new; major radius = centre r, minor = arc radius) |
| quadratic / cubic Bézier, elliptical arc | **`Unsupported`** with a message naming the segment type (general `Revolution` is a later run) |

A partial sweep (`angle_rad < 2π`) adds two planar cap faces (the profile in the
planes θ = 0 and θ = angle). A profile touching the axis gives poles/apexes
(degenerate edges exactly as the existing sphere and cone already do). The
profile must stay in `r >= 0` (an arc that crosses the axis is an error naming
that); a profile that is not a simple closed loop is the existing `finish()`
error.

The surface kinds and the new `Torus` follow `spec/geometry.md` §3.5 (torus,
`u` = major angle, `v` = minor angle, both periodic) and §3.7 for the sweep
conventions (`θ ∈ [0, angle_rad]`, `perp = axis × ref_dir`). Meshing follows
`spec/meshing-export.md` §4.3 (structured patch, then refine). The torus volume
test is `2π²Rr²` within 1% (`spec/acceptance.md`).

Boolean scope (what must work, at scales 1, 1e-3, 1e3):

- plane × torus where the plane is **perpendicular to the axis** (concentric
  circles, up to two) or **contains the axis** (one or two circles of the minor
  radius, possibly tangent);
- **coaxial** revolved surfaces against each other: torus × torus, torus × sphere
  (centre on the axis), torus × cylinder, torus × cone — intersections are
  circles of constant θ-independent parameter (found as roots of a 1D equation in
  the profile plane); equal coaxial surfaces are the same surface (coincident
  rules as for `same_quadric`);
- plane × the existing cylinder/cone/sphere as already supported, for the new
  revolved solids (revolve compiles to those surfaces, so this is free);
- partial-sweep cap planes meeting the walls (planar section lines/arcs).

A torus against a tilted plane, a non-coaxial torus, a torus against an extrusion
wall, and a revolve under a non-uniform scale give the clean error
`unsupported surface pair` / a named error (not a wrong solid). A rotated or
translated revolve and a uniform scale must work. Non-uniform scale of a
revolve: named error (ellipsoid / elliptic torus need a new surface).

# Starting state

- `/workspace`, branch from `main` (`29e859b`). Baseline: `cargo test` 201 passed
  / 2 ignored; `pytest` 1175 collected = 1147 passed / 28 xfailed (~1m55s: the
  extension is built optimised, `pyproject.toml` sets `profile = "release"`; the
  first `uv run maturin develop --features extension-module` takes ~35 s); fmt
  and clippy clean. Re-measure and record numbers and the start time (`date`)
  in `notes/run-status.md`.
- Read first: `notes/coverage/` (README, 01, 02, 03), the run reports in `notes/`
  (`unsupervised-2026-11-25-arc-extrusion.md`, `…-curved-curved.md`,
  `…-2026-11-26-non-uniform-scale.md`), `notes/design-decisions.md`,
  `notes/remaining-work.md` (track 5), `spec/geometry.md` (§3.2–3.7, §4, §6),
  `spec/boolean-ops.md` (§3.2, §11.1), `spec/meshing-export.md` §4.3.
- Relevant code (search by name; lines drift): `src/geom.rs` (`Surface`,
  `Cylinder`, `Cone`, `Sphere`, `ProjectSurface`, `Curve3`, `Arc3`, `SsiCurve3`),
  `src/compiler.rs` (`build_cylinder_exact`, `build_cone_exact`,
  `build_sphere_exact`, pole/apex edge handling, `build_extrusion`, how the
  profile path is read), `src/path.rs` (`PathData`, segments, `finish`),
  `src/py.rs` (`extrude` binding as the model for `revolve`, node ops, compile
  cache), `src/boolean.rs` (`plane_sphere_ellipse`, `plane_cylinder_cuts`,
  `plane_cone_*`, `same_quadric`, `parallel_wall_rulings`,
  coaxial/sphere–sphere branches), `src/mesher.rs`, `src/raycast.rs`,
  `src/numeric.rs`, `src/pis.rs`, `src/brep.rs`.
- Debugging aids: `JEF_DEBUG=1`, `JEF_DEBUG_DCEL=1`, `JEF_DEBUG_ORIENT=1`,
  `JEF_DEBUG_MESH=1`.
- The spec in `spec/` is normative; the original jefscad repo is unavailable.
- Scale rules (`spec/boolean-ops.md` §11.1): tolerances relative to the geometry,
  per-axis uv tolerances, dimensionless thresholds never multiplied by a length,
  angles never used as lengths; unit-scaled uv for ranking or distance on an
  angular chart. Every new case must also pass at 1e-3 and 1e3.

# Steps (do in order; each ends with a green, committed tree)

Green means: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
`cargo test --features extension-module --lib`, and, after
`uv run maturin develop --features extension-module`, `pytest -v` all pass
(existing xfails may stay). New tests expected to fail until a later step are
marked `xfail`/`#[ignore]` with a reason naming that step and un-marked in it.

## Step 1 — Probes and plan (tests first, no kernel changes)

New `tests/test_revolve.py` with analytic expected volumes (1% curved
tolerance), watertight + manifold + `num_solids`: full revolves of a rectangle
(cylinder), a right triangle (cone), a trapezoid (frustum), a half disc (sphere), a
rectangle with a hole (tube), a circle off the axis (torus, via two arcs),
a D-shaped profile off the axis (half torus), a stadium off the axis; partial
sweeps (90°, 180°, 270°); rotated/translated/uniformly scaled; a revolve touching
the axis at one point and along an edge. Error cases: Bézier profile, elliptical
arc, profile crossing the axis, non-uniform scale. Mark all xfail with the
observed error. Record the table case → error in `notes/run-status.md`; add
`Torus` / `Revolution` rows and the revolve column to the coverage docs
(02, 01, 03).

## Step 2 — `revolve` for line and sphere profiles (existing surfaces)

Binding `js.revolve`, `Revolve` node, compiler: the profile loop walks segments
and emits cylinder / plane / cone / sphere faces from the table above, reusing the
existing primitives' edge and pole construction (a revolved rectangle must produce
the same b-rep shape as `cylinder`). Full and partial sweeps (cap planes, seam
handling for sweeps not ending at 2π), pole/apex degenerate edges, winding and
face sense, the `Compound`/tube (annulus) cases. Meshing, volumes, rotate /
translate / uniform scale. Un-xfail what this fixes.

## Step 3 — `Torus` surface

Add `Torus` to `src/geom.rs`: eval, du, dv, normal, closest point, inverse
(`project_uv`), bbox, pcurve support with both periodic seams (a torus face has two
seams; extend the seam-skip lists in the numeric pcurve code), natural uv chart
`ProjectSurface::Torus`, `type_name`, raycast (quartic; use a robust root solver
from `src/solver.rs` or a bracketed numeric solve), point-in-solid, mesh patch with
a structured grid and refinement, transform (rigid and uniform scale; non-uniform:
named error). Compile an off-axis arc to torus faces (full and partial sweep, arcs
shorter than a full circle, the wall as a strip of the torus). Un-xfail what this
fixes: volume `2π²Rr²`, half torus, quarter sections.

## Step 4 — Plane × torus and cap planes

`plane_torus_cuts` for planes perpendicular to the axis (circles, 0–2) and
containing the axis (circles of the minor radius, 0–2, tangent), clipped to both
faces; both periodic seams split; any other plane gives a clear
`unsupported surface pair` (the Villarceau and spiric sections are out of scope).
Revolved solids against boxes cut by axis-aligned and axis-containing planes
(a block with a torus groove, a ring cut in half, a ring with a flat), a partial
sweep cut by its own cap plane and by coincident cap planes (coincident faces: use
the existing rules). Un-xfail what this fixes; scale cases at 1e-3 and 1e3.

## Step 5 — Coaxial revolved surfaces

Pairs of coaxial revolved surfaces (any of torus, sphere centred on the axis,
cylinder, cone, plane perpendicular to the axis already done): the intersection is
a set of circles at constant axial height and radius found by intersecting the
two profile curves in the (r, z) half-plane (line/line, line/arc, arc/arc —
closed form or a bracketed 1D solve); same-surface detection for equal coaxial
surfaces (equal tori, a torus and its sub-range; extend `same_quadric`);
tangent cases (a sphere inscribed in a torus's hole, a cylinder tangent to a torus
rim) at least no panic, an honest named error if not handled. Booleans between
revolved solids: a washer minus a torus groove, stacked rings, a sphere with a
ring cut, a torus union a coaxial cylinder, fillet-like (a cylinder with a torus
rim added). Scale sweep 1e-6…1e6 in `tests/test_scale_curved.py`. Un-xfail what this
fixes.

## Step 6 — End-to-end and stalls

Examples (each at scales 1, 1e-3, 1e3, volume and watertight checked): a rounded
die token (cylinder with filleted rim revolved from a profile, label engraved on
the flat face with `dice.engrave_on_face`), a ring with a groove, a knob (revolve
unioned with an extruded flat). Update the stalls and open items in notes. Take
care of everything the earlier steps left as `xfail` with a reason naming this
step, or document why it stays.

## Step 7 — Docs, notes, report, push, email

Update `spec/geometry.md` (revolve decomposition rule, §3.5/§3.7 status, the
transform table row for Revolution), `spec/python-api.md` (`revolve`: what is
accepted, errors), `spec/boolean-ops.md` §3.2 (plane × torus, coaxial
revolved pairs), `notes/coverage/*` (matrices before/after), `notes/remaining-work.md`
(baseline, track 5), `AGENTS.md` status counts, `notes/run-status.md`, and the
run report `notes/unsupervised-<date>-revolve-torus.md` (what changed, matrix
before/after, decisions, stalls, open items, suggested next work). Final green
check. Commit, push `agent/revolve-torus`, write `summary-email.txt` (steps,
commits and wall-clock used) and send it with `msmtp -t < summary-email.txt`
(subject "[jefscad2] unsupervised run <date> — revolve and torus"). Do not
commit `summary-email.txt`. Do not merge to `main`.

# Constraints

- Keep the tree green after every step; commit after each step (more commits
  allowed up to the limit). Commit identity is the bot; message style: short
  summary line plus body.
- Stall rule: after two failed attempts at the same sub-problem, record the
  findings in `notes/`, mark the cases `xfail` with the reason, and move on.
- Never trade correctness for a passing test: an unsupported case must give a
  named error, not a wrong solid.
- Do not change the semantics of existing tests; do not loosen tolerances to pass.
- If a usage-limit message appears, stop starting new work, commit, and write the
  summary email immediately.

# Definition of done

- `js.revolve` works for line/arc profiles (full and partial sweeps), producing
  watertight manifold solids with correct volumes (torus `2π²Rr²` within 1%) and
  correct meshing, at three scales.
- `Torus` exists as a surface with meshing, raycast, point-in-solid and transforms
  (rigid, uniform scale).
- Booleans pass for: planes perpendicular to or containing the axis against
  revolved solids, partial-sweep cap planes, coaxial revolved pairs, and the three
  end-to-end examples; all other pairs give clean named errors.
- Docs, coverage matrices and the run report are updated; the branch is pushed;
  the summary email is sent; and the final counts are reported honestly, including
  every remaining xfail and open item.
