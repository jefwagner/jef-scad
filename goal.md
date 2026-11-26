# Approval status

**Approved**
2026-11-25 17:55 local time
jef

Branch: `agent/curved-curved` (create it from `main` before the first commit if
it does not exist). Work on this branch. Do not merge to `main`; push the
branch.

Budget (Claude Code on jef's Pro plan — dollar spend is not observable; see
`AGENTS.md` → Budget): **7 ordered steps, at most 16 commits, at most 4.5 hours
wall-clock** from the recorded start time. Do not use `~/tools/spend.py`.

# Goal

Make the everyday curved-against-curved booleans work: a hole drilled into a
ball, an off-axis bore in a round bar, a bore beside a cone's axis, a sphere
carved by a sphere in a symmetric position. These are the last open cases of the
curved–curved block of roadmap track 4 (`notes/remaining-work.md`) and the cells
`S-SP-CY-X`, `S-CY-CY-P`, `S-CO-CY-Z`, `S-SP-SP-S` in
`notes/coverage/03-surface-pairs.md`.

Failing today at **unit scale** (each is an `xfail` or a documented failing
input; probes and tests named so you can find them):

- `tests/test_curved_pairs.py::cylinder-minus-parallel-cylinder` (cylinder r=1,
  h=2 minus a parallel cylinder r=0.4 at (0.8, 0.1), longer than the bar):
  `open result`, the cap face's loop traverses two arcs twice (dangling arcs; an
  edge with the wrong endpoint pair is reused).
- `tests/test_curved_pairs.py::sphere-minus-crossing-cylinder` (sphere r=1 minus
  a cylinder r=0.3 along x at (y, z) = (0.2, 0.3)): `open result: edge ... has 3
  coedges` at the crossing of the sections.
- `tests/test_probes.py::cone-minus-cylinder-z` (cone r=1, h=2 minus a
  parallel-axis cylinder r=0.2 at (0.3, 0.1)): `open result: edge ... has 3
  coedges` (same family as the sphere case).
- The symmetric `sphere(5) - sphere(3)` centred at (4, 0, 0): the section passes
  through several seam/equator crossings of both spheres at once. It is the
  "currently failing" input of `tests/test_boolean_errors.py` (find it by name;
  its expected failure message is asserted there and will change when it is
  fixed — update that test, do not delete it without replacing the coverage).
- `tests/test_probes.py::pyramid-minus-cube` (symmetric cube meeting the pyramid
  faces along coincident diagonals) is planar and **optional**: look at it only
  if a Step 2–4 fix turns out to cover it.

Working and must keep working: sphere–sphere lens and generic sphere minus
sphere, sphere ∩ cylinder, sphere minus an offset cylinder hole, Steinmetz,
cylinder minus a crossing cylinder, cone against sphere/cone/crossing cylinder
(`tests/test_curved_pairs.py`, `test_probes.py`, `test_scale_curved.py`).

# Starting state

- `/workspace`, branch from `main` (`0b644f1`). Baseline: `cargo test` 200 passed
  / 2 ignored; `cargo test --features extension-module --lib` 207 / 2; `pytest`
  843 collected = 822 passed / 21 xfailed (~6m55s); fmt and clippy clean.
  Re-measure and record numbers and the start time (`date`) in
  `notes/run-status.md`.
- Read first: `notes/coverage/` (README, 03, 05), the run reports
  `notes/unsupervised-2026-11-25-plane-curved-ssi.md`,
  `notes/unsupervised-2026-11-25-coincident-faces.md` (open items, root causes),
  `notes/handoff-steinmetz.md`, `notes/tolerance-audit.md`.
- Relevant code (search by name; lines drift): `src/boolean.rs`
  `numeric_ssi_cuts`, `numeric_branch_cuts`, `find_numeric_seeds`,
  `numeric_u_shift`, `split_face_candidates`, `split_face_boundary_at_many`,
  `snap_vertex`, `add_cut_segment`, `existing_edge_for_curve`,
  `attach_existing_edge`, `cut_runs_along_boundary`, `plane_cylinder_cuts`,
  `plane_ellipse_clipped_cuts`; `src/numeric.rs` (marcher, `feature_scale`);
  `src/geom.rs` (`NumericPcurve2`, `SsiPcurve2`, `roots_quadratic`);
  `src/mesher.rs` (pole/apex handling).
