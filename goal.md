# Approval status

**Approved**
2026-11-24 19:21 local time
jef

Branch: `agent/plane-curved-ssi` (create it from `main` before the first commit
if it does not exist). Work on this branch. Do not merge to `main`; push the
branch.

Budget (Claude Code on jef's Pro plan — dollar spend is not observable; see
`AGENTS.md` → Budget): **7 ordered steps, at most 16 commits, at most 5 hours
wall-clock** from the recorded start time. Do not use `~/tools/spend.py`.

# Goal

Make the everyday plane-versus-curved boolean cuts work: a box (or any planar
solid) cutting a cylinder, a sphere or a cone in the configurations a user
actually draws — through-cuts, partial cuts, cuts crossing a seam or a pole.
This is the open core of roadmap track 4 in `notes/remaining-work.md`.

Today these fail **at unit scale** (they are real SSI gaps, not scale problems;
see `notes/unsupervised-2026-11-25-anisotropic-uv.md`, "Open"):

- cylinder (r=1, h=2) minus a cuboid that cuts it obliquely:
  `boolean: cut pcurve leaves its face uv domain`;
- sphere (r=1) minus a cuboid whose face crosses the sphere:
  `boolean: plane-sphere circle crosses a hemisphere boundary`;
- cone (r=1, h=2) minus a cuboid with a flat cut:
  `boolean: plane-cone section is not an ellipse on this nappe`;
- sphere ∩ cylinder (r=0.5, longer than the sphere): `open result`;
- cylinder minus a crossing cylinder (perpendicular axes, different radii):
  `coedge ... pcurve is inconsistent with its 3D curve`.

(Exact probe scripts are easy to recreate; each case is a few lines of Python.
The curated, working cases are in `tests/test_curved.py`, `tests/test_tier2.py`
and `tests/test_scale_curved.py`.)

# Starting state

- `/workspace`, branch from `main` (`cd5b50c`). Baseline: `cargo test` 195
  passed / 2 ignored; `cargo test --features extension-module --lib` 202 / 2;
  `pytest` 413 collected, 412 passed / 1 xfailed (~2m20s); fmt and clippy clean.
  Re-measure and record numbers and the start time (`date`) in
  `notes/run-status.md`.
- Relevant code in `src/boolean.rs` (search by name; lines drift):
  `plane_cylinder_cuts` (`plane_cylinder_ellipse`, "two-ruling-line case",
  "section leaves the face"), `plane_sphere_cuts` ("crosses a hemisphere
  boundary"), `plane_cone_cuts` ("not an ellipse on this nappe", "leaves the
  face"), `add_ssi_cut`, `attach_ssi_pcurve`, `find_numeric_seeds`,
  `numeric_ssi_cuts` / `numeric_branch_cuts` (curved–curved), `split_face_candidates`.
  Geometry in `src/geom.rs` (`SsiCurve3`, `SsiKind`, `Ellipse3`, pcurves,
  `Surface::project_uv`), numeric marching in `src/numeric.rs`.
- `JEF_DEBUG=1` prints candidate classification, dropped regions and the
  numeric-SSI trace (`NUMSSI`, `BRANCH`); use it before guessing.
- The spec in `spec/` is normative; the original jefscad repo is unavailable.
- Scale-robustness rules are in `spec/boolean-ops.md` §11.1: tolerances relative
  to the geometry, per-axis uv tolerances, dimensionless thresholds never
  multiplied by a length, angles never used as lengths. New code must follow
  them; every new curved case must also pass at two other scales
  (e.g. 1e-3 and 1e3) via the existing sweep pattern.

# Required reading

`AGENTS.md`, `notes/remaining-work.md` (track 4), `notes/tolerance-audit.md`,
`notes/unsupervised-2026-11-25-anisotropic-uv.md`, `notes/handoff-steinmetz.md`,
`spec/boolean-ops.md` (§3, §5–7, §11.1), `spec/geometry.md`,
`tests/test_curved.py`, `tests/test_tier2.py`, `tests/test_scale_curved.py`.

# Steps (do in order; each ends with a green, committed tree)

Green means: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
`cargo test --features extension-module --lib`, and, after
`uv run maturin develop --features extension-module`, `pytest -v` all pass
(existing xfails may stay). New tests expected to fail until a later step are
marked `xfail`/`#[ignore]` with a reason naming that step and un-marked in it.

## Step 1 — Failure matrix (tests first, no kernel changes)

New `tests/test_plane_curved.py` with a parametrized matrix of plane-bounded
tools against each curved solid (cylinder along z, sphere, cone), each case with
an analytic expected volume (tolerance: the 1% curved-mesh tolerance already used
in `tests/test_curved.py`), watertight + manifold + expected `num_solids`:

- **Cylinder:** box cutting off a side segment; box through the middle (two
  solids if applicable); box clipping a cap corner; slanted face cut (rotate the
  box 30° about x); a cut crossing the `u` seam (cut centred on the +x side where
  the seam lies); a tangent box (expect no-op or clean result).
- **Sphere:** half-space cut through the centre; offset cap cut; box corner cut;
  a cut whose circle crosses the `u` seam; a cut through a pole region.
- **Cone:** cut parallel to the axis (hyperbola), cut perpendicular to the axis,
  oblique cut giving an ellipse, cut through the apex.

Mark every failing case `xfail` with its exact error text, and write a table of
case → error in `notes/run-status.md`. Group the errors by root cause (seam
crossing, hemisphere boundary, non-ellipse section, face-domain clipping, other)
so that Steps 2–4 can target causes, not cases.

## Step 2 — Sphere sections across the `u` seam and the `v` boundary

Make `plane_sphere_cuts` produce the section circle as one or more arcs that are
clipped to the sphere face's uv domain, splitting at the seam (`u = 0 / 2π`) and
at the hemisphere boundary of a half-sphere face, with correct pcurves on both
faces. Un-xfail the sphere cases it fixes. If the representation of a seam-crossing
arc needs a new pcurve form, prefer splitting the arc into two edges over
introducing a periodic pcurve.

## Step 3 — Cylinder sections leaving the face domain

Fix `plane_cylinder_cuts` for oblique planes: when the ellipse leaves the
lateral face's axial range, clip it at the cap rims (the ellipse crosses the cap
plane) and split at the seam, producing arcs whose endpoints lie on the rim
edges (shared vertices), instead of `unsupported("... leaves the face")`. Also
the "two-ruling-line" case (plane parallel to the axis): emit the two lines.
Un-xfail what it fixes.

