# Approval status

**Approved**
2026-10-19 22:00 local time
jef

Spend cap: **$11.00** total. Freeze at **$9.50**. Stop at **$10.25**.
Summary trigger at **$8.50**. Spend baseline at start: **$5.34**.
Branch: `agent/run-2026-10-19` (continuation; do not cut a new branch).

Context: runs 1–5 built a Boolean/analytic kernel on **tessellated** curved
primitives (64-gon cylinder/cone, icosahedral sphere). That contradicts the
founding principle — exact surfaces are kept until final meshing. Run 6 removes
the tessellations, makes `Surface::{Cylinder, Cone, Sphere}` the primitives, and
adds curved meshing. Curved SSI is deliberately the **next** run, so this run
knowingly reports **Tier 1.5** with "Tier 2 re-earned on exact surfaces:
pending".

---

# Goal

1. Adopt the coordinate convention: linear dimensions run `0 → L`, circular
   dimensions are centred on the axis.
2. Replace the tessellated primitives with exact-surface builders:
   `cylinder`, `cone`, `sphere`.
3. Mesh them: standard patch meshes plus boundary sampling, poles as a fan.
4. Test the curved surfaces well: PIS and raycast unit tests, and a guard that
   the builders really emit curved faces rather than triangles.

Curved SSI, curved-face splitting and booleans on curved operands are **out of
scope** (next run). They must fail cleanly (`Unsupported`), never silently.

# Starting state

- `/workspace`, devcontainer, branch `agent/run-2026-10-19`.
- `cargo test`: 64 passed, 0 failed, 0 ignored. `pytest`: 66 passed, 0 xfailed.
- fmt clean; clippy warning-free.
- Specs updated by `b151ec2`: curve taxonomy (`geometry.md` §6/§6.1), conic SSI
  and the surface-pair table (`boolean-ops.md` §3.2), standard patch meshing and
  seam/feature rules (`meshing-export.md` §3, §4.3).
- Current primitives: `js.cuboid` centred; `js.cylinder`/`js.cone` are 64-gon
  extrusions/pyramids at `z ∈ [0,h]`; `js.sphere` is a 1280-triangle icosahedron
  centred at the origin.

# Required reading

1. `spec/geometry.md` §3.1–§3.4 (surface definitions and domains) and §6/§6.1.
2. `spec/meshing-export.md` §3 (boundary sampling, degenerate pole edges) and
   §4.3 (standard patch mesh, seams, dihedral features).
3. `spec/python-api.md` §1–§3 (signatures and the convention).
4. `spec/acceptance.md` §4 and §8.
5. `notes/design-decisions.md`: the two superseded tessellation entries and the
   tier-wording entry.

# Work plan

## Step 1 — coordinate convention (own commit, no curved work)

- `spec/python-api.md`: state the convention — **linear dimensions extend from
  `0` to `L`; circular dimensions are centred on the axis**. So
  `cuboid(w,d,h)` spans `(0,0,0)..(w,d,h)`; `cylinder(r,h)` has its base at the
  origin with the axis along `+z` to `(0,0,h)`; `cone(r,h)` likewise, apex at
  `z=h`; `sphere(r)` is centred at the origin; `extrude` puts the path base at
  `z=0`; `revolve` (later) uses a path in `x–z` about `z`.
- `spec/acceptance.md`: update the stated bboxes and probe coordinates to match
  (cube 20³ is `(0,0,0)..(20,20,20)`).
- Move `build_cuboid` to `0..w` and re-baseline every affected test, the glyph
  placement, the probe points and `examples/dice.py`. Mechanical, but it must
  leave everything green in its own commit before any curved work starts.

**Acceptance**: `cuboid(20,20,20)` has volume 8000 and bbox `(0,0,0)..(20,20,20)`;
the full suite green; the dice example still produces a watertight STL with the
expected volume.

## Step 2 — exact primitives

Delete the tessellated builders (`build_sphere`'s icosahedron, and the 64-gon
`cylinder`/`cone` Python wrappers) and build on the spec's surfaces:

- `build_cylinder`: two lateral half-faces on `Surface::Cylinder` (`u ∈ [0,π]`
  and `[π,2π]`) sharing two seam lines, plus two planar caps whose rims are two
  half-arcs on the same edges as the lateral faces. Base at the origin.
- `build_cone`: two lateral half-faces on `Surface::Cone` sharing two seam lines
  from base to apex, plus a planar base cap; apex at `z = h`.
- `build_sphere`: **two hemisphere patches** on `Surface::Sphere`, poles
  represented as degenerate edges (constant 3D curve, full-`u` pcurve) per
  `geometry.md` §3.4, joined along the equator.

Consequence, and it must be explicit: booleans involving these operands return
`Unsupported`. Convert the §8 curved acceptance tests
(`test_cube_minus_cylinder_*`, `test_cylinder_cut_in_two`,
`test_cylinder_union_cube_intersection`) to `xfail(strict=True)` with the reason
"curved SSI not implemented; Tier 2 re-earned on exact surfaces", and state the
tier change in `notes/run-status.md`. Do not delete them and do not weaken their
oracles.

**Acceptance**: a Rust unit test asserts every face of each primitive carries the
expected `Surface` variant (guarantees no accidental tessellation); volumes and
bboxes as in the acceptance section below.

## Step 3 — curved meshing

