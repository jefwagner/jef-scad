# Approval status

**Approved**
2026-10-19 17:20 local time
jef

Spend cap: **$9.50**. Freeze at **$8.00**. Stop at **$8.75**.
Summary trigger at **$7.00**. Spend baseline at start: **$4.85**.
Branch: `agent/run-2026-10-19` (continuation; do not cut a new branch).

Context: three earlier legs on this branch reached Tier 1.5 and landed the §7.3
outline algebra (`src/coplanar.rs`). The remaining work is the 3D wiring, which
failed twice on vertex/edge identity. The design for that is now settled in
`spec/boolean-ops.md` §7.4; this goal is the implementation of it.

---

# Goal

Finish **M5.c**: give the coplanar-group pass a canonical vertex/edge table as
specified in §7.4, emit merged faces from it, and retire the temporary markers
by fixing the code:

- remove `#[ignore]` from `union_overlapping_cubes` and
  `difference_overlapping_cubes`;
- remove the two `@pytest.mark.xfail(strict=True)` markers in
  `tests/test_tier2.py`.

Only after M5.a–M5.c are green, and only with budget to spare, continue to
**M5.d** (native cylinder/cone builders and uv-grid curved meshing). M5.d is not
a Tier 2 gate.

# Starting state

- `/workspace`, devcontainer, branch `agent/run-2026-10-19`.
- `cargo test`: 58 passed, 0 failed, 2 ignored.
- `pytest`: 57 passed, 2 xfailed.
- `cargo fmt --check` clean; `cargo clippy --all-targets` warning-free.
- `src/coplanar.rs` is committed and green; `boolean.rs` has **no** group-pass
  integration (it was reverted) — the legacy face-level Phase 4.5 is what runs.

# Required reading

1. `spec/boolean-ops.md` §7.1–§7.4 (rules, coplanar groups, patch identity), then
   §8–§9.
2. `notes/design-decisions.md`: the "M5.c step 2 blocked on vertex/edge identity"
   entry, which records the three failed attempts and why they failed.
3. `notes/run-status.md` and `notes/unsupervised-2026-10-19c.md`.
4. `src/coplanar.rs` — the 2D core and its six tests.

# Work plan

## Step 1 — `src/patch.rs`: the identity table

Implement §7.4. Proposed API (adjust names if something reads better, but keep
the split between planning and committing):

```rust
pub struct SurfaceMap { surface: SurfaceId, u_period: Option<f64> }  // None: plane
impl SurfaceMap { fn to_uv(&self, ctx, p: Point3) -> Option<Point2>;
                  fn from_uv(&self, ctx, uv: Point2) -> Point3; }

pub struct SurfaceTable { /* plane/surface, eps, verts, edges */ }
pub struct TableEdge { a: usize, b: usize, uv: (Point2, Point2),
                       origin: EdgeOrigin }
pub enum EdgeOrigin { Member { edge: EdgeId, t0: f64, t1: f64 }, New }

impl SurfaceTable {
    fn new(map: SurfaceMap, eps: f64) -> Self;
    fn vertex(&mut self, p: Point3) -> usize;   // intern by 3D distance
    fn segment(&mut self, a: usize, b: usize) -> usize;  // unordered pair
    fn add_member_edge(&mut self, edge: EdgeId, t0: f64, t1: f64,
                       interior: &[usize]) -> ...;  // one table edge per piece
    fn commit(self, ctx: &mut Context) -> Result<Committed>; // vert/edge id maps
}
```

Rules: intern points with a quantised key plus neighbour probing, so an
eps-boundary pair cannot become two vertices. Key edges on the unordered vertex
pair. Store provenance (`edge`, `t0`, `t1`), never a pcurve. `commit` is the
only function that mutates the `Context`; it splits each member edge once from
the plan and creates the `New` edges.

Unit tests, before any wiring: two coincident points intern to one vertex;
`segment(a,b)` and `segment(b,a)` intern to one edge; a crossing vertex inside a
member edge produces two table edges with the correct parameter ranges; `commit`
creates exactly one `VertexId`/`EdgeId` per table entry and splitting is applied
once.

## Step 2 — `coplanar::combine` returns a region with crossings

Change `combine` to return `Region { loops, crossings }` (keep the name; update
the six existing tests mechanically to `.loops`). `crossings` are the 2D points
where an operand's segment met the other's; they are already computed by the
arrangement and currently discarded. Do not add a second, lossy entry point.

## Step 3 — wire the group pass into `boolean.rs`

- Replace the straight-line half of Phase 4.5 with: build the `SurfaceTable`
  from the group (crossings seeded first, then member rims), resolve the region
  loops through `table.vertex`/`table.segment`, `commit`, then emit.
