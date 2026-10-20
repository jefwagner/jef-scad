# Approval status

**Approved**
2026-10-19 22:16 local time
jef

Spend cap: **$4.00** for this session (≈ $9.49 cumulative). Freeze at **$3.25**
(≈ $8.74). Stop at **$3.75** (≈ $9.24). Summary trigger at **$3.00** (≈ $8.49).
Branch: `agent/run-2026-10-19` (continuation; do not cut a new branch).

Cap rationale: measured spend per leg so far has been $0.20–$0.50 (six legs,
$5.49 cumulative), so a fresh-context run of four steps should fit in $2–$3; $4
gives roughly 2× headroom. Context, not money, has been the binding constraint —
which is exactly why this session starts fresh.

Read `notes/handoff-run7.md` first. It carries the tree state, the decisions this
goal depends on, and the traps the branch has already paid for.

---

# Goal

Make curved primitives **exact** and mesh them:

1. `build_cylinder_exact` and `build_cone_exact` on `Surface::{Cylinder, Cone}`,
   replacing the 64-gon Python wrappers.
2. The `meshing-export.md` §4.3 **standard patch grid** per face type.
3. `build_sphere_exact` as two hemispheres with degenerate pole edges, plus pole
   meshing.
4. Curved-surface PIS/raycast and builder-topology tests.

This removes the last tessellation from the b-rep. Step 2 is ordered before 3 on
purpose: the sphere's uv domain collapses at the pole, so the standard patch grid
must exist before the sphere can be meshed at all.

Curved SSI, curved-face splitting, `revolve`, NURBS and M6 remain out of scope.
Booleans with an exact curved operand must fail cleanly (`Unsupported`), never
silently tessellate.

# Starting state

- `/workspace`, devcontainer, branch `agent/run-2026-10-19`, tip `66f96e8`.
- `cargo test`: 64 passed, 0 failed, 0 ignored. `pytest`: 66 passed, 0 xfailed.
- fmt clean; clippy warning-free. Experiment spend to date ≈ **$5.49**.
- Convention is already adopted: linear `0 → L`, circular centred.
- `js.cylinder`/`js.cone` are 64-gon extrusions/pyramids and `js.sphere` is a
  1280-triangle icosahedron; the §8 curved booleans pass only because of that.

# Required reading

1. `notes/handoff-run7.md` — state, plan, traps.
2. `spec/geometry.md` §3.1–3.4 (surface definitions), §6/§6.1 (curve taxonomy).
3. `spec/meshing-export.md` §3 (boundary sampling, degenerate pole edges) and
   §4.3 (standard patch grid, seams, dihedral features).
4. `spec/python-api.md` (signatures and the convention), `spec/acceptance.md` §4
   and §8.
5. `notes/design-decisions.md`: the exact-primitive topology and the sphere pole
   degeneracy entries.

# Work plan

## Step 1 — exact cylinder and cone

- `build_cylinder_exact(ctx, radius, height, xform)`: base at the origin, axis
  `+z`. Two lateral half-faces on `Surface::Cylinder` (`u ∈ [0,π]`, `[π,2π]`)
  sharing two seam lines; two planar caps whose rims are **two half-arcs on the
  same edges** as the lateral faces. 4 faces, 6 edges. Lateral pcurves are
  straight lines in `(u,v)`; cap pcurves are `Arc2` in the cap plane frame.
- `build_cone_exact(...)`: the same construction on `Surface::Cone` (note
  `geometry.md` §3.3: `axis` points **apex → base**, `v > 0`, `k = tan(half)`,
  apex at `z = h`), plus the base cap. 3 faces, 4 edges.
- Python: `js.cylinder` / `js.cone` call these; delete the 64-gon wrappers.
- Convert the §8 curved boolean tests — `test_cube_minus_cylinder_at_top_face`,
  `test_cube_minus_cylinder_interior`, `test_cylinder_cut_in_two`,
  `test_cylinder_union_cube_intersection`, and the select tests that build on
  `_cut_cylinder` — to `xfail(strict=True)` with the reason "curved SSI not
  implemented; Tier 2 re-earned on exact surfaces". Do not delete them and do not
  weaken their oracles.

**Acceptance**: `cylinder(3,10)` → volume `90π ≈ 282.74 ± 1%`, bbox
`(−3,−3,0)..(3,3,10)`, watertight, manifold, every face on `Surface::Cylinder`.
`cone(3,10)` → `30π ≈ 94.25 ± 1%`, bbox `(−3,−3,0)..(3,3,10)`, watertight,
manifold, faces on `Surface::Cone`. A Rust unit test asserts the surface variants
and the face/edge counts, and that every edge carries two coedges.

## Step 2 — standard patch grid (§4.3 step 0)

- Dispatch in `mesh_face` on the surface type: structured grid for cylinder/cone
  lateral patches (and revolution patches later), rim-plus-fan (or rim plus
  concentric rings) for disks, pole-collapsed grid for hemispheres.
- The grid's **boundary row must be exactly** the §3 edge samples; only interior
  rows are free. Boundary edges are never split by refinement.
