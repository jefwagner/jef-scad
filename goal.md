# Approval status

**Revision Approved**
2026-10-18 20:58 local time
jef

Revision supersedes the 2026-10-18 19:02 approval.

Spend cap: **$11.00**. Freeze at **$9.50**. Stop at **$10.25**.
Branch: `agent/run-2026-10-19` (continuation — do not cut a new branch).

Revision reason: the first leg of this run reached Tier 1.5 + partial M5 at
$4.39, then the session context was reset and the model was swapped for an older,
slower, slightly less capable one that is *more expensive per token*. The cap is
re-based accordingly, and the milestone order below is rewritten to front-load
the cheap, bounded acceptance wins so that a truncated run still lands a coherent
result instead of dying inside the hardest item.

---

# Goal

Continue **jefscad2** from its current state (Tier 1.5 accepted, M5 partial) to
**Tier 2**: close out M5 acceptance, then — only with budget to spare — pursue
spec-faithful analytic curved surfaces and M6.

Acceptance comes before spec fidelity. Where the faceted approximation already
meets an acceptance threshold, record that deviation honestly in
`notes/design-decisions.md` and move on; do not burn budget re-deriving the
analytic path until the acceptance ledger is green.

This is a continuation, not a restart. Do not redo M0–M4 and do not redo work
already merged on this branch.

# Progress at restart (read this before planning)

Committed at `aefc79b` on `agent/run-2026-10-19`.

**Green and not to be disturbed:**

- Tier 1.5 accepted: font glyph engraved in a cuboid (flush + poke), viewers.
- `cargo test`: 52 passed, 0 failed, 2 ignored.
- `pytest -v`: 49 passed, 0 failed.

**Exists, partial:**

- `geom.rs` has `Surface::Cylinder`, `Surface::Cone`, `Surface::Sphere` with
  `domain`/`eval`/`du`/`dv`/`normal`. No surface consumes them yet.
- `raycast.rs` has ray–cylinder, ray–cone, ray–sphere.
- `pis.rs` has `project_uv` and `distance_to_face_surface` for the curved
  surfaces.
- `compiler.rs` has `build_pyramid` (validated) and `build_sphere` (subdivided
  icosahedron, 1280 planar faces, 0.86% volume error at r=5).
- `py.rs` exposes `sphere(radius)`; `python/jefscad` adds `cylinder()` and
  `cone()` as **64-gon approximations** (extrude / pyramid), plus `sphere`.
- `tests/test_curved.py` has 4 passing tests: cylinder volume, cone volume,
  sphere volume, and cube − cylinder difference.

**Does not exist / stubbed:**

- Curved SSI, curved-face splitting, curved classification: `boolean.rs` returns
  `None` for curved surfaces in `planar_surface` and `project_to_surface`.
- Curved meshing: `mesher.rs` handles only `Plane` and `Extrusion`; curved faces
  fall through to uv triangulation (fine for the icosahedron, insufficient for a
  native curved lateral face).
- Native cylinder/cone builders are not written; only the approximations exist.
- `revolve` is absent.
- Selection operators (`select_contains`, `select_largest`, `select_closest_to`)
  are absent.
- Multi-solid reassembly exists structurally for planar cuts but is unverified
  against M5 acceptance.

**Known blocker, previously mis-diagnosed:**

- `union_overlapping_cubes` and `difference_overlapping_cubes` are `#[ignore]`d.
  The cause is **not** the Phase 4.5 coincident-patch rule table. It is that
  general SSI which terminates *on* a face boundary is not clipped, classified,
  and reassembled correctly. Treat this as core arrangement work, not a
  coincidence-table fix. Note: these are inline Rust unit tests and therefore
  rewritable per the test contract, but leaving them ignored requires a recorded
  reason in `notes/design-decisions.md` and a Python acceptance test that carries
  the real contract.

# Starting state

- Work in `/workspace`, inside the devcontainer, on `agent/run-2026-10-19`.
- Read `spec/index.md` first, then `architecture.md`, `geometry.md`,
  `boolean-ops.md`, `meshing-export.md`, `python-api.md`, `acceptance.md`, and
  `font-dice.md` as needed. `spec/` is normative.
