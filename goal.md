# Approval status

**Approved**
2026-10-18 19:02 local time
jef

Spend cap: **$6.00**.
Branch: `agent/run-2026-10-19`, created from `main` after merging
`agent/run-2026-10-18`.

---

# Goal

Continue **jefscad2** from its accepted **Tier 1.5** state to **Tier 2**:
implement the remaining M5 work (curved primitives, curved SSI, curved meshing,
selection, multi-solid, and coincident union/intersection) with the normative
design in `spec/`.

If all of M5's acceptance is green and spend is comfortably below the cap, and
if the session still has room, continue into **M6** (Tier 3): torus, the
constrained NURBS fallback, tangency policy, deflection sweep, and a regression
corpus.

This is a continuation, not a restart. Do not redo M0–M4. The base already
passes 50 Rust tests and 45 Python tests and has a human-accepted Tier 1.5
(font glyph engraved in a cuboid, flush and poke-through; marimo viewers).

# Starting state

- Work in `/workspace`, inside the devcontainer, on a clean tree.
- Base branch: `main` (which contains the merged `agent/run-2026-10-18`).
  Create `agent/run-2026-10-19` from `main` before any work.
- Read `spec/index.md` first, then `architecture.md`, `geometry.md`,
  `boolean-ops.md`, `meshing-export.md`, `python-api.md`, `acceptance.md`, and
  `font-dice.md` as needed. `spec/` is normative.
- Read `notes/run-status.md` (accepted milestones, known viewer issues) and
  `notes/design-decisions.md` (choices already made) before coding.
- Existing tests are contracts. `cargo test` (50 passed) and `pytest -v`
  (45 passed) must stay green. Do not weaken, skip, or delete a committed
  acceptance test. If a test is genuinely wrong, change it in a separate commit
  that explains the old and new expectation, and record why in
  `notes/design-decisions.md`.

# Ground rules

- `goal.md` controls scope/process; `spec/` controls design. If they conflict on
  design, `spec/` wins.
- If the spec is ambiguous, choose the simplest option consistent with its
  invariants, record it in `notes/design-decisions.md`, and continue. Do not
  stop to ask questions; this is unsupervised.
- Do not edit `goal.md` or `AGENTS.md` except to correct an outright error;
  note the correction in the run summary.
- Keep the tree buildable and the suite green at every commit. Never commit a
  known-broken milestone.
- Single Rust crate, module boundaries per `spec/architecture.md`. Allowed
  dependencies are unchanged: `pyo3` (optional, `extension-module`),
  `pyo3-stub-gen` (optional), `ttf-parser`. No geometry/NURBS/linear-algebra/
  triangulation/tolerance crates, no PRNG crate.
- Python: `pytest`, `anywidget`. Keep `.devcontainer/setup-python.sh`,
  `pyproject.toml`, and `uv.lock` in agreement.
- `~/wiki/` is read-only; never write it and do not write wiki proposals during
  this run. Note in the summary what a proposal would have said.
- No secrets in the repo. Commit identity is the bot account.

# Git and process

- Create `agent/run-2026-10-19` from `main` as the first action.
- One milestone-sized commit per milestone (small fixups may be separate
  commits). Short subject, body explaining what and why.
- Never push to `main`, never force-push, never merge.
- Push the branch when done. The mounted bot credential is the remote auth.
- Before starting, record the starting commit and spend baseline in
  `notes/run-status.md`. Commit the approved goal and the pending
  run-status/acceptance notes as the start-of-work commit.

# Milestone order

The order is risk-first and keeps acceptance visible early. Do not start a
milestone until the previous one's acceptance is green or its blocker is
recorded.

## M5.0 — Coincident union/intersection (planar)

- Extend Phase 4.5 (`spec/boolean-ops.md` §7) beyond difference: resolve
  coincident planar patches for `union` and `intersection` using the outward
  normal (aligned/anti-aligned) and the keep table.
- Remove the current `Unsupported` for these cases; keep difference behaviour
  and all existing tests intact.
- **Acceptance:** two overlapping cubes (e.g. 10³ at origin and 10³ translated
  `(5,0,0)`): union volume `1500 ± 0.1%`, intersection `500 ± 0.1%`, both
  watertight/manifold and one solid; touching (anti-aligned) face cases behave
  per the rule table. Operands remain usable.

## M5.1 — Curved primitives, meshing, and PIS

- Surfaces per `spec/geometry.md` §3.2–3.4: cylinder, cone, sphere; revolution
  per §3.7. Compiler primitives and the Python API (`cylinder`, `cone`,
  `sphere`, `revolve`) per `spec/python-api.md`.
- Transforms: respect the surface-substitution table (`geometry.md` §5).
  Non-uniform scale that needs NURBS remains `Unsupported` before Tier 3.
- Curved meshing: uv boundary sampling plus longest-edge bisection refinement
  (`meshing-export.md` §4.3), never splitting shared b-rep boundary edges.
  Sphere pole degeneracies handled as the spec describes.
- `raycast`/`pis` for cylinder, cone, sphere (and revolution where needed);
  on-boundary checks.
- **Acceptance:** sphere `r=5` volume `523.60 ± 1%`; cylinder `r=3,h=10`
  volume `282.74 ± 1%`; cone `r=3,h=10` volume `94.25 ± 1%`; all watertight and
  outward-oriented. Ray/PIS unit tests for hits, misses, tangencies, and
  on-boundary points.

## M5.2 — Plane–curved SSI and curved-face splitting

- Plane–cylinder SSI: circle for a perpendicular plane, ellipse for a tilted
  plane (`boolean-ops.md` §3.2). Plane–sphere at least for the acceptance cut;
  cone as needed. At least one curved–curved case for M5 completeness.
