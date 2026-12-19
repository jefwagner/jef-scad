# Unsupervised run: G-8 and the mesher's causes (2026-12-18)

Goal: `notes/goal-2026-12-18-mesher-causes.md` ("jefscad's G-8 and the mesher's causes
(order item 10b)"), approved by jef 2026-12-18. Branch `agent/2026-12-18-mesher-causes`
from `dev` e4b10b1. Agent: Claude Code (no spend tracking). Status: **done**.

All six items are fixed, each at its root cause with its own commit and regression tests
at three scales. **G-8 is closed: the grid's clear overlaps pass 1956 of 1956 (100%),**
the beta's bar. The grid went 7670 → 7673 of 8388 with no regression in either suite.
(a) and (b) were one cause, (c) to (f) four others. No constrained Delaunay triangulation
was needed: decision 3's first local fix held at its first attempt. (e) took two
attempts: the first, splitting every one-segment path, lost a `tests/` contract and was
reverted.

## Results

| | Base (e4b10b1) | After (b0fafd7) |
|---|---|---|
| `cargo test --release` | 277 passed, 2 ignored | 281 passed, 2 ignored |
| `pytest` | 3532 passed, 23 skipped, 12 xfailed, 0 failed (684 s) | 3586 passed, 23 skipped, 12 xfailed, 0 failed (735 s) |
| `pytest -m grid` | 7670 passed, 718 xfailed (758 s) | 7673 passed, 715 xfailed (757 s) |
| Grid runner | 7670 of 8388 (748 s) | 7673 of 8388 (754 s) |
| Clear overlaps | 1953 of 1956 (99.8%) | **1956 of 1956 (100%)** |
| Other placements | 2783 of 3498 (79.6%) | 2783 of 3498 (79.6%) |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean | clean |

- **Bar (decision 10) met:** all 1956 clear overlaps pass and no xfail line names G-8.
  (b) to (f) each pass at 1e-3, 1 and 1e3.
- **No regressions (decision 8):** at every code commit both full suites and the
  runner's per-cell results were diffed by script against the base (`compare.py`:
  lost and gained per test and per cell). Every committed state lost nothing. One
  intermediate state lost 3 tests and was reverted, not pinned (item (e) below). The
  final run was on the last code change.
- **Times (decision 11):** every suite stayed under 15 minutes. `pytest` 685–741 s,
  `pytest -m grid` 757–763 s, the runner 750–754 s, each measured with nothing else
  running. The base `pytest` (684 s) had light single-process reproductions beside
  it for a few minutes. `pytest` grew by its 54 new tests (about 50 s).