- Read `notes/run-status.md` (accepted milestones, M5 partial details) and
  `notes/design-decisions.md` (choices already made) before coding.
- Existing tests are contracts. `cargo test` and `pytest -v` must stay green. Do
  not weaken, skip, or delete a committed acceptance test. If a test is
  genuinely wrong, change it in a separate commit that explains the old and new
  expectation, and record why in `notes/design-decisions.md`.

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

- Stay on `agent/run-2026-10-19`. Do not cut a new branch, never push to `main`,
  never force-push, never merge.
- One milestone-sized commit per sub-milestone below (small fixups may be
  separate commits). Short subject, body explaining what and why.
- Push the branch when done. The mounted bot credential is the remote auth.
- Record the restart commit and spend baseline in `notes/run-status.md` in the
  first commit of this leg.

# Milestone order

The order is deliberately acceptance-first. Each step must leave the suite green.
Do not start a step until the previous one is green or its blocker is recorded.

## M5.a — Settle the acceptance ledger (cheap, do this first)

- Add the M5 acceptance tests from `acceptance.md` §8 that are not yet written,
  asserting the spec's exact dimensions. In particular: cube 20³ − cylinder r=3
  overlapping the top 5 mm (result `7858.63 ± 1%`), cylinder `r=5,h=20` − block
  `z ∈ [-1,1]` (two solids, `450π ± 1%`), and the overlapping-cube union
  (`1500 ± 0.1%`) / intersection (`500 ± 0.1%`).
- Run them against current code and record, test by test, which are green and
  which are red. This ledger is the input to the rest of the plan.
- Record the faceted-approximation deviation (64-gon cylinder/cone; icosahedral
  sphere) in `notes/design-decisions.md`, stating which acceptance thresholds it
  satisfies.
- Housekeeping in the same commit or an adjacent one: remove the leftover
  `Arc2` unused-import warning and make `cargo fmt --check` and `cargo clippy`
  clean.
- **Acceptance:** the ledger exists in `notes/run-status.md`; suite green.

## M5.b — Selection and multi-solid

- Implement selection operators and Python bindings per `python-api.md` §5:
  `select_contains`, `select_largest`, `select_closest_to`, each evaluating to
  zero or one solid. Reuse the existing `pis` for containment.
- Verify multi-solid shell reassembly against the cylinder-cut-in-two case that
  M5.a already added.
- **Acceptance:** `select_contains` picks the component containing the probe,
  `select_largest` picks the larger, and a disjoint `select_contains` returns
  empty; the cut cylinder reports `num_solids() == 2` with each component
  watertight.

## M5.c — Overlapping-cube union and intersection (the real risk)

- Fix general SSI that terminates on a face boundary: clipping SSI loops to both
  face domains, classification at the boundary, and shell reassembly. This is
  arrangement work in `boolean.rs`, not the Phase 4.5 coincidence table.
- Re-enable `union_overlapping_cubes` and `difference_overlapping_cubes` (rename
  the difference one to match the acceptance language if the assertion changes),
  and delete the `#[ignore]` attributes.
- **Timebox: if this step has consumed more than roughly $3.50 of spend and is
  not yet green, stop.** Either reduce the failing case to a documented `Unsupported` with a
  precise reason in `notes/design-decisions.md`, or leave the tests ignored with
  a recorded rationale. Do not let this step consume the run.
- **Acceptance:** union volume `1500 ± 0.1%`, intersection `500 ± 0.1%`, both
  watertight and manifold as one solid; operands remain usable afterwards.

## M5.d — Spec fidelity for curved surfaces (only with budget to spare)

- Native `build_cylinder` / `build_cone` in `compiler.rs` using
  `Surface::Cylinder` / `Surface::Cone`, exposed through the Python API per
  `spec/python-api.md`.
- Curved meshing per `meshing-export.md` §4.3: uv boundary sampling plus
  longest-edge bisection refinement, never splitting shared b-rep boundary
  edges; sphere pole degeneracy handled as the spec describes.
- `revolve` per `geometry.md` §3.7 if it can be done without destabilising the
  mesh.
- `raycast`/`pis` unit tests for hits, misses, tangencies, and on-boundary
  points on cylinder, cone, and sphere.
