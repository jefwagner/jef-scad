# Approval status

**Approved**
2026-11-25 14:45 local time
jef

Branch: `agent/arc-extrusion` (create it from `main` before the first commit if
it does not exist). Work on this branch. Do not merge to `main`; push the
branch.

Budget (Claude Code on jef's Pro plan — dollar spend is not observable; see
`AGENTS.md` → Budget): **6 ordered steps, at most 14 commits, at most 4 hours
wall-clock** from the recorded start time. Do not use `~/tools/spend.py`.

# Goal

Make extrusions with circular-arc profile segments (stadiums, D-shapes, rounded
rectangles, slots with round ends) first-class: they build, mesh, and take
booleans against planes, and the previously unprobed cells of the coverage
matrices get a real status.

Two parts:

1. **Probe pass (Step 1).** `notes/coverage/` lists many cells marked ❓ —
   unverified. Turn each into a small test or an `xfail` with the observed
   error, and update the matrices. No kernel changes in this step.
2. **Arc-profile extrusions (Steps 2–5).** Today `Path2D.arc_to` exists and the
   compiler appears to accept arc segments in an extrusion (cells `P-AR-EX`),
   but plane × arc-profile-extrusion (cell `S-PL-EXA`) fails with
   `boolean: arc profile in plane-extrusion SSI`. The intersection of a plane
   with an arc-profile wall (a cylindrical surface that is not a full circle) is
   an elliptical arc, which the kernel already represents (`SsiKind::Ellipse`,
   `Ellipse3`, `SsiPcurve2`). The plane–cylinder work in
   `notes/unsupervised-2026-11-25-plane-curved-ssi.md` (exact-conic clipping to
   both face domains, seam splitting, pcurve projection) is the model to follow.

The user-visible target: cut a slot with rounded ends, a D-shaped hole or a
pocket into a cuboid, subtract a cuboid from a stadium-profile extrusion, and
engrave a label into a rounded-profile solid — watertight, correct volume, at
three scales.

# Starting state

- `/workspace`, branch from `main` (`598502c`, coverage docs committed).
  Baseline: `cargo test` 195 passed / 2 ignored; `cargo test --features
  extension-module --lib` 202 / 2; `pytest` 495 collected, 488 passed /
  7 xfailed (~3m25s); fmt and clippy clean. Re-measure and record numbers and
  the start time (`date`) in `notes/run-status.md`.
- **Read the matrices first:** `notes/coverage/README.md` and files 01–05. They
  are a draft audited from the code; their ❓ cells are exactly Step 1's work
  and some ✅/❌ cells may be wrong — correct them when a probe disagrees.
- Relevant code (search by name; lines drift):
  - `src/boolean.rs`: `plane_extrusion_cuts` (the `Profile2::Arc` early return
    is the failing guard), `planar_surface`, `extrusion_of`, the SSI dispatch
    loop in `boolean()` ("unsupported surface pair"), `plane_ellipse_clipped_cuts`,
    `clip_ellipse_to_faces`, `add_cut_segment`/`add_ssi_cut`,
    `attach_coplanar_boundary_edges`.
  - `src/compiler.rs`: `build_extrusion_impl`, `map_curve_to_3d`, `mirror_v`
    (arc mirroring, note in `notes/design-decisions.md`: an arc reparameterization
    `t -> -t` is not expressible by `Curve2::Arc`), `profile_vertex_class`.
  - `src/geom.rs`: `Extrusion`, `Profile2`, `Curve2::Arc`/`Arc2`, `SsiCurve3`,
    `SsiPcurve2`, `ProjectSurface` (`LineWall` is the straight-wall natural-uv
    projection — an arc-wall equivalent will likely be needed), `Ellipse3`.
  - `src/numeric.rs` (`closest_and_normal` supports straight extrusions only),
    `src/raycast.rs` (extrusion ray hits), `src/mesher.rs` (curved extrusion
    walls: trimmed faces, uv scale), `src/brep.rs` (pcurve consistency checks).
- `JEF_DEBUG=1` prints candidate classification, dropped regions and traces; use
  it before guessing.