- Debugging aids (use them before guessing): `JEF_DEBUG=1` prints candidate
  classification (`CAND`), cuts (`CUT`, `OPEN CUT`), plane–plane intervals
  (`PLPL`), per-face candidate counts (`SPLIT`), DCEL cycles (`CYCLES`),
  `NUMSSI`/`BRANCH` traces; `JEF_DEBUG_DCEL=1` prints each face's payload edges
  with their uv endpoints; `JEF_DEBUG_ORIENT=1` prints each emitted coedge's
  orientation. The coincident-faces run found two of its biggest bugs with
  `SPLIT`/`CYCLES`/`PAYLOAD` output: a cut whose endpoint vertex differs from
  the boundary's split vertex at the same point (a cut that dangles), and a face
  with one candidate where the cut should have made two. Look for the same
  signatures here.
- The spec in `spec/` is normative; the original jefscad repo is unavailable.
- Scale rules (`spec/boolean-ops.md` §11.1): tolerances relative to the geometry,
  per-axis uv tolerances, dimensionless thresholds never multiplied by a length,
  angles never used as lengths. New code must follow them; every new case must
  also pass at 1e-3 and 1e3.

# Required reading

`AGENTS.md`, `notes/coverage/*`, `notes/remaining-work.md` (track 4), the run
reports above, `notes/handoff-steinmetz.md`, `spec/boolean-ops.md` (§3.2 SSI,
§4–6 clipping/splitting/arrangement, §11.1), `tests/test_curved_pairs.py`,
`tests/test_probes.py`, `tests/test_scale_curved.py`.

# Steps (do in order; each ends with a green, committed tree)

Green means: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
`cargo test --features extension-module --lib`, and, after
`uv run maturin develop --features extension-module`, `pytest -v` all pass
(existing xfails may stay). New tests expected to fail until a later step are
marked `xfail`/`#[ignore]` with a reason naming that step and un-marked in it.

## Step 1 — Failure matrix (tests first, no kernel changes)

New `tests/test_curved_curved.py`: parametrized cases with indicator-integrated
reference volumes (the pattern of `tests/test_curved_pairs.py`), watertight +
manifold + expected `num_solids`, each as a difference (and, where meaningful,
intersection/union):

- cylinder with a parallel cylinder: hole fully inside the bar's section,
  hole breaking out through the side (the section leaves the lateral face),
  hole tangent-free but near the rim, a different radius, a longer and a shorter
  tool, rotated by an arbitrary angle about the bar's axis (so no seam
  alignment helps);
- sphere with a cylinder: through the centre, off-centre (the open case),
  along each axis, an oblique axis, a blind hole from one side, a cylinder
  that only clips the sphere's side;
- cone with a parallel cylinder (the open case), off the axis at a few heights,
  a cylinder along x through the cone, a cylinder that clips the apex region;
- sphere with sphere in symmetric positions (centres on an axis, on a diagonal,
  radii 5/3 and equal radii), and generic positions (controls that work);
- green controls from the existing curved-pair tests.

Mark every failing case `xfail` with its exact error text, and write a table
case → error in `notes/run-status.md`, **grouped by root cause** (dangling cap
arcs; 3-coedge crossings; seam/equator alignment; vertex mismatch between cut
and split boundary; other) so that Steps 2–4 target causes, not cases. Reuse the
existing probes: import or move them rather than duplicating, and keep
`notes/coverage/` references current.

## Step 2 — Parallel cylinders (dangling cap arcs)