## Step 4 — Cone sections

For `plane_cone_cuts`: hyperbola and parabola sections (and the second nappe)
either analytically or by routing through the numeric branch marcher
(`numeric_branch_cuts`) when the analytic form is not worth it; keep the
ellipse path unchanged. Handle the apex as a singular point (a section through
the apex is two lines). Un-xfail what it fixes.

## Step 5 — Curved–curved leftovers (time-boxed)

Try sphere ∩ cylinder and cylinder − crossing cylinder (the
`pcurve is inconsistent` and `open result` cases). Two attempts per case; use
`JEF_DEBUG` first. Whatever stays failing remains `xfail` with the
diagnosis recorded in `notes/` (a failure here is an acceptable outcome).

## Step 6 — Scale and engraving checks

Extend `tests/test_scale_curved.py` (or the new matrix) so each case fixed in
Steps 2–4 is also run at 1e-3 and 1e3 (volume scales as `s³`, same topology). Add
one end-to-end example: engrave a label into a cylinder side face or cut a
flat on a sphere and check it is watertight. Fix any scale-dependent failures as
mixed-unit bugs (see §11.1), not by adding epsilons.

## Step 7 — Docs, notes, report

- `spec/boolean-ops.md`: the section sets now supported (which plane-curved
  configurations, how seam/rim crossings are split) and what remains
  unsupported.
- Update `notes/remaining-work.md` (track 4 items ticked or re-scoped, baseline),
  `notes/tolerance-audit.md` if thresholds changed, `notes/run-status.md`, and a
  run report `notes/unsupervised-<date>-plane-curved-ssi.md` (what changed,
  matrix before/after, decisions, stalls, open items).
- Final full green check; push the branch; send the summary email.

# Definition of done

- The Step 1 matrix is green except for cases explicitly documented as still
  unsupported (each an `xfail` with its error text and a one-line diagnosis);
  at minimum the sphere, cylinder and cone cases listed under "Today these
  fail" that involve a plane (the first three) pass.
- No previously passing test regresses; fixed cases also pass at 1e-3 and 1e3.
- fmt and clippy clean; docs and notes updated; branch pushed; summary email
  sent.

# Non-goals

- New surface types (torus, revolve, NURBS), arc profiles, STEP export.
- Partial/isolating boolean reassembly; viewer changes; Python API changes
  other than error messages.
- General curved–curved SSI beyond the Step 5 time-boxed attempt.
- Performance work.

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
`[jefscad2] unsupervised run <date> — plane-curved SSI`. Do not commit
`summary-email.txt`.
