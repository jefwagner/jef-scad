# Approval status

**Approved**.
2026-11-24 18:16 local time
jef

Branch: `agent/anisotropic-uv` (if it doesn't exist before first commit create
from main). Work on this branch. Do not merge to `main`; push the branch.

Budget (Claude Code on jef's Pro plan — dollar spend is not observable; see
`AGENTS.md` → Budget): **6 ordered steps, at most 14 commits, at most 5 hours
wall-clock** from the recorded start time. Do not use `~/tools/spend.py`.

# Goal

Finish scale robustness of the planar/extrusion boolean path, then *measure*
(and cheaply fix) scale robustness of the curved-surface path. This is the
remaining half of roadmap track 4 in `notes/remaining-work.md`.

Two parts:

1. **Anisotropic uv tolerances.** Natural uv of a line-extrusion wall has `u`
   (normalized segment parameter) in `[0, 1]` and `v` in model units, but
   `pip2d`, `brep::point_in_face` and several `boolean.rs` sites use one
   isotropic tolerance derived from the uv bounding-box diagonal. Consequences
   already observed: squares on the octahedron fail at s = 1e5 (`cut pcurve
   leaves its face uv domain`, the only remaining xfail) and at s <= 1e-8
   (`open result`); the uv `OnBoundary` verdict misfired on tiny walls during
   the flush-cap fix (`notes/unsupervised-2026-11-24-compile-cache.md`,
   "Decisions and lessons"). Make uv tolerances per-axis (each axis scaled by
   its own extent) wherever a uv point is compared with a face's loops.