Fix `cylinder-minus-parallel-cylinder` and its variants: the tool's lateral/cap
section arcs and the bar's cap loop. Diagnose with `SPLIT`, `CYCLES`,
`PAYLOAD`: check that each cut endpoint is the same `VertexId` as the split
vertex on the boundary it meets, that an edge is not reused for the wrong
endpoint pair, and that a cap arc is attached once. Un-xfail what it fixes.

## Step 3 — Crossing sections (3-coedge edges)

Fix `sphere-minus-crossing-cylinder` and `cone-minus-cylinder-z`: an edge with 3
coedges at the crossing of two sections means two section branches share an
edge or a vertex where they should not (or one edge is created twice and reused
for three faces). Find whether this is the same defect as Step 2 or a distinct
one (e.g. seam/equator vertex shared by a numeric branch and an analytic cut);
decide with the debug traces, then fix. Un-xfail what it fixes.

## Step 4 — Symmetric alignments

The symmetric `sphere(5) − sphere(3)` family and any other case from Step 1
grouped under "seam/equator alignment": the section passes through several
seam/equator crossings of both spheres at once, so several uv nodes coincide.
Two attempts per sub-problem; if it stays failing, keep it `xfail`/a documented
failing input with the diagnosis (an acceptable outcome for this step).

## Step 5 — Scale and end-to-end checks

Run every fixed case at 1e-3 and 1e3 (volume `s³`; pattern in
`tests/test_plane_arc_extrusion.py`) and a few over 1e-6 … 1e6
(`tests/test_scale_curved.py`). Fix scale-dependent failures as mixed-unit bugs
(§11.1), not with epsilons. Add end-to-end examples: a ball with a drilled
through-hole and a flat cut; a round bar with an off-axis bore and a label
engraved on a flat; both watertight.

## Step 6 — Test-suite speed

The suite grew from 3m25s to 6m55s over the last three runs. Profile it
(`pytest --durations=25`); the known costs are the 256-sample curved polygons in
`raycast::face_contains_uv` (rebuilt per ray hit) and large parametrized
matrices. Cache the per-face contours for the duration of one boolean (the
context is append-only per operation, so a face's loops do not change while a
classification runs; take care that a cache is not reused after a face's loops
change), or lower the per-call cost another way. Target at least a 25% cut of
the total time **without changing any result or tolerance** (all tests still
pass, no xfail changes). If it cannot be done safely, record the profile in
`notes/` and stop at that.

## Step 7 — Docs, notes, report

- `spec/boolean-ops.md`: the curved–curved configurations now supported and the
  remaining unsupported ones.
- `notes/coverage/` (`S-SP-CY-X`, `S-CY-CY-P`, `S-CO-CY-Z`, `S-SP-SP-S`, README
  "biggest gaps"), `notes/remaining-work.md`, `notes/tolerance-audit.md` if
  thresholds changed, `notes/run-status.md`, and a run report
  `notes/unsupervised-<date>-curved-curved.md` (what changed, matrix
  before/after, root causes, stalls, open items, suggested next work).
- Final full green check; push the branch; send the summary email.

# Definition of done

- The Step 1 matrix is green except cases explicitly documented as still
  unsupported (each an `xfail` with error text and a one-line diagnosis); at
  minimum `cylinder-minus-parallel-cylinder` and `sphere-minus-crossing-cylinder`
  pass.
- No previously passing test regresses; fixed cases also pass at 1e-3 and 1e3.
- If Step 6 is attempted: the suite is not slower than the baseline, and any
  speed-up changes no result.
- fmt and clippy clean; docs and notes updated; branch pushed; summary email
  sent.

# Non-goals

- Coincident or tangent configurations (done last run), partial overlap of curved
  coplanar outlines, pinched results.
- New surface types, elliptical-arc segments, non-uniform scale of extrusions,
  arc walls against curved surfaces (extrusion × quadric), STEP export.
- Plane-through-cone-apex at 1e3 and `d-hole-at-edge` at 1e-3 (known, separate).
- Partial/isolating boolean reassembly; viewer changes; Python API changes other
  than error messages.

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
`[jefscad2] unsupervised run <date> — curved-curved`. Do not commit
`summary-email.txt`.
