# Approval status

**Approved**
2026-10-19 16:30 local time
jef

Spend cap: **$10.00**. Freeze at **$8.50**. Stop at **$9.25**.
Branch: `agent/run-2026-10-19` (continuation; do not cut a new branch).

Context: the two earlier legs of work on this branch spent about **$4.60** in
total and reached Tier 1.5 + partial M5. The cap above is for the new session;
if the session counter restarts, treat `$4.60` as already spent against the
experiment.

---

# Goal

Finish **M5.c**: implement the coplanar-group pass defined in
`spec/boolean-ops.md` §7.3 so that coincident planar faces are resolved by the
§7.1 outline algebra. That makes union and intersection of partially overlapping
solids work, and lets the two `#[ignore]`d Rust tests and the two
`xfail(strict=True)` Python tests be removed by *fixing the code*, not by
weakening them.

Only after M5.a–M5.c are all green, and only with budget to spare, continue into
**M5.d** (native cylinder/cone builders and uv-grid curved meshing) and then
**M6**. M5.d is not a Tier 2 gate.

# Starting state

- Work in `/workspace`, inside the devcontainer, on `agent/run-2026-10-19`,
  starting at `e9055d3` (the spec change that defines §7.1/§7.3).
- `cargo test`: 52 passed, 0 failed, 2 ignored.
- `pytest -v`: 57 passed, 2 xfailed.
- `cargo fmt --check` clean; `cargo clippy --all-targets` warning-free.
- The xfails/ignores are the *only* red items and they are the target of this
  run.

# Required reading, before any code

1. `spec/index.md`, then `spec/boolean-ops.md` **§5–§9**, with §7.1 and §7.3 as
   the normative rules for this run.
2. `spec/acceptance.md` §8 (the overlapping-cube union/intersection cases).
3. `notes/design-decisions.md`, especially the "M5.c blocked at the time" entry:
   it records the 2-cycle root cause and why 3D rim-vertex repair was abandoned.
4. `notes/run-status.md`, the M5 ledger table.

# What exists

- `src/boolean.rs` runs Phase 1 (SSI) → Phase 2 (clip) → Phase 3 (split edges) →
  Phase 4 (`build_face_candidates`) → a face-level Phase 4.5 coincidence pass →
  Phase 5 (classification) → Phase 6 (`reassemble`).
- The current Phase 4.5 collects coincident planar pairs, skips B's copies for
  difference, and returns `Unsupported` for union/intersection.
- `src/pip2d.rs` (point-in-polygon, bezier-aware) and `src/dcel.rs` (cycle
  enumeration) are standalone-tested and should be reused.
- `src/brep.rs` `point_in_face`, `src/boolean.rs` `project_to_surface`,
  `plane_of`, `faces_overlap`, `planes_coincident`, `outward_normal`,
  `snap_vertex`, `split_edges`, `pcurve_for_edge_on_face` already do most of the
  plumbing.

# Work plan (do it in this order)

## Step 1 — 2D core, standalone and test-first

New module `src/coplanar.rs` (register in `lib.rs`). No 3D, no solids:

- Represent a group member as `{ face: Option<FaceId>, surface: SurfaceId,
  loops_uv: Vec<Vec<Point2>>, sense: FaceSense }`.
- Function: given members and `(op, relation per pair)`, produce the surviving
  region as loops in `uv` (outer CCW, holes CW). Implement union, intersection,
  difference, symmetric difference over polygonal outlines, reusing `pip2d` for
  containment and the existing arrangement/ear-clipping helpers where they fit.
- Rust unit tests **first**, asserting the §7.3 reference checks: two unit
  squares offset half a side in `u`, aligned members → union area 1.5,
  intersection 0.5, difference 1.0, symmetric difference 1.0. Anti-aligned
  members → intersection produces **no loops at all**; union is the symmetric
  difference; difference is A unchanged.
- Add cases: contained outline (small square inside a big one, which is the
  flush dice case), identical outlines, disjoint outlines, and a member with a
  hole (square with a square hole).

Do not proceed until these pass. If the 2D core does not pass quickly, stop and
report — that is the signal that the run should not attempt integration.

## Step 2 — integration into `boolean.rs`

- Group members by coincident *surface* (planar only; leave non-planar
  coincident pairs `Unsupported` or exactly-identical keep-one as the spec says).
- A face joins at most one group per operation. Iterate members in id order for
  determinism; tie-breaks by lowest face id.
- For each group: project every loop of every member to `uv`, run Step 1, emit at
  most one face from the region (reuse the surviving member's `surface`,
  `provenance`, and face sense; flip sense/loops for anti-aligned cases as the
  table requires), and drop every member face and its coedges.
- Crossings: compute the crossing parameter **once in `uv`**, split the shared
  b-rep edge there with the existing `split_edges`, and make the merged loop and
  the adjacent non-coplanar face use the same edge and vertex. Never create a
  duplicate edge (the flush case in §7.2 is the historical witness: a duplicate
  edge makes three coedges and fails validation).
