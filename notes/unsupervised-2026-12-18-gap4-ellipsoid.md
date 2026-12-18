# Unsupervised run 2026-12-18: gap 4, run 1 — the NURBS surface kind and the ellipsoid

Goal: `notes/goal-2026-12-18-gap4-ellipsoid.md` (approved by jef 2026-12-18).
Branch `agent/2026-12-18-gap4-ellipsoid`, from `dev` at 0d2e40c. Agent: Claude
Code (Opus 5.5), no spend tracking. First commit 04:40 UTC, closed about 06:45:
about 2 of the 10 hours, 4 of the 30 commits.

**Status: partial, by one cell.** Decision 7's end-to-end cases pass. No gap-4
line is left without a run-2 reason. The required set's clear overlaps pass 151
of 152. The one left, `ex-line:rv-arc-on:b-a:cross:scale`, fails with G-8's open
cause ("mesh edge has more than two incident faces"), exactly as its unscaled
and rotated twins do. G-8's last cause is out of scope, so it is re-pinned on
G-8. The goal's bar says "all", so this report doesn't claim done: whether
this counts as done is jef's call.

## What was done

- **Step 0** (a4f5234): the base in `notes/gap4-ellipsoid-base.md`.
  - pytest: 3199 passed.
  - The grid: 6413 of 8388 cells passed.
  - The 1380 gap-4 cells by decision 11's sets: required 390, allowed 282,
    run 2 708.
- **Step 1** (9cda9cf): `Surface::Nurbs` (`src/nurbs.rs`), the affine image of
  a sphere, stored as a centre and three conjugate semi-diameters.
  - Evaluated in the sphere's uv, so pcurves and face layout carry over.
  - It has its implicit equation and inversion.
  - Its rational B-spline form is fixed: degree 2×2, 9×5 control points.
  - Control-point bounds, STEP export as `B_SPLINE_SURFACE_WITH_KNOTS` +
    `RATIONAL_B_SPLINE_SURFACE`, and Rust tests at 3 scales and 4 maps.
  - Both suites had no regression at this commit; that run was in a second
    worktree.
- **Steps 2–3** (a3120af, one commit: they share `boolean.rs` and the strict
  xfail file):
  - **Build, then map.** A sphere under a map that is not a similarity is built
    at a similarity and its b-rep mapped (`build_mapped`, `transform_set`). It
    is built in the ellipsoid's principal frame (`principal_rotation`).
  - **Pairs.**
    - Ellipsoid × plane is an exact ellipse.
    - Ellipsoid × cylinder, sphere, ellipsoid or any extrusion wall is marched
      through the implicit equation, with no per-pair code.
    - Two ellipsoids with one centre and one form `L Lᵀ` are coincident.
  - **Tubes and pucks** (a full revolve of a rectangle along and across the
    axis) under such a map are built as the extrusion of an annulus or disc,
    the way a scaled cylinder is.
  - **Fixes:**
    - a whole-ellipse extrusion's `u` is periodic in the boolean's tolerance
      and footprint tests;
    - the mesher's ruled-strip path no longer drops a marched side edge's
      samples.
  - **The STEP reader** checks the rational B-spline surface (net shape,
    weights, knots) like the other surfaces. Distance and normal checks use a
    sampled-then-Gauss–Newton foot.
  - **Contract tests**, within decision 10:
    - `MUST_ERROR["sphere-scaled"]` now scales a revolved frustum ("cone");
    - `test_revolve`'s non-uniform-scale case scales a frustum, not a puck
      ("non-uniform");
    - `test_boolean_transform`'s scaled-sphere `ERRORS` entries are gone, so
      those oracle cases run. Its two stretch tests use a cone, the second with
      a box clear of the cone's axis;
    - `test_gap4_ellipsoid`'s oblique tube expects "oblique", the extrusion's
      error, as for a cylinder (decision 2).
  - **New `tests/test_gap4_ellipsoid.py`**, 84 tests. Each case runs at 3
    scales and checks the solid count, OCP's read-back (valid, solid count,
    volume to 1e-5), `mesh()` (watertight, manifold, outward, within 1%) and a
    closed-form volume:
    - an ellipsoid alone;
    - an ellipsoid and an unscaled box, and an unscaled prism (union,
      difference, intersection) under 3 maps: axis scale, rotate-scale, shear;
    - a mirror;
    - a scaled tube and puck against a box;
    - the oblique error.
  - **`grid_runner.propose_reason`**: gap-4 reasons are split into run 2's
    elliptic cone, elliptic torus and "ellipsoid × a curved surface".
- **Step 4** (the last commit): the spec, `spec-decisions`, the
  tolerance audit, the roadmap, the grid report, the state and coverage notes
  (02, 03), the backlog, the `AGENTS.md` Status, the changelog, this summary.

## Results