- Seams are unconstrained; features are decided by dihedral angle.
- Keep the existing ear-clipping path for `Plane`/`Extrusion`; this step must not
  change planar meshes.

**Acceptance**: cylinder and cone meshes are unchanged in volume/watertightness
but visibly structured (triangle count grows with `angular_deflection` tightening
and with a finer `linear_deflection`); planar and glyph meshes bit-identical in
volume and triangle count to before this step.

## Step 3 — exact sphere

- `build_sphere_exact(radius, xform)`: two hemispheres on `Surface::Sphere`,
  equator split into two half-arcs shared between them, each pole modelled as a
  **degenerate edge** (constant 3D curve, full-`u` pcurve) so the loop is equator
  plus pole edge (`geometry.md` §3.4).
- Pole meshing: one vertex per pole, used on both loop sides; no duplicate pole
  vertex, no zero-area triangle.
- Python `js.sphere` calls this; delete the icosahedral builder.

**Acceptance**: `sphere(5)` → `4/3π125 ≈ 523.60 ± 1%`, bbox
`(−5,−5,−5)..(5,5,5)`, watertight, manifold, every face on `Surface::Sphere`,
exactly one mesh vertex at each pole (assert by counting vertices at the pole
position). Halving `linear_deflection` does not increase volume error and does
increase the triangle count.

## Step 4 — curved-surface tests

Rust tier-(a) tests:

- PIS: clearly inside, clearly outside, and on-boundary points for each surface;
- raycast: hit, miss, and a tangent ray for cylinder and sphere;
- `project_uv` / `distance_to_face_surface` sanity;
- builder topology: counts per primitive and the two-coedge invariant.

## Step 5 — optional, only with budget to spare

Seam-aware `project_to_surface` for `Surface::{Cylinder, Cone, Sphere}`, the
first prerequisite for curved SSI. Do **not** start the SSI itself.

# Acceptance (definition of done)

- All Step 1–4 acceptance above, with the curved booleans `Unsupported` and the
  §8 curved cases strict-`xfail`.
- No tessellated builder remains in the public API (grep-level check plus the Rust
  surface-variant assertions).
- `cargo test` green with **zero ignored**; `pytest` green with only the expected
  strict `xfail`s from Step 1.

# Tier declaration

Report **Tier 1.5**: the §8 curved booleans cannot pass on exact surfaces until
curved SSI and curved-face splitting land. State "Tier 2 re-earned on exact
surfaces: pending", name the pending work, and do not claim Tier 2. Tier 1 cases
and the contact/loop-topology work must stay green.

# Test contract

- Tier (a) inline Rust tests may be rewritten as internals change; tier (b)
  `tests/` Python tests may not be weakened, skipped or deleted. Converting a
  curved case to `xfail(strict=True)` with a recorded reason is the sanctioned
  temporary form; strictness is required so it fails when it starts passing.
- Oracles: watertightness from triangle incidence, manifold orientation,
  divergence-theorem volume against analytic values, bbox, containment probes.
- Ambiguities: choose the simplest option consistent with the cited spec
  sections, record it in `notes/design-decisions.md`, continue.

# Process guards

- **No tessellation in the b-rep.** If a face would need many planar patches to
  represent a curved surface, stop and report.
- Do not reintroduce a faceted builder "temporarily" to keep a boolean working.
- Do not add a weld/repair pass, and do not unify coincident geometry across
  solids that stay separate.
- Keep each step in its own commit; step 2 must not alter planar meshes.
- If the cylinder/cone builder does not validate quickly, stop and report the
  failing edge and the surface parameters rather than iterating blindly.

# Budget and stop rules

- Cap **$4.00** this session; `uv run ~/tools/spend.py --cap 4` (if the counter
  continues from $5.49 instead of restarting, use `--cap 9.5`).
- Check spend after each step.
- At **$3.00** start the summary alongside the current step; start no new step.
- At **$3.25** freeze: finish the current step, consolidate, summary.
- At **$3.75** stop feature work: fix only breakage, write, push.
- At **$4.00** or a non-zero `spend.py`, stop immediately and report.

# Non-goals

- Curved SSI, curved-face splitting, curved coincident groups, `revolve`, NURBS
  fallback, M6, STEP, performance work, viewer changes beyond the dihedral
  feature rule already specified.
- Do not edit `goal.md` or `AGENTS.md` (except an outright error, noted). Do not
  write `~/wiki/`.

# Stop and report

1. Run the full suite; record exact counts and the tier statement.
2. Update `notes/run-status.md`; write `notes/unsupervised-<date>.md` with tier,
   steps completed, what works, what does not, counts, final spend, decisions and
   surprises, next steps, and what a wiki proposal would have said.
3. Commit on the work branch and push it.
4. Email **jefwagner@gmail.com only**, subject `[jefscad2] unsupervised run
   <date>`, same content plus the final spend line, via
   `msmtp -t < summary-email.txt`. If it fails, say so in the committed summary
   and stop.

# First action

Confirm the baseline (64 passed / 0 ignored, 66 passed / 0 xfailed, fmt and clippy
clean), record the starting commit and the spend baseline in
`notes/run-status.md`, commit the approved goal, then begin Step 1 with
`build_cylinder_exact`.