- **Acceptance:** a native cylinder's lateral surface meshes watertight and
  within deflection; the three curved volumes still pass; the ray/PIS unit tests
  pass.

## M6 (bonus, only after all M5 acceptance is green and budget is comfortable)

- Torus primitive and meshing/PIS; volume `2π²Rr² ± 1%`.
- Constrained NURBS fallback for one non-uniform-scaled surface (e.g. sphere →
  ellipsoid): watertight, volume within 1% of the analytic ellipsoid.
- Tangency policy: two cubes touching at a face, union → clean join or a
  documented `Unsupported`; no sliver.
- Deflection sweep: halving deflection reduces sphere volume error; b-rep
  topology counts stay stable.
- Regression corpus: every earlier acceptance case still green.

## Stretch cleanup (never at the expense of M5/M6)

- `MeshViewer`: backface culling + feature-edge-only wireframe (the two
  backlogged viewer issues in `notes/run-status.md`).
- Hand-written `python/jefscad/_jefscad.pyi` listing every public name.
- Transform of a boolean/select node.
- Do these as small, separate commits and do not weaken acceptance for them.

# Tier definitions of done

Declare exactly one tier, based on the lowest unmet criterion.

**Tier 2 — curved/general CSG (must hit)**
- Tier 1.5 remains accepted (no regressions; `cargo test`/`pytest -v` green).
- M5.a–M5.c acceptance green, including cylinder/cone/sphere volumes, cube −
  cylinder, cylinder cut in two, selection, and overlapping-cube union/
  intersection.
- M5.d is spec fidelity, not a Tier 2 gate: if M5.a–M5.c are green and M5.d is
  not, declare Tier 2 and report the faceted-approximation deviation as "present
  but not spec-faithful" with the deviation recorded.

**Tier 3 — breadth/hardening**
- Tier 2 plus all M6 items green.

If a later-tier feature exists but an earlier criterion fails, declare the
earlier tier. Report partial features as "present but not accepted", naming the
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
- Every sub-milestone ends with the full `cargo test` and `pytest -v` runs
  recorded in `notes/run-status.md`.

# Budget and stop rules

- **Spend cap: $11.00.** Track with `uv run ~/tools/spend.py --cap 11`. A
  non-zero exit is a stop signal, not a suggestion.
- Spend baseline at restart: **$4.39**. Available headroom: about $6.61.
- Because the model is now more expensive per token, check spend at **every
  sub-milestone** and after any debugging loop longer than a few tool calls — not
  only at milestone boundaries.
- At **$8.50**, start writing the summary in parallel with the current step; do
  not start a new sub-milestone after this point.
- At **$9.50**, freeze new features: finish the current sub-milestone's
  acceptance, consolidate tests, and complete the summary.
- At **$10.25**, stop feature work entirely: fix only build/test breakage, write
  the report, push.
- At **$11.00** or a non-zero `spend.py`, stop immediately, even mid-milestone,
  and report the last coherent state.
- The cap bounds money, not time. If the session approaches its context limit,
  stop at a coherent sub-milestone and report rather than starting one that
  cannot be finished.
- If blocked, record the blocker, then either move to the next highest-value
  item or stop. Do not stretch a sub-milestone indefinitely.
- Do not spend budget on performance tuning, cosmetic refactors, STEP/NURBS
  breadth, or documentation beyond the required notes.

# Stop and report

Stop when the goal is met, the cap is exceeded, or work is blocked or the
context limit is near. Then:

1. Run the full suite one final time and record exact results.
2. Update `notes/run-status.md` and write or extend
   `notes/unsupervised-<date>.md` with: tier reached and why; sub-milestones
   completed; what works and what does not; test counts and failures; final
   spend; design decisions and surprises (including the faceted-approximation
   deviation and any `Unsupported` reduction); what you would do next; what a
   wiki proposal would have said (do not write one).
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

Confirm the devcontainer and tools, run the suite once to confirm the baseline
(52 Rust / 49 Python), record the restart commit (`aefc79b`) and spend baseline
($4.39) in `notes/run-status.md`, commit the revised goal and the baseline
record, then begin M5.a.