| | base (0d2e40c) | now |
|---|---|---|
| `cargo test --release` | 254 passed, 2 ignored | 266 passed, 2 ignored; clippy and fmt clean |
| `pytest` | 3199 passed, 32 skipped, 47 xfailed (9 min 58 s) | 3312 passed, 23 skipped, 27 xfailed, 0 failed (9 min 18 s for 3310 + the 2 tests fixed after the run, which then passed on their own) |
| `pytest -m grid` | 6413 passed, 1975 xfailed (10 min 18 s) | 7016 passed, 1372 xfailed (9 min 59 s) |
| grid clear overlaps in the matrix | 1442 / 1956 (73.7%) | 1713 / 1956 (87.6%); 98.4% without the gap |
| grid other placements | 2037 / 3498 (58.2%) | 2369 / 3498 (67.7%); 78.8% without the gap |

Script comparison against the base (`worktree/g4-run/compare.py`, outside the
tree):

- no test and no grid cell that passed at base fails;
- every xfail line's cell fails, and every failing cell has a line.

Gap-4 cells (1380):

| set | clear | other | where they went |
|---|---|---|---|
| required (390) | 151 of 152 pass | 170 of 238 pass | 68 re-pinned on G-6, 1 clear on G-8 |
| allowed: ellipsoid × curved (282) | 120 of 120 pass | 162 of 162 pass | — |
| rest (708) | 0 of 216 pass | 0 of 492 pass | gap 4 run 2: 522 the elliptic cone, 186 the elliptic torus |

How the re-pins were made:

- 61 of the G-6 re-pins came from `propose`. 7 more were by hand: `propose`
  gave R2 or R3 reasons, which are done items.
  - Three are coincident cells whose unscaled twins are G-6.
  - Four are `rv-par:rv-par:*:equal-radii:scale`, two tubes stacked with flush
    annulus caps.
- An unscaled `extrude` of an annulus, united with itself moved up, fails the
  same way. That is G-6 ("flush or stacked faces with curved outlines").
  Recorded in `backlog.md` G-6.

## What was learned

- **OCP and the B-spline's poles.** OCP computes each edge's pcurve on a
  B-spline surface by projection. Near a degenerate pole row that projection
  went wrong:
  - with the ellipsoid's poles off its principal axes (a rotation then a
    scale), pcurves strayed 8e-3 from their edges;
  - volumes read 5e-5 off while the kernel's mesh agreed with the oracle.

  Building the sphere in the principal frame fixed it (first attempt). A
  revolve's sphere face can't be rotated before mapping: a rotated revolve is
  a different solid. So a revolved ellipsoid under rotate-scale still reads 5e-5
  to 9e-5 off against the prism; the grid doesn't see it. Backlog: write
  `PCURVE`s.
- **One construction per shape.** A scaled tube built by mapping its revolve
  gave whole-ellipse walls (one surface per cylinder, `t0..t0+2π`). Its
  coincidence with a scaled cylinder's walls (half-ellipse extrusions) failed in
  the footprint tests. Building tubes and pucks as a scaled cylinder is built
  made the 16 `cylinder:rv-*:equal-radii:scale` cells pass. Even with the same
  construction, coincidence needed `u` to be periodic for a closed ellipse.
- **`try_mesh_ruled` assumed straight sides.** A face with four edges, bottom
  and top rims, was meshed as a strip that ignored the sides. A marched section
  ending on both rims lost its samples, and the mesh was open. It surfaced only
  with a turned, scaled puck against a quadratic wall.
- **The ellipsoid needed no per-pair code.** The marcher handles every curved
  pair through the implicit equation once the dispatch lets it through. Four
  periodic-`u` lists and the pole-key rule needed the new kind.

## Current state and next steps

- Next on the roadmap: gap 4 run 2 (order item 10), with 708 cells pinned
  "gap 4 run 2": the elliptic cone (522: `cone`, `rv-angled`), then the
  elliptic torus (186: `torus`, `rv-arc-off`).
- G-8's last cause now holds 3 clear cells, the scaled twin included.
- Backlog from this run (`backlog.md`, "From the gap-4 ellipsoid run"):
  - explicit pcurves in STEP for edges on the B-spline surface;
  - the ruled-strip note.
- The worktree `worktree/g4-s1` (step 1's suite run) and
  `worktree/g4-run/` (comparison data) are outside the branch and can be
  deleted.

## Wiki

Nothing from `~/wiki` was used that disagrees with `spec/` or the code.

## For the catalog

- jefscad has its first NURBS surface kind: a constrained rational B-spline
  for the ellipsoid. Only the engine creates it; its evaluation stays in the
  sphere's angles, and the B-spline form is derived for STEP.
- A sphere under any affine map is an exact ellipsoid end to end: booleans,
  meshing and STEP read back by OpenCascade with exact volume. So are scaled
  tubes and pucks (elliptic extrusions).
- OpenCascade builds pcurves on a rational B-spline badly near degenerate pole
  rows that aren't at a principal axis. Placing the poles on a principal axis
  avoids it; writing explicit pcurves is the general fix.
- Geometry grid 6413 → 7016 of 8388 cells. What is left of non-uniform scale
  is the elliptic cone and torus (gap 4 run 2).