Per `meshing-export.md` §4.3: a standard patch mesh per face type whose boundary
row is exactly the §3 edge samples (cylinder/cone lateral grids, cap disks as rim
plus fan, hemispheres as a pole-collapsed grid), then boundary-safe behaviour:

- arcs are sampled by `linear_deflection` and `angular_deflection` as today;
- the pole is **one** mesh vertex used on both loop sides — no duplicate pole
  vertex, no zero-area triangle;
- seams are not special: no constraints, not rendered as features; features come
  from the dihedral angle.

**Acceptance**: exact cylinder, cone and sphere are watertight and manifold with
volumes within 1%; halving `linear_deflection` does not increase volume error and
does increase the triangle count.

## Step 4 — test the curved surfaces well

Rust unit tests, tier (a):

- PIS on each surface: clearly inside, clearly outside, and on-boundary points;
- raycast: hits, misses, and a tangent ray for the cylinder and sphere;
- `project_uv`/`distance_to_face_surface` sanity for the three surfaces;
- builder topology: cylinder 4 faces / 6 edges, cone 3 faces / 4 edges, sphere
  2 faces with two degenerate pole edges; every edge has two coedges.

## Step 5 — optional, only with budget to spare

`project_to_surface` for `Surface::{Cylinder, Cone, Sphere}` (seam-aware), which
is the first prerequisite for curved SSI. Do **not** start the SSI itself.

# Acceptance (definition of done)

- Convention: `cuboid(w,d,h)` spans `0..w, 0..d, 0..h`; circular primitives
  centred on the axis with their base (or centre) at the origin.
- `cylinder(3,10)`: volume `90π ≈ 282.74 ± 1%`, bbox `(−3,−3,0)..(3,3,10)`,
  watertight, manifold, faces on `Surface::Cylinder`.
- `cone(3,10)`: volume `30π ≈ 94.25 ± 1%`, bbox `(−3,−3,0)..(3,3,10)`,
  watertight, manifold, faces on `Surface::Cone`.
- `sphere(5)`: volume `4/3π125 ≈ 523.60 ± 1%`, bbox `(−5,−5,−5)..(5,5,5)`,
  watertight, manifold, faces on `Surface::Sphere`, one pole vertex per pole.
- Deflection sanity as in Step 3.
- Booleans with an exact curved operand raise `Unsupported`; the §8 curved cases
  are `xfail(strict=True)` with the stated reason.
- `cargo test` green with **zero ignored**; `pytest` green with only the expected
  `xfail` markers from this run.

# Tier declaration

Report **Tier 1.5**: Tier 1 cases and the contact/loop-topology work stay green,
but the §8 curved acceptance cannot pass on exact surfaces until curved SSI
lands. State "Tier 2 re-earned on exact surfaces: pending" and name the pending
work. Do not claim Tier 2.

# Test contract

- Tier (a) inline Rust tests may be rewritten as internals change; tier (b)
  `tests/` Python tests may not be weakened, skipped or deleted. Converting a
  curved-case test to `xfail(strict=True)` with a recorded reason is the
  sanctioned temporary form; it must be strict so it fails when it starts
  passing.
- Oracles: watertightness from triangle incidence, manifold orientation,
  divergence-theorem volume against analytic values, bbox, containment probes.
- If the spec is ambiguous, choose the simplest option consistent with
  §3.1–§3.4, §6 and §4.3, record it in `notes/design-decisions.md`, continue.

# Process guards

- **No tessellation anywhere in the b-rep.** If a face would need many planar
  patches to represent a curved surface, the design is wrong — stop and report.
- No curved SSI, no booleans on curved operands, no NURBS.
- Do not keep the 64-gon or icosahedral builders "just in case"; the spec and
  `design-decisions.md` already retired them.
- Keep Step 1 in its own commit; do not mix the convention change with the
  curved work.

# Budget and stop rules

- Cap **$11.00** total; `uv run ~/tools/spend.py --cap 11`. Baseline $5.34.
- Check spend after Step 1, after the builders, and at each step boundary.
- At **$8.50** start the summary alongside the current step; start no new step.
- At **$9.50** freeze: finish the current step, consolidate, summary.
- At **$10.25** stop feature work: fix only breakage, write, push.
- At **$11.00** or a non-zero `spend.py`, stop immediately and report.

# Non-goals

- Curved SSI, curved-face splitting, curved coincident groups, `revolve`, NURBS
  fallback, M6 (torus, tangent policy, deflection sweep), STEP, performance work,
  viewer changes beyond the feature-edge rule already specified.
- Do not edit `goal.md` or `AGENTS.md` (except an outright error, noted). Do not
  write `~/wiki/`.

# Stop and report

1. Run the full suite; record exact counts and the tier statement.
2. Update `notes/run-status.md` and write `notes/unsupervised-<date>.md`: tier,
   steps completed, what works, what does not, counts, final spend, decisions and
   surprises, next steps, and what a wiki proposal would have said.
3. Commit on the work branch and push it.
4. Email **jefwagner@gmail.com only**, subject `[jefscad2] unsupervised run
   <date>`, same content plus the final spend line, via
   `msmtp -t < summary-email.txt`. If it fails, say so in the committed summary
   and stop.

# First action

Confirm the baseline (64 passed / 0 ignored, 66 passed / 0 xfailed, fmt and
clippy clean), record the starting commit and the $5.34 spend baseline in
`notes/run-status.md`, commit the approved goal, then begin Step 1 with the
convention change.