- **`mesh_off`** (the mesh's volume against the oracle, not gated) is unchanged on
  every cell meshed both before and after. Over all meshes: at the base, median
  9.63e-4, p95 4.44e-3, max 5.63e-2 (4200 meshes); after, median 9.63e-4, p95 4.42e-3,
  max 5.63e-2 (4203). G-8's 3 new meshes are off 9.7e-4, 9.1e-4 and 1.25e-3.
- **Tests added:** `tests/test_mesher_causes.py`, 54 tests: each minimal case at
  three scales, with the solid count, `mesh()` (watertight, manifold, outward, volume
  within 1%), OCP's read-back (valid, solids, volume), and union and difference where
  both apply. Rust: 4 unit tests (the split bridge, a free bridge, the avoided
  diagonal, the path's half turns).
- **Allowed test changes (decision 9):** G-8's 3 lines were deleted from
  `tests/grid_xfail.toml`, and `test_step_intersection_curves.py` now gives the reader
  mesh bounds for every part. No other assertion, tolerance, input, oracle or grid
  cell changed.
- Commits: 10 of 30, within 10 h (first commit 23:49, last code commit 04:30 on
  2026-12-19).

## What was done, by item

### (a) and (b): one cause, a face taking another face's mesh segment (step 1)

Commit 0da1e1a. A straight b-rep edge between two faces is a single mesh segment, and it
can join two boundary vertices of a third face. Nothing in that face's own loops shows
this, so its triangulation could take the segment as an edge, giving it a third
triangle:

- **(a), G-8's 3 cells** (a sphere or ellipsoid minus the pentagon prism). The prism's
  corner line pierces the sphere at two points. One point lies on the sphere face's
  outer loop and the other on a hole. The hole's bridge ran along that segment, the
  nearest visible vertex. **Fix:** a bridge along a segment another face owns goes
  through a Steiner vertex at its uv midpoint, which becomes a real surface point that
  refinement and normals treat like any other (decision 3's first local fix, "split
  the neck with a vertex"). The mesh-check run had tried moving the bridge, which
  left ear clipping stalled in the narrow neck.
- **(b), crossing cylinders of different radii.** A half of the big cylinder, meshed
  before the bore, took a chord between its two seam vertices at v = −0.6, and in 3D
  that chord is the bore's seam line. **Fix:** every edge's sample segments are
  recorded before any face is meshed, and they count as used diagonals for every
  face, whatever the meshing order.

Spec `meshing-export.md` §4.1; spec decision "A mesh segment belongs to the faces of its
b-rep edge".

### (c): a pole's pcurve check mixed units (step 1, commit 2e5e6e9)

At the base, the backlog's two-face sliver already passed at all three scales (and for y
from 0.08 to 0.12): an earlier run's mesher fixes had covered it.
`sphere:ex-cubic:a-b:cross:rotate` failed only at 1e3, with a different message: "pcurve
disagrees with its 3D edge" at the sphere's south pole. The mesher accepts a pole point
whose u is arbitrary if it maps to the same 3D point, but it compared that 3D distance
with `1e-7 · max|uv|`. At 1e3, the projection's 1.5e-8 rad of error in v is 7.5e-6 in
3D, above that 6e-7 tolerance. **Fix:** the tolerance is `1e-7` of the face's 3D
diagonal. This is a separate cause from (a) and (b). It was committed first because
(a)'s own test under `rotate` at 1e3 needs it.

### (d): the marcher stopped in a near-tangent plane's narrow neck (step 2, commit 8432973)

A torus cut by a plane just past one of its tangent planes has a section with a narrow
neck: the normals there are nearly parallel but never parallel. When `march_branch`
approaches a low `|n_a × n_b|`, it shrinks its step so as not to jump a singular
crossing, and it halved any step after which the cross product grew. Past the neck's
positive minimum the cross product always grows, so the step fell to its floor and the
branch ended as `Singular`. The boolean then joined two such ends into a vertex that lay
on the plane but 1.4e-6 off the torus.

**Fix:** where the cross product grows over a step, a golden-section search over the
step's corrected points finds its least value. If that is at or below `singular_stop`, a
crossing was jumped and the step halves as before. Above it, the turn is regular and the
step stands. Gap 2's exactly tangent planes still meet a zero and stop; all its tests
pass.

The sweep (decision 5) covered 14 offsets through the band (tangent at ±0.0496 in the
torus's frame), 3 scales, and the circular torus with two elliptic maps (scale, shear):
126 of 126 pass, where ±0.05 failed at the base. (My first reproduction used a world
offset of 0.05, past the band, and passed. The backlog's offset is in the torus's frame.)

### (e): a boolean's one-segment closed path (step 2, commit 5ef52d2)

The root cause: a path segment that turns a whole circle or ellipse makes a face that
wraps its own seam, such as a tube's wall or a torus band closed in its profile
parameter. The boolean clips and splits each face in one branch of its uv, which the
primitive builders otherwise guarantee (angular spans of at most π). So a cut across the
seam had no pcurve in the face's domain.

- **Attempt 1 (reverted):** split every full-turn segment into two half turns whenever
  a path is built. This fixed (e), but lost `test_step_pcurves::test_a_seam_carries_both_sides`
  at all three scales. That test is a `tests/` contract that a torus revolved from one
  circle is one band closed by seams in its STEP file.
- **Attempt 2 (kept):** the compiler builds a full-turn segment as two half turns
  (the kernel's own circles) only when the shape is a boolean's operand: an `operand`
  flag passes through `compile_node` and its cache key. A primitive on its own keeps
  its seamed face.

The other route, teaching the boolean to split cuts at seams, wasn't taken: every marched
branch and every exact section would need it, whereas operand faces in half turns are
an arrangement the boolean already handles. The summary of decision 5's choice: the root
cause is the boolean's one-branch assumption. The fix builds the operand as two half-turn
edges, scoped to booleans, because the seamed primitive is a contract. Spec
`boolean-ops.md` §2 and a spec decision.

### (f): `Node.faces()` of a wall swept from one closed segment (step 3, commit 0bbc2f5)

`faces()` takes a face's centre as its outer loop's area centroid in the loop's Newell
plane. A wall extruded from one full circle or ellipse is a band: its loop runs each rim
and the seam once each way, so it encloses no area in 3D, and the call failed "cannot
compute center for face 2". **Fix:** a loop enclosing less than 1e-9 of the face's
diagonal squared is described from its parameters: the surface at the uv centroid of its
pcurves, with the face's outward normal.

A revolve's face from one closed segment (the torus band) already had a centre at the
base, the loops' area centroid, like every curved face (`test_step_pcurves` uses it).
It keeps that centre. Decision 6's two face kinds are tested: both walls (the centre on
the wall halfway up, the normal pointing away from the axis), and the torus.

## What was learned

- G-8's last cause and the crossing cylinders had one cause: a straight b-rep edge's
  single mesh segment can join two boundary vertices of a face that doesn't own it. The
  mesher had to know the edges' segments before meshing any face, and both the bridge
  and the diagonals had to respect them. The mesh-check run's attempts each covered
  only half of this.
- The marcher's guard against jumping singular points confused a positive minimum of
  `|n_a × n_b|` with a zero. A near-tangent cut is regular and needs to march through.
- A face that wraps its own seam is legal in the b-rep and in STEP, but not as a
  boolean operand.

## Current state and next steps

- 10b is done. Next by the roadmap: 10c, G-6 (673 other-placement cells) to the ≥95%
  gate; then R7, R8a, R8b; G-7 (42) to place.
- Left as is: the `test_step_pcurves.py` comment still says `Node.faces()` can't
  describe an extruded full circle's wall. It can now, but that file's text isn't
  among decision 9's allowed changes.
- PR: https://github.com/jefwagner/jefscad/pull/31 (into `dev`, opened by the run; not merged).
- Worktrees: the run's own worktree (`worktree/agent-2026-12-18-mesher-causes`) and its
  scratch directory (`worktree/mesher-run`) are deleted after the PR is opened and jef
  notified. The branch is pushed first.

## For the catalog

- **Causes and fixes:**
  - (a)+(b), one cause: a face's triangulation used a straight mesh segment owned by
    a b-rep edge of two other faces. The fix records every edge's sample segments
    before meshing, never uses them as diagonals, and sends a bridge along one
    through a Steiner vertex.
  - (c): the mesher's pole same-point test compared a 3D distance with a uv-sized
    tolerance; it is now relative to the face's 3D size.
  - (d): the marcher declared `Singular` at a positive minimum of the normals' cross
    product (a near-tangent plane's neck); it now marches through any minimum above
    `singular_stop`, found by golden-section search over the step.
  - (e): a face that wraps its own seam can't be cut by the boolean; a boolean's
    operand is built with full-turn segments as half turns (an `operand` flag in the
    compiler).
  - (f): `faces()` describes a band face (zero 3D loop area) at its uv centroid.
- **Did (a)–(c) share a cause?** (a) and (b) did. (c)'s sliver case was already fixed
  at the base, and its sphere case was a units bug at a pole, unrelated.
- **CDT:** not built. The first local fix, a Steiner vertex in the neck, held at the
  first attempt.
- **Counts:** grid 7670 → 7673 of 8388; clear overlaps 1953 → 1956 of 1956 (100%);
  other placements 79.6%, unchanged. `pytest` 3532 → 3586 passed; `cargo test` 277 →
  281.
- **`mesh_off`:** unchanged on every shared cell; median 9.63e-4, p95 4.4e-3, max
  5.6e-2 before and after.
- **Run times:** `pytest` 735–741 s, `pytest -m grid` 757–763 s, runner 750–754 s
  (bars 15 min).
- **Mesher changes:**
  - `MeshBuilder::boundary_segments`;
  - `triangulate_with_holes` takes the boundary segments and a surface map, and
    returns its Steiner vertices' uv (placeholder ids from `steiner_id`, made real in
    `mesh_face`);
  - `bridge_hole` splits an owned bridge;
  - the borrowed segments count as used for ear clipping;
  - `validate_face_pcurves` judges the same-point test with `tol_3d`.
- **Kernel changes:**
  - `numeric::min_cross_over_step` and its use in `march_branch`;
  - `PathData::with_full_turns_split`;
  - the compiler's `operand` flag (in `compile_node`, `compile_node_uncached` and
    `CompileKey`).
- **API changes:**
  - `Node.faces()` describes band faces (it used to raise);
  - nothing removed;
  - a `Path2D` keeps its segments;
  - a one-segment primitive alone keeps its seamed face.
- **Tolerances:** no global change; the new and changed constants are in
  `notes/tolerance-audit.md` ("Mesher causes").

## Test results (final, on the last code change 0bbc2f5; b0fafd7 adds only docs)

- `cargo test --release`: 281 passed, 2 ignored.
- `cargo clippy --all-targets -- -D warnings`: clean. `cargo fmt --check`: clean.
- `pytest`: 3621 tests, 3586 passed, 23 skipped, 12 xfailed, 0 failed, 735 s.
- `pytest -m grid`: 8388, 7673 passed, 715 xfailed, 0 failed, 757 s.
- Spend: not tracked (Claude Code on jef's plan).