- Curved-face trimming/splitting with the existing uv arrangement: pcurves on
  cylinder/cone/sphere, cut edges shared by both faces, node snapping.
- **Acceptance:** cube 20³ minus cylinder `r=3` overlapping the top 5 mm:
  removed `45π ≈ 141.37`; result `7858.63 ± 1%`; watertight and one solid.

## M5.3 — Multi-solid, selection, and M5 close-out

- Multi-solid shell reassembly for a cut that separates one solid into two
  (already structurally present; verify with the acceptance case).
- Selection operators and Python bindings: `select_largest`,
  `select_closest_to`, `select_contains` (`python-api.md` §5), evaluating to
  0 or 1 solid.
- **Acceptance:** cylinder `r=5,h=20` minus block `z ∈ [-1,1]` → `num_solids()
  == 2`; sum of volumes `450π ≈ 1413.72 ± 1%`; each component watertight.
  Selection picks the component containing the probe, `select_largest` picks the
  larger, disjoint `select_contains` returns empty. All M5 acceptance cases in
  `acceptance.md` §8 are green.

## M6 (bonus, only after all M5 acceptance is green)

- Torus primitive and meshing/PIS; volume `2π²Rr² ± 1%`.
- Constrained NURBS fallback for one non-uniform-scaled surface (e.g. sphere →
  ellipsoid): watertight, volume within 1% of the analytic ellipsoid.
- Tangency policy: two cubes touching at a face, union → clean join or a
  documented `Unsupported`; no sliver.
- Deflection sweep: halving deflection reduces sphere volume error; b-rep
  topology counts stay stable.
- Regression corpus: every earlier acceptance case still green.

## Stretch cleanup (only if it does not jeopardize M5/M6)

- `MeshViewer`: backface culling + feature-edge-only wireframe (the two
  backlogged viewer issues in `notes/run-status.md`).
- Hand-written `python/jefscad/_jefscad.pyi` listing every public name.
- Transform of a boolean/select node; arc profile segments in extrusions.
- Do these as small, separate commits and do not weaken acceptance for them.

# Tier definitions of done

Declare exactly one tier, based on the lowest unmet criterion.

**Tier 2 — curved/general CSG (must hit)**
- Tier 1.5 remains accepted (no regressions; `cargo test`/`pytest -v` green).
- M5.0–M5.3 acceptance green, including cylinder/cone/sphere volumes, cube −
  cylinder, cylinder cut in two, selection, and overlapping-cube union/
  intersection.

**Tier 3 — breadth/hardening**
- Tier 2 plus all M6 items green.

If a later-tier feature exists but an earlier criterion fails, declare the
earlier tier. Report partial features as “present but not accepted”, naming the
failing test. A partial but clean, tested result is preferred over a large
broken one.

# Test contract

- Tier (a): inline `#[cfg(test)] mod test` per module; may be rewritten as
  internals change.
- Tier (b): `tests/` black-box Python tests against the public API; once
  committed, do not weaken, skip, or delete.
- Oracles: watertightness from triangle edge incidence, manifold orientation,
  divergence-theorem volume vs analytic values, containment probes, STL/OBJ
  round-trip. Never use the kernel's mesher as the only oracle.
- Every milestone ends with the full `cargo test` and `pytest -v` runs recorded
  in `notes/run-status.md`.

# Budget and stop rules

- **Spend cap: $6.00.** Track with `uv run ~/tools/spend.py --cap 6`. A non-zero
  exit is a stop signal, not a suggestion.
- Check spend at every milestone boundary and after any long debugging loop.
- At **$4.50**, freeze new features: finish the current milestone's acceptance,
  consolidate tests, and begin the summary.
- At **$5.50**, stop feature work entirely: fix only build/test breakage, write
  the report, push.
- At **$6.00** or a non-zero `spend.py`, stop immediately, even mid-milestone,
  and report the last coherent state.
- The cap bounds money, not time. If the session approaches its context limit,
  stop at a coherent milestone and report rather than starting a milestone that
  cannot be finished.
- If blocked, record the blocker, then either move to the next highest-value
  item or stop. Do not stretch a milestone indefinitely.
- Do not spend budget on performance tuning, cosmetic refactors, STEP/NURBS
  breadth, or documentation beyond the required notes.

# Stop and report

Stop when the goal is met, the cap is exceeded, or work is blocked or the
context limit is near. Then:

1. Run the full suite one final time and record exact results.
2. Update `notes/run-status.md` and write `notes/unsupervised-<date>.md` with:
   tier reached and why; milestones completed; what works and what does not;
   test counts and failures; final spend; design decisions and surprises; what
   you would do next; what a wiki proposal would have said (do not write one).
3. Commit the summary on the work branch and push the branch.
4. Email **jefwagner@gmail.com only**, subject
   `[jefscad2] unsupervised run <date>`, with the same content plus the final
   spend line. Use `msmtp -t < summary-email.txt`.
5. If `msmtp` fails, say so in the committed summary and stop; do not retry in a
   loop.

# Non-goals

- STEP export or import; arbitrary NURBS surfaces beyond the spec's constrained
  fallback; text shaping/kerning (`rustybuzz`); the OpenSCAD language or file
  format; a desktop GUI; exact Shewchuk predicates; performance work;
  multi-font/unicode coverage beyond a single glyph outline.
- Do not copy code or tests from `~/projects/jefscad`; it is unavailable and
  this is a clean-room build from `spec/`.
- Do not expand the Python API beyond `spec/python-api.md` without recording the
  reason.

# First action

After approval: confirm the devcontainer and tools, record the starting commit
and spend baseline, commit the approved goal, create
`agent/run-2026-10-19` from `main`, read `spec/index.md` and the relevant
pages, then begin M5.0.