- When splitting an edge that is used by a non-coplanar face, re-derive that
  face's pcurve per sub-edge (`pcurve_for_edge_on_face`); do not reuse the
  parent pcurve blindly, because `split_edges` assumes a shared parameterization
  that only holds for straight pcurves.
- Keep the pass *before* Phase 5 classification, and leave non-coincident
  neighbours to PIS as today.

## Step 3 — retire the markers

- Delete `#[ignore]` from `union_overlapping_cubes` and
  `difference_overlapping_cubes` in `src/boolean.rs`; if the assertions are not
  about volume, extend them to assert watertight/manifold and the analytic
  volumes (union 1500, difference 1000… derive from the operands, do not weaken).
- Delete the two `@pytest.mark.xfail(strict=True)` markers in
  `tests/test_tier2.py`.
- Add the anti-aligned ("kissing") cases the new table defines:
  two cubes touching at a face — union volume equals the sum, watertight, one
  solid; intersection is **empty** (`num_solids() == 0`, `mesh()` raises).
- Add a contained-outline case (small cube on the face of a big one) for union
  and difference, to prove the algebra reduces to the old keep/drop.

## Step 4 — optional, only with budget to spare: M5.d

Native `build_cylinder` / `build_cone` using `Surface::Cylinder` / `Cone`, and
uv-grid curved meshing per `meshing-export.md` §4.3 (uv boundary sampling plus
longest-edge bisection, never splitting shared b-rep boundary edges). Then the
curved acceptance volumes must still pass with the analytic builders.

# Acceptance (definition of done for M5.c)

- The 2D unit tests of Step 1 are green.
- `cargo test` green with **zero ignored** tests.
- `pytest -v` green with **zero xfail** markers.
- Overlapping cubes: union `1500 ± 0.1%`, intersection `500 ± 0.1%`, both
  watertight and manifold, one solid each.
- Kissing cubes: union volume is the sum and watertight; intersection empty.
- The full Tier 1 / Tier 1.5 suite still green, including the flush and
  poke-through glyph cases (these are the regression guard for the pass that is
  being replaced).
- No `Unsupported` from any planar coincident group.

# Tier declaration

- **Tier 2** requires Tier 1.5 still accepted plus all M5.a–M5.c acceptance
  above. M5.d is not a gate; if M5.d is not done, say so plainly.
- Do not declare Tier 2 while any of the above is red. Report partial work as
  "present but not accepted", naming the failing test.

# Test contract

- Tier (a) inline Rust tests may be rewritten as internals change; tier (b)
  `tests/` Python tests may not be weakened, skipped, or deleted. Removing an
  `xfail` or `#[ignore]` because the code was fixed is required; removing one
  because the test is inconvenient is forbidden.
- Oracles: watertightness from triangle edge incidence, manifold orientation,
  divergence-theorem volume against analytic values, solid counts, containment
  probes. Never accept "it compiled" or the kernel's mesher as the only oracle.
- If the spec is ambiguous, choose the simplest option consistent with §7.1/§7.3,
  record it in `notes/design-decisions.md`, and continue. Do not stop to ask.

# Budget and stop rules

- Cap **$10.00** for this session; `uv run ~/tools/spend.py --cap 10`.
- Check spend after Step 1's tests, after integration first runs the acceptance
  tests, and at every step boundary.
- At **$7.50** start writing the summary alongside the current step; do not start
  a new step after that.
- At **$8.50** freeze features: finish the current step, consolidate tests,
  finish the summary.
- At **$9.25** stop feature work entirely: fix only build/test breakage, write
  the report, push.
- At **$10.00** or a non-zero `spend.py`, stop immediately and report the last
  coherent state.
- Process guards learned in run 2: do **not** attempt 3D rim-vertex repair; do
  **not** re-derive union/intersection through `a ∪ (b − a)` decomposition (it
  hits the same partial coincidence); do not touch the difference path until the
  group pass works.

# Non-goals

- Non-planar coincident-group resolution beyond exactly-identical keep-one.
- STEP, arbitrary NURBS, torus/M6 work before M5.c is green, performance work,
  cosmetic refactors, viewer changes.
- Do not edit `goal.md` or `AGENTS.md`. Do not write `~/wiki/`.

# Stop and report

1. Run the full suite; record exact counts and the tier declaration.
2. Update `notes/run-status.md` and write `notes/unsupervised-<date>.md`: tier,
   steps completed, what works, what does not, test counts, final spend, design
   decisions and surprises, next steps, and what a wiki proposal would have said.
3. Commit on the work branch and push it.
4. Email **jefwagner@gmail.com only**, subject
   `[jefscad2] unsupervised run <date>`, with the same content plus the final
   spend line, via `msmtp -t < summary-email.txt`. If `msmtp` fails, say so in
   the committed summary and stop; do not retry in a loop.

# First action

Confirm the baseline (`cargo test` 52/2-ignored, `pytest` 57/2-xfail, fmt and
clippy clean), record the starting commit `e9055d3` and the spend baseline in
`notes/run-status.md`, commit the approved goal, then begin Step 1 with the 2D
unit tests.
