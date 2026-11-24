# Approval status

**DRAFT — awaiting approval by jef.** Do not start work until this line is
replaced by an explicit approval with date/time.

Branch: `scale-robust-booleans` (already created by jef from `main`; the first
commit on it is the devcontainer/AGENTS.md housekeeping). Work on this branch.
Do not merge to `main`; push the branch.

Budget (Claude Code on jef's Pro plan — dollar spend is not observable; see
`AGENTS.md` → Budget): **7 ordered steps, at most 16 commits, at most 6 hours
wall-clock** from the recorded start time. Do not use `~/tools/spend.py`.

# Goal

Make boolean operations behave identically at any model scale, so that the
unit-scale octahedron (d8) with eight engraved face labels produces a watertight
manifold — without scaling the points up by 10×. This is the first half of
roadmap track 4 in `notes/remaining-work.md` ("SSI completeness and tolerance
robustness"); the detailed analysis is in `notes/scale-sensitivity-booleans.md`.

Today the same geometry works at 10× and fails at 1× with errors such as
`open result: edge N has 1 coedges`, `boolean: cut pcurve leaves its face uv
domain`, `mesh face N has zero area`, and `failed to triangulate face with
holes`. The cause is a cluster of hard-coded absolute tolerances, no handling of
spatially disjoint tools, all-or-nothing reassembly with opaque errors, and
bbox-based text fitting that ignores triangular faces.

# Starting state

- `/workspace`, branch `scale-robust-booleans`. Baseline measured 2026-11-24 on
  `main`: `cargo test` **184 passed / 2 ignored**; `pytest` **163 passed**.
  Re-measure before starting and record the numbers and start time in
  `notes/run-status.md`.
- `src/` is ~23k lines of Rust. Relevant files: `src/boolean.rs`, `src/mesh.rs`,
  `src/mesher.rs`, `src/tolerance.rs`, `src/coplanar.rs`, `src/dcel.rs`,
  `python/jefscad/dice.py`. Existing engraving tests: `tests/test_engrave_face.py`,
  `tests/test_engrave_labels.py`, `tests/test_face_frame.py`,
  `tests/test_dice_polytope_workflow.py`, `examples/dice-polytope.py`.
- The spec in `spec/` is normative. The original jefscad repo is not available.
  `notes/scale-sensitivity-booleans.md` is the primary analysis; its line
  references and constants may have drifted — search for them.

# Required reading

`AGENTS.md`, `notes/scale-sensitivity-booleans.md`, `notes/remaining-work.md`
(track 4 and "Other known gaps"), `spec/boolean-ops.md`, `spec/meshing-export.md`,
`notes/dice-polytope-plan.md`, `notes/design-decisions.md`.

# Steps (do in order; each ends with a green, committed tree)

Green means: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
`cargo test --features extension-module --lib`, and, after
`uv run maturin develop --features extension-module`, `pytest -v` all pass
(previously ignored tests may stay ignored). New regression tests that are
expected to fail until a later step must be marked `xfail`/`#[ignore]` with a
reason naming the step that fixes them, and un-marked in that step.

## Step 1 — Scale-parametrized regression suite (tests first)

Add tests, before touching any tolerance:

1. Octahedron (vertices `±s` on the axes) with a single square engraving
   (`0.3·s` × `0.3·s`, depth `0.2·s`) on **each of its 8 faces**, for
   `s ∈ {1, 2, 10, 20, 100}`. Assert success, watertight manifold, and volume
   equal to the `s=10` result scaled by `(s/10)^3` within a tight relative
   tolerance; assert identical face/edge/vertex counts across scales.
2. The same for the full 8-label engraving via `dice.engrave_labels`, using a
   size derived from the face inradius (≈ `0.4·s` for this octahedron) and depth
   `< 0.1·s`.
3. A face-orientation sweep: the same engraving applied to cube faces in all 6
   orientations plus the octahedron's 8 faces, at two scales.
4. Disjoint-tool tests: union of two spatially disjoint solids, and difference
   with two disjoint subtractors, must equal the combination of the individual
   results (volume and component count). Include a 1× and a 10× variant.
5. A small-part test: a ~1 mm-scale cuboid with a 0.1 mm-deep shallow engraving
   (to cover the case where a model is small in absolute units).

Record which tests fail at the start (expected: most 1× cases). Mark them per
the rule above. Commit.

## Step 2 — Tolerance audit and scene-scale tolerances

1. Inventory every hard-coded epsilon/threshold in `src/boolean.rs`,
   `src/mesh.rs`, `src/mesher.rs`, `src/coplanar.rs`, `src/dcel.rs`,
   `src/tolerance.rs` (`rg '1e-\d+'`). Write the table (location, value, role,
   absolute vs relative, decision) to `notes/tolerance-audit.md`.
2. Introduce (or extend `src/tolerance.rs` with) a single scale-aware tolerance
   source derived from the scene bounding-box diagonal (and, where a quantity is
   inherently local — e.g. a face's own extent — from that local scale). Replace
   absolute thresholds with relative ones. Dimensionless thresholds (cosines,
   parameter-space ratios) stay as they are; say so in the audit.
3. Keep scale-invariance as the invariant: results at scale `s` must equal the
   `s=1` results scaled by `s`. Un-mark the Step 1 tests that now pass.
4. Do not loosen tolerances to make a test pass at one scale; if a tolerance
   must change, derive it from scale and re-verify across all scales.

Commit (split the audit note and the code change into separate commits if
convenient).

## Step 3 — Bbox-disjoint fast path for union/difference

Implement partitioning by connected bounding-box overlap for union and
difference (and the n-ary forms used by `engrave_labels`): operands/tools whose
inflated bounding boxes do not overlap are processed independently and the
results are concatenated as separate shells/components, without running
surface–surface intersection across unrelated face pairs. Intersection with a
disjoint operand is empty. Preserve color propagation and the existing
left-operand-wins coincidence rules. Un-mark the Step 1 disjoint-tool tests.
Add a test showing the multi-tool engraving no longer runs SSI across disjoint
tool pairs (e.g. via a counter exposed to tests, or timing-free structural
assertion). Commit.

## Step 4 — Diagnosable, partially-isolating reassembly

1. Make the `open result: edge N has K coedges` family of errors report the
   originating faces/operands (and, for engraving, the tool or face index where
   known) in addition to the edge id. Errors remain `RuntimeError` in Python
   with a message that names the offending operation.
2. When a boolean is composed of independent components (from Step 3), a failure
   in one component must be reported as that component's failure, naming it,
   rather than invalidating the diagnostics for the whole result. It is fine —
   and expected — that the overall operation still returns an error; the goal is
   an actionable message.
3. Tests asserting the new error text for at least two failure classes (use
   deliberately impossible cuts).

Commit.

## Step 5 — Shape-aware text fitting and guard rails in `dice.py`

1. Replace the bbox-based auto-size in `_fitted_face_text` / the face-size
   logic with one based on the face's inscribed radius (distance-to-boundary of
   the face outline from the text anchor), or glyph-outline containment in the
   face outline. Triangles must get text that fits inside the face.
2. Add a warning (`warnings.warn`, a dedicated `UserWarning` subclass) when
   `depth` exceeds the local part thickness along the face normal (tool would
   exit the solid through a non-target face), and when explicit `size` exceeds
   the face's inscribed fit. Warnings, not errors; existing valid calls must be
   unchanged.
3. Tests: auto-sized labels on octahedron faces at `s=1` are contained in the
   face; warnings fire for the two cases; cube behavior is unchanged.

Commit.

## Step 6 — End-to-end acceptance and the notebook

1. The original reproducer from `notes/scale-sensitivity-booleans.md` with an
   inradius-based `size` and `depth` less than the part thickness, **at unit
   scale**, produces a watertight manifold with all 8 labels; add it as a test.
2. Update `examples/dice-polytope.py` (marimo) to use the unit-scale octahedron
   with auto-fit text and shallow depth, or add a clearly named second cell/
   notebook demonstrating it. The notebook must import and its cells must run
   headlessly (`python examples/dice-polytope.py` or the project's marimo check).
3. Export an STL at unit scale and verify it re-imports, is watertight, and its
   volume matches the expected value from the scaled-up version within
   tolerance.

Commit.

## Step 7 — Docs, notes, report

1. `notes/remaining-work.md`: tick the scale-robustness items, mark the
   `scale-sensitivity-booleans.md` item resolved or partially resolved (state
   exactly what is still open), update the baseline counts and the SSI support
   matrix section if touched.
2. `notes/scale-sensitivity-booleans.md`: set status to resolved/partial with a
   short results section (before/after table over the scale matrix).
3. `notes/run-status.md` (append) and `notes/unsupervised-2026-11-24-scale-robust-booleans.md`
   (the run report: what was done, what was learned, tolerances changed, known
   gaps).
4. `spec/boolean-ops.md`: add the scale-invariance requirement and the
   disjoint-component rule if not already stated.
5. Final commit, push the branch, send the summary email.

# Definition of done

- The unit-scale d8 with 8 inradius-fitted labels is a watertight manifold; the
  same model at scales 1, 2, 10, 20, 100 yields identical topology and volumes
  scaling as `s^3`.
- Disjoint unions/differences work and are checked by tests.
- Remaining hard-coded absolute tolerances are either removed or listed and
  justified (dimensionless) in `notes/tolerance-audit.md`.
- Boolean failure messages identify the offending operation/face/tool, not just
  an edge id.
- `dice.py` fitting is shape-aware and warns on over-deep or over-large cuts.
- Full suite green (cargo test, extension-module lib test, pytest, fmt, clippy,
  maturin develop); no test count regressions versus the recorded baseline
  except intentional, noted marker changes.
- Notes, spec, and remaining-work updated; branch pushed; **not merged to
  `main`**.

# Non-goals

- New surface types (torus, revolution, NURBS), arc-profile extrusion SSI,
  extrusion-vs-curved SSI, curved coincidence semantics — separate runs.
- STEP export, documentation/Sphinx/stubs.
- Transforming boolean/select results (still unsupported).
- Performance work beyond the fast path in Step 3.
- Changing public Python API signatures except for additive warnings; no
  breaking changes to `dice` call signatures.

# Process guards

- **Tests first, then fix.** Do not change a tolerance without a failing
  regression test that it fixes and a passing multi-scale sweep afterward.
- **Never weaken or delete an existing test** to get green. If an existing test
  is genuinely wrong, record why in `notes/` and in the commit message.
- Prefer scale-derived tolerances over larger constants. A fix that only works
  at one scale is not a fix.
- Keep each commit green; commit after every step (and sub-step if large). Do
  not leave uncommitted work for more than one step.
- Do not edit `goal.md` or `AGENTS.md` except for an outright error (note it).
- Do not install system packages; Python/Rust dependencies only if essential and
  recorded in the report.
- **Stall rule:** two consecutive failed attempts at the same sub-problem →
  write findings to `notes/`, mark the related tests with a reason, and either
  continue with the next step or stop and report. Do not spend the whole run on
  one stubborn case (the most likely trap is a unit-scale octahedron label that
  still fails after Steps 2–3 for a genuine geometric reason; if so, document the
  specific label/face and minimal reproducer and proceed).

# Budget and stop rules

- Record the start time (`date -Is`) in `notes/run-status.md` at the beginning;
  re-check with `date` after each step.
- At **4.5 h** or after **12 commits**: begin the summary and run no new step
  beyond finishing the current one; skip to Step 7.
- At **6 h** or **16 commits**: stop immediately, commit what is green, report.
- If any usage-limit/rate-limit message from the plan appears: commit the green
  state, write the notes and email, and stop.
- If a step would require leaving the tree red at the end of the run, revert it
  (keep the tests as marked xfail with notes) rather than commit broken code.

# Stop and report

1. Final counts (cargo, extension-module lib, pytest), branch tip, status of the
   Definition of done item by item, and known gaps.
2. Update notes as in Step 7; commit; push `scale-robust-booleans`. Do not merge.
3. Email jefwagner@gmail.com with subject
   `[jefscad2] unsupervised run 2026-11-24 — scale-robust booleans`, same
   content as the run report plus consumption: steps completed, commit count,
   wall-clock. (No dollar figure: spend is not observable on the Pro plan.) Send
   with `msmtp -t < summary-email.txt`.

# First action

Run `date -Is`, confirm the branch is `scale-robust-booleans` and the tree is
clean (the housekeeping commit and this approved `goal.md` should already be
committed), run the full suite and record the
baseline and start time in `notes/run-status.md`, then begin Step 1.