- The spec in `spec/` is normative (`spec/boolean-ops.md` §3.2 plane–extrusion
  arc case, §11.1 scale rules; `spec/geometry.md` §3.6). Note: §3.2 says the
  builder rejects arc segments, the code seems not to — settle this in Step 1
  and fix the spec or the code, whichever is wrong.
- Scale-robustness rules, `spec/boolean-ops.md` §11.1: tolerances relative to
  the geometry, per-axis uv tolerances, dimensionless thresholds never
  multiplied by a length, angles never used as lengths. New code must follow
  them; every new case must also pass at 1e-3 and 1e3.

# Required reading

`AGENTS.md`, `notes/coverage/*`, `notes/remaining-work.md`,
`notes/tolerance-audit.md`, `notes/unsupervised-2026-11-25-plane-curved-ssi.md`,
`notes/design-decisions.md` (arc mirroring), `spec/boolean-ops.md` (§3, §5–7,
§11.1), `spec/geometry.md` (§3.6, §6), `tests/test_plane_curved.py`,
`tests/test_scale_curved.py`.

# Steps (do in order; each ends with a green, committed tree)

Green means: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
`cargo test --features extension-module --lib`, and, after
`uv run maturin develop --features extension-module`, `pytest -v` all pass
(existing xfails may stay). New tests expected to fail until a later step are
marked `xfail`/`#[ignore]` with a reason naming that step and un-marked in it.

## Step 1 — Probe pass (tests and matrix only, no kernel changes)

For every ❓ cell in `notes/coverage/` write the smallest test that decides it,
in a new `tests/test_probes.py` (or the natural existing file). Each probe asserts
the *desired* behaviour (watertight, expected volume, expected `num_solids` or a
clean documented error); if it fails today, mark it `xfail` with the exact error
and a one-line diagnosis. The cells:

- arc-profile extrusion: build, volume (analytic: stadium, D-shape, full
  circle via two arcs), watertight mesh, rotation/uniform scale;
- pyramid: volume, and a boolean (box minus pyramid, pyramid minus box);
- plane tangent to a sphere (no-op or clean result, not a crash);
- cone with cylinder, with sphere, with cone (a few generic crossing cases each,
  analytic or integrated-indicator volumes as in `tests/test_curved_pairs.py`);
- tangent / nearly tangent curved pairs (internally tangent sphere in sphere,
  cylinder in cylinder);
- coincident curved surfaces (cylinder minus a coaxial equal-radius cylinder;
  sphere minus the same sphere);
- non-uniform scale of a hull; shear/reflection of a hull (expected: clear
  error or correct result — record which).

Then update every probed cell in `notes/coverage/` (✅ with a test reference, or
❌ with the xfail). Add a short table of probe → result to `notes/run-status.md`
grouped by likely root cause. Do **not** fix anything found here, except that
`P-AR-EX`'s findings feed Step 2.

## Step 2 — Build arc-profile extrusions

Make `extrude` of a path with `arc_to` segments produce a valid, meshable solid:
stadium (two lines + two semicircles), D-shape, rounded rectangle, a closed
profile that is one full-circle arc, and a profile that traverses an arc
backwards (clockwise). Check volume against the analytic area × height, mesh
watertight, face/edge/pcurve validation passes (`brep.rs`), `rotate` and uniform
`scale` work, and the vertical edge classification (`profile_vertex_class`) marks
smooth tangent joins as smooth and corners as features. Fix what the Step 1
probe found. If the wall needs a surface or projection form not yet present
(natural-uv arc wall, mirrored arcs), add it, following the `LineWall` pattern.
Un-xfail what this fixes.

## Step 3 — Plane × arc-profile wall