- Keep a separate, small `emit_patch_face` function (it takes the surface, the
  table edge indices, the loop directions and the face sense). Pcurves are
  derived there by projecting the edge's curve over its **full** parameter
  domain onto the face's surface.
- Curved-boundary groups keep the legacy keep/drop rule. Do not touch the
  difference path beyond what the group pass needs.

## Step 4 — retire the markers and add the new cases

- Remove the two `#[ignore]` attributes and the two `xfail` markers.
- Add kissing-cube cases: union volume is the sum and watertight; intersection is
  empty (`num_solids() == 0`, `mesh()` raises).
- Add a contained-outline case (small cube on a big cube's face) for union and
  difference, to prove the algebra reduces to the old keep/drop.
- Record in `notes/design-decisions.md` that the weld pass was **not**
  resurrected: identity is decided up front, not repaired.

## Step 5 — optional M5.d, only with budget to spare

Native `build_cylinder`/`build_cone` on `Surface::Cylinder`/`Cone` plus uv-grid
curved meshing per `meshing-export.md` §4.3. Curved acceptance volumes must still
pass with the analytic builders.

# Acceptance

- §7.4 invariants hold and are covered by the `patch.rs` unit tests.
- `cargo test` green with **zero ignored** tests.
- `pytest` green with **zero xfail** markers.
- Overlapping cubes: union `1500 ± 0.1%`, intersection `500 ± 0.1%`, both
  watertight and manifold, one solid each.
- Kissing cubes: union = sum of volumes, watertight; intersection empty.
- Tier 1 / 1.5 suite still green, including the flush and poke-through glyph
  cases (the guard for the path being replaced).
- No `Unsupported` from any planar coincident group.

# Tier declaration

**Tier 2** requires Tier 1.5 still accepted plus all M5.a–M5.c acceptance above.
M5.d is not a gate. Do not declare Tier 2 while anything above is red; report
partial work as "present but not accepted", naming the failing test.

# Test contract

- Tier (a) inline Rust tests may be rewritten as internals change; tier (b)
  `tests/` Python tests may not be weakened, skipped, or deleted. Removing an
  `xfail`/`#[ignore]` because the code was fixed is required; removing one
  because the test is inconvenient is forbidden.
- Oracles: watertightness from triangle edge incidence, manifold orientation,
  divergence-theorem volume against analytic values, solid counts, containment
  probes. Never the kernel's mesher as the only oracle.
- If the spec is ambiguous, choose the simplest option consistent with §7.1–§7.4,
  record it in `notes/design-decisions.md`, and continue.

# Process guards

- Do **not** add a post-hoc weld/repair pass. Identity is planned, then applied.
- Do **not** store pcurves or uv loops in the table.
- Do **not** re-derive union/intersection through `a ∪ (b − a)`.
- Do **not** attempt 3D rim-vertex surgery on the arrangement.
- If wiring still fails after the table, stop and report with the failing edge
  and the table contents at that point; do not iterate blindly.

# Budget and stop rules

- Cap **$9.50** for the session; `uv run ~/tools/spend.py --cap 9.5`.
- Baseline at start $4.85; headroom to the cap is about $4.65.
- Check spend after Step 1, after the first acceptance run in Step 3, and at
  every step boundary.
- At **$7.00** start the summary alongside the current step; start no new step.
- At **$8.00** freeze features: finish the current step, consolidate, summary.
- At **$8.75** stop feature work entirely: fix only breakage, write, push.
- At **$9.50** or a non-zero `spend.py`, stop immediately.

# Non-goals

- Non-planar coincident groups (only the §7.4 extension notes are expected).
- STEP, arbitrary NURBS, torus/M6 before M5.c is green, performance work,
  cosmetic refactors, viewer changes.
- Do not edit `goal.md` or `AGENTS.md` (except an outright error, noted). Do not
  write `~/wiki/`.

# Stop and report

1. Run the full suite; record exact counts and the tier declaration.
2. Update `notes/run-status.md` and write `notes/unsupervised-<date>.md`: tier,
   steps completed, what works, what does not, test counts, final spend, design
   decisions and surprises, next steps, and what a wiki proposal would have said.
3. Commit on the work branch and push it.
4. Email **jefwagner@gmail.com only**, subject `[jefscad2] unsupervised run
   <date>`, same content plus the final spend line, via
   `msmtp -t < summary-email.txt`. If it fails, say so in the committed summary
   and stop.

# First action

Confirm the baseline (58 passed / 2 ignored, 57 passed / 2 xfailed, fmt and
clippy clean), record the starting commit and the $4.85 spend baseline in
`notes/run-status.md`, commit the approved goal, then begin Step 1 with the
`patch.rs` unit tests.