2. **Curved-surface scale sweep.** Cylinders, cones and spheres have never been
   tested across scales. Measure first, then fix only what a failing test proves
   is a scale problem: absolute thresholds in `numeric.rs` (`scale =
   p.length().max(1.0)`, ~7 places), `boolean.rs` marching step
   `(0.004 * scale).max(1e-4)` (two sites), and the `1e-12`..`1e-15`
   degeneracy tests listed in `notes/tolerance-audit.md` ("Still absolute or
   unit-assuming").

# Starting state

- `/workspace`, branch `anisotropic-uv` from `main` (`f08665c`). Baseline:
  `cargo test` 192 passed / 2 ignored; `cargo test --features extension-module
  --lib` 199 / 2; `pytest` 337 passed / 1 xfailed (~1m20s); fmt and clippy
  clean. Re-measure and record numbers and the start time (`date`) in
  `notes/run-status.md`.
- Compile results are now cached per node (`src/py.rs`), so tests are fast; if
  you add a Rust-side cache concern, note it.
- Principles already in `spec/boolean-ops.md` §11.1: tolerances are
  `eps_rel × (length scale of what is compared)`; only floor is
  `tolerance::MIN_SCALE`; areas scale as length²; angles/cosines/normalized
  parameters keep fixed thresholds; a point is tested against a face only in
  that face's natural uv.
- The spec in `spec/` is normative; the original jefscad repo is unavailable.
  Line numbers in notes drift — search for names and constants.

# Required reading

`AGENTS.md`, `notes/remaining-work.md` (track 4), `notes/tolerance-audit.md`,
`notes/unsupervised-2026-11-24-compile-cache.md`,
`notes/unsupervised-2026-11-24-scale-robust-booleans.md`,
`spec/boolean-ops.md` (§3.1.1, §11.1), `src/brep.rs` (`point_in_face`,
`face_uv_contours`, loop eps and edge scales), `src/pip2d.rs`,
`tests/test_scale_robust.py`, `tests/test_curved.py`, `tests/test_tier2.py`.

# Steps (do in order; each ends with a green, committed tree)

Green means: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
`cargo test --features extension-module --lib`, and, after
`uv run maturin develop --features extension-module`, `pytest -v` all pass
(existing xfails may stay until the step that fixes them). New tests expected to
fail until a later step are marked `xfail`/`#[ignore]` with a reason naming that
step and un-marked in that step.

## Step 1 — Pin the anisotropy failures (tests first)

- Rust unit tests that build a tall-thin natural-uv extrusion wall (`u` extent 1,
  `v` extent 1e-8 and 1e8, separately) and show that `point_in_face` / the
  face-boundary classification gives the right verdict for points clearly
  inside, clearly outside and on the boundary along each axis. Expected to fail
  where the isotropic eps is wrong; mark accordingly.
- Python: squares on the octahedron at s = 1e5 (already xfail), 1e-8 and 1e-9
  (currently `pytest.raises`); keep them as the end-to-end targets.
- Record in `notes/run-status.md` which exact sites compute the isotropic eps
  (search `diagonal`, `eps`, `uv scale`, `tol` in `brep.rs`, `pip2d.rs`,
  `mesher.rs`, `boolean.rs`) — a short table is enough.

## Step 2 — Per-axis uv tolerance

- Introduce one small helper (for example a `UvScale { u, v }` computed from a
  face's uv bounding box with `MIN_SCALE` floors) and use it at every site where
  a uv point is compared with a face's loops or a uv distance is thresholded.
  Prefer replacing the isotropic distance by a scaled distance
  `hypot(du / su, dv / sv)` against a dimensionless eps, instead of two
  separate comparisons, so circles/ellipses keep working.
- Do the sites one file at a time, running the full suite after each file; the
  tolerance code is used by every boolean and a regression is the main risk. Stop
  and revert a site if it breaks existing tests twice (stall rule) and record why.
- Keep `cut_runs_along_boundary` (3D check); you may remove it only if the
  per-axis test makes it redundant *and* the 28 flush-cap tests still pass.

## Step 3 — Close the planar scale range

- Un-xfail squares at 1e5; make 1e-8 and 1e-9 either work or keep raising a
  clear error (not a silent result). Two numeric attempts per remaining
  failure, then document and move on (stall rule).
- Extend `test_extreme_scale_squares` and the labels sweep to the widest range
  that passes; record the validated range in `notes/tolerance-audit.md`.

## Step 4 — Curved-surface scale sweep (measure only)

- New `tests/test_scale_curved.py`: for each scale in {1e-3, 1e-2, 1, 1e2, 1e3}
  (add 1e-4 / 1e4 if cheap): cylinder − cylinder (crossing axes), cylinder −
  cuboid, sphere − cuboid, cone − cuboid (a flat cut), and sphere ∩ cylinder.
  Assert watertight, manifold, `num_solids`, and volume scaling as `s³`
  against the unit-scale result within the curved-mesh tolerance already used
  by `tests/test_curved.py` (look at how it chooses `rel`).
- Mark each failing combination `xfail` with the exact error text. Produce a
  table (case × scale → ok / error text) in `notes/tolerance-audit.md`. This
  step changes no kernel code.

## Step 5 — Fix what the sweep proves is scale-dependent

- For each failing case, decide whether the cause is an absolute threshold from
  the "still absolute" list. Convert only those to relative (scale = coordinate
  magnitude or the relevant bounding box, floored at `MIN_SCALE`), one
  threshold per commit-sized change, rerunning the sweep and the full suite.
- If a failure is not a scale problem (a real curved-SSI gap such as an
  unimplemented configuration), leave the xfail, and record it in
  `notes/remaining-work.md` track 4 with the error text. Do not start new SSI
  algorithms.
- Optional bonus only if budget remains after Step 6 is otherwise done: apply
  the `dice` depth warning to `engrave_on_face` (needs one compile; now cheap).

## Step 6 — Docs, notes, report

- `spec/boolean-ops.md` §11.1: state the per-axis rule and the validated scale
  ranges (planar and curved).
- Update `notes/remaining-work.md` (baseline, track 4 items), `notes/
  tolerance-audit.md` (table of changes, remaining-absolute list, sweep table),
  `notes/run-status.md` (new run entry), and a run report
  `notes/unsupervised-<date>-anisotropic-uv.md` (what changed, measurements,
  decisions, stalls, open items).
- Final full green check; push the branch; send the summary email.

# Definition of done

- A single per-axis uv tolerance mechanism is used wherever a uv point is
  compared with a face's loops; no isotropic bounding-box-diagonal eps remains
  at those sites (list any exception and why in the report).
- Squares at 1e5 pass (xfail removed) or the reason is documented after two
  attempts; 1e-8 and 1e-9 either work or raise a clear error, never a silent
  uncut result.
- The curved sweep table exists, every failing cell is an xfail with its error
  text, and the scale-caused ones are fixed or have a recorded reason.
- No previously passing test regresses; fmt and clippy clean; branch pushed;
  summary email sent.

# Non-goals

- New SSI algorithms, new surface types (torus, revolve, NURBS), STEP export,
  viewer changes.
- Partial/isolating boolean reassembly.
- Changing the public Python API (other than error messages).
- Re-deriving the meshing tolerances beyond what a failing test requires.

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
`[jefscad2] unsupervised run <date> — anisotropic uv`. Do not commit
`summary-email.txt`.