Replace the `unsupported("boolean: arc profile in plane-extrusion SSI")` guard in
`plane_extrusion_cuts` with the real computation: the section of the wall with a
plane is the affine image of the profile arc — an elliptical arc (a circular arc
when the plane is perpendicular to the extrusion direction; the isoline case is
a plain arc at fixed height). Emit it as `SsiKind::Ellipse` with the arc's
parameter range mapped to the conic parameter, **clipped to both face domains**
(the plane face's polygon/curved outline, and the wall's profile-arc range ×
height range), split at the wall's profile ends, with pcurves on both faces.
Reuse `clip_ellipse_to_faces` / `plane_ellipse_clipped_cuts` where possible
rather than writing a second clipper. The plane-parallel-to-extrusion case
(`S-PL-EXP`) should emit the ruling lines where the plane crosses the arc (zero,
one tangent or two lines); handle it in this step if it is a small extension,
otherwise leave it documented.

Add the matrix tests in a new `tests/test_plane_arc_extrusion.py`, parametrized
like `tests/test_plane_curved.py` (indicator-integrated expected volumes, cached
reference volumes): box through a stadium extrusion's straight side, through a
round end, through the middle, clipping a cap corner, oblique (30°) and steep
(60°) cuts crossing both caps, a cut crossing a tangent join between line and
arc, a tangent box, and interior pockets. Also the reverse: a stadium-profile
extrusion used as the *tool* in a cuboid (slot with rounded ends, through and
blind), including a flush top face (coplanar cap, spec §7).

## Step 4 — End-to-end examples

At least: (a) a cuboid with a rounded-end slot, (b) a D-shaped hole through a
plate, (c) a rounded-rectangle boss unioned on a cuboid face, and (d) a text
label engraved into the flat face of a D-profile solid with
`engrave_on_face`/`engrave_labels` (see `tests/test_engrave_face.py`). Assert
watertight, manifold, expected volume (1%) and `num_solids`.

## Step 5 — Scale checks

Run every Step 3 and Step 4 case at 1e-3 and 1e3 (volume scales as `s³`, same
topology), following the pattern in `tests/test_plane_curved.py`
(`SCALED_KNOWN_FAILURES`). Fix scale-dependent failures as mixed-unit bugs
(§11.1), not by adding epsilons. Document anything left as `xfail` with a
diagnosis.

## Step 6 — Docs, notes, report

- `spec/boolean-ops.md`: the plane–arc-extrusion case now supported, what stays
  unsupported; fix the §3.2 statement about arc profiles if it was wrong.
- `notes/coverage/`: every changed cell updated with test references; the README
  "biggest gaps" list refreshed.
- `notes/remaining-work.md` (items ticked or re-scoped, baseline),
  `notes/tolerance-audit.md` if thresholds changed, `notes/run-status.md`, and a
  run report `notes/unsupervised-<date>-arc-extrusion.md` (what changed, probe
  table, matrix before/after, decisions, stalls, open items, suggested next
  work).
- Final full green check; push the branch; send the summary email.

# Definition of done

- Every ❓ cell touched by Step 1 has a status and a test reference in
  `notes/coverage/` (✅, or ❌ with an xfail naming the error).
- Arc-profile extrusions build, mesh and pass volume checks.
- The Step 3 matrix is green except for cases explicitly documented as still
  unsupported (each an `xfail` with error text and one-line diagnosis); at
  minimum: box through the straight side, round end and middle, the oblique
  cut, and the slot-as-tool cases pass.
- Step 4 examples pass; fixed cases also pass at 1e-3 and 1e3 except documented
  xfails.
- No previously passing test regresses; fmt and clippy clean; docs and notes
  updated; branch pushed; summary email sent.

# Non-goals

- Curved–curved fixes (the 3 xfails in `tests/test_curved_pairs.py`) or cone
  pairs beyond the Step 1 probe; the cone apex at 1e3.
- Elliptical-arc path segments, non-uniform scale of extrusions, revolve, torus,
  NURBS, STEP export.
- Arc-profile extrusion against curved surfaces (extrusion × extrusion,
  extrusion × cylinder/cone/sphere) — leave as documented unsupported pairs.
- Partial/isolating boolean reassembly; viewer changes; Python API changes other
  than error messages; performance work.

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
`[jefscad2] unsupervised run <date> — arc-profile extrusions`. Do not commit
`summary-email.txt`.
