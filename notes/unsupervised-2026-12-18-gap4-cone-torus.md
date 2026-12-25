# Unsupervised run 2026-12-18: gap 4, run 2 — the elliptic cone and the elliptic torus

Goal: `notes/goal-2026-12-18-gap4-cone-torus.md` (approved by jef 2026-12-18).
Branch `agent/2026-12-18-gap4-cone-torus`, from `dev` at c01fd12. Agent: Claude
Code (Opus 5.5), no spend tracking. First commit 15:40 UTC, closed about 17:20:
under 2 of the 10 hours, 4 of the 30 commits.

**Status: done.** Every bar of decision 11 holds: all 216 clear overlaps of the
708 run-2 cells pass; the 492 others pass (414) or are re-pinned off gap 4 (78,
all on G-6); no line of `tests/grid_xfail.toml` names gap 4. Decision 10's
tests are in `tests/test_gap4_cone_torus.py` and pass at three scales. Both
suites are green, with no regression against the base, and each runs under 15
minutes.

## What was done

- **Step 0** (29bd9c3): the base, `notes/gap4-cone-torus-base.md` (pytest
  3312 passed; grid 7016 passed; the 708 run-2 cells by set, placement and pair).
- **Steps 1–3** (1c0a49d, one commit). They share `boolean.rs`, the mesher and
  the strict xfail file, and no intermediate state was green on its own, so the
  per-step gate was run once on the combined change; the spec and
  `spec-decisions` entries for each step are in the same commit.
  - **The elliptic cone** (step 1): `NurbsSource::Cone { v0, v1 }`, locally
    `ρ = z`, rational 9 × 2 (degree 1 along a ruling) between the faces' range,
    which `transform_set` passes (padded 2%); built turned about its axis
    (`principal_turn`) so each section is an ellipse in principal form and the
    apex row is on the local axis (decision 6). × plane: exact ellipse where the
    conic is closed, two rulings through the apex, parabola and hyperbola
    marched. × curved: marched. Two elliptic cones of one quadric are one
    surface (`same_affine_revolved`).
  - **Affinely coaxial pairs** (step 2, decision 4):
    `affine_coaxial_sections` pulls both surfaces back through the local frame
    of one of the pair's NURBS surfaces (a sphere's or torus's before a cone's),
    checks they are circular and on the axis there, takes
    `coaxial_revolved_circles` (contacts included) and maps the circles back as
    ellipses. One rule for every revolved pair, no per-pair code.
  - **The elliptic torus** (step 3): `NurbsSource::Torus { minor, v_mid }`,
    locally major radius 1, rational 9 × 9. × plane: marched; × an affinely
    coaxial partner: exact ellipses; × any other curved surface: the named
    error "unsupported surface pair (elliptic torus and …)". Horn and spindle
    tori stay named errors.
  - **Fixes found on the way:**
    - numeric seeding also takes each loop vertex that lies on the other
      surface (a section crossing exactly at a vertex was lost at scale 10);
    - the mesher's sample counts are shared by similar ellipses, as by coaxial
      arcs, so an elliptic torus face meshes as a structured patch (36k
      triangles in 5 s → 4.6k in 0.01 s);
    - the elliptic torus's `v`-wrap gets a 1e-9 slack, and its edges split at
      the uv midpoint (a torus mesh was 32% short);
    - the elliptic cone's apex test compares `|du|` with the deflection's
      length scale (its `v` is a world length): at scale 1e3 the whole face
      counted as apex and refinement hit its pass cap (54,740 triangles, 21 s;
      now 12,714 at every scale);
    - the main dispatch's unsupported pair names both surfaces.
  - **Tests**, within decision 10:
    - new `tests/test_gap4_cone_torus.py`, 149 tests. Each case runs at 3
      scales (1e-3, 1, 1e3) and checks the solid count, `mesh()` (watertight,
      manifold, outward, within 1%), OCP's read-back and a closed-form or OCP
      oracle volume. The maps × ops are taken on a diagonal ((scale, union),
      (rotate-scale, difference), (shear, intersection)), so each map and each
      op appears: the full product measured about 7 s a case and would have
      pushed `pytest` past 15 minutes. Cases: the cone alone, against a box
      and a prism, cut by an apex, a parabola and a hyperbola plane; the torus
      alone, against a box, cut by three planes; affinely coaxial pairs (the
      torus with a cone, sphere and torus under every map, and with a cylinder
      and a touching cylinder under the axis scale with every op: a cylinder
      under the other two maps is an oblique extrusion, a named error); the
      in-repo STEP reader on the new forms (one test per map: it is slow on the
      torus, see the backlog); an elliptic torus across a cylinder and a scaled
      spindle torus stay named errors;
    - named-error inputs changed: `MUST_ERROR` pins a sheared cut cylinder
      ("cylinder") and an elliptic torus across a cylinder ("unsupported surface
      pair (elliptic torus and cylinder)"); `cone-scaled` and `frustum-scaled`
      moved to `CASES`; `test_boolean_transform` uses an oblique cylinder
      ("oblique") and a sheared cut cylinder; `test_revolve`'s non-uniform case
      is a revolved ring cut and turned then scaled ("non-uniform");
    - `step_reader.py` knows the cone's and torus's forms, counts every NURBS
      kind, and seeds its foot point past the apex's degenerate row;
    - `grid_runner.propose_reason` drops the run-2 reasons, and an "elliptic
      torus" unsupported pair no longer falls to gap 2. No pcurve reason was
      needed;
    - one inline Rust test (`unrepresentable_surfaces_name_themselves`) updated:
      a scaled torus is now representable, a bare cone needs its faces' range.
- **Step 4** (4c4d2b5): docs only — the roadmap, the grid report (tables
  regenerated), state and coverage 02/03, `spec/boolean-ops.md`'s pair table,
  the backlog.
- **Closing** (this commit): this summary, the goal copy, the changelog, the
  `AGENTS.md` Status, `todo.md`.

## Results

| | base (c01fd12) | now |
|---|---|---|
| `cargo test --release` | 266 passed, 2 ignored | 273 passed, 2 ignored; clippy (`--all-targets`) and fmt clean |
| `pytest` | 3312 passed, 23 skipped, 27 xfailed (9 min 30 s) | 3478 passed, 23 skipped, 12 xfailed, 0 failed (10 min 58 s) |
| `pytest -m grid` | 7016 passed, 1372 xfailed (11 min 42 s) | 7646 passed, 742 xfailed, 0 failed (12 min 12 s) |
| grid runner, all cells | 676 s | 728 s |
| grid clear overlaps in the matrix | 1713 / 1956 (87.6%) | 1929 / 1956 (98.6%) |
| grid other placements | 2369 / 3498 (67.7%) | 2783 / 3498 (79.6%) |

Script comparison against the base (`worktree/g4r2-run/compare.py`, outside
the tree): no grid cell that passed at base fails (lost 0, gained 630); no test
that passed at base fails. The two pytest ids gone are
`test_unsupported_scale_names_the_missing_piece[cone-scaled|sphere-scaled]`,
replaced inputs under decision 10; the 15 xfails gone are sample grid cells that
now pass.

The 708 run-2 cells:

| set | pass | re-pinned on G-6 |
|---|---|---|
| cone, clear (184) | 184 | — |
| cone, other (188) | 119 | 69 (`coincident`, `touch`; unscaled twins G-6) |
| cone + coaxial, other (130) | 122 | 8 (4 twins G-6; 4 `equal-radii` `rv-angled:rv-angled`) |
| cone + torus + coaxial, other (32) | 32 | — |
| torus, clear (32) | 32 | — |
| torus, other (32) | 32 | — |
| torus + coaxial, other (110) | 109 | 1 (`rv-arc-off:rv-arc-off:union:equal-radii:scale`) |

The 5 `equal-radii` re-pins were made by hand (`propose` gave R3, a done item),
as run 1 did for `rv-par:rv-par:*:equal-radii:scale`: two mapped revolves whose
cylinder walls coincide. Minimal case, recorded in G-6: a stepped revolve
scaled (1, 1.3, 0.7), united with itself moved up 0.3, "open result" (unscaled
it passes). One `coincident` cell, `cone:ex-arc:intersection:coincident:scale`,
got R2 from `propose` ("edge has 3 coedges") and was pinned on G-6 too, as its
twins are.

## What was learned

- **A cone's local frame is not a similarity of the pair's map.** The first
  coaxial rule pulled back through the first NURBS surface found; for a cone
  that frame also stretches the section against the axis by `tan a`, so a torus
  or sphere pulled back through it was no longer circular and 28 coaxial
  cone × torus cells failed "unsupported surface pair". Preferring a sphere's
  or torus's frame made them pass (23 directly, the rest were G-6).
- **Scale-dependent meshing hides in "dimensionless" ratios.** The circular
  cone's apex test `|du| ≤ 0.15·|dv|·L` assumes `|dv| = 1`; the elliptic cone's
  `v` is its source's axial distance, so the test grew with scale. The new
  tests at 1e3 found it (21 s for one mesh).
- **Structured patches need equal counts on opposite sides.** The torus's rims
  and meridians are similar ellipses that bisection sampled unequally, so its
  faces fell back to Delaunay and refinement. Matching counts by similarity
  class fixed time and triangle count together.
- **A vertex can be the only seed.** A section piece that crosses a face's
  boundary exactly at a vertex has `d == 0` there and no sign change; at scale
  10 a short piece in a corner had no other seed. Vertices on the other surface
  are now seeds.
- **Near-tangent torus planes fail for the circular torus too** (a plane within
  about a fifth of the minor radius of a tangent plane): not gap 4's; the tests
  keep clear of it and the backlog has the case.
- **The in-repo reader is the slow part of a torus test**, not the kernel: 4 s
  for a torus alone, 137 s for a marched section, from projecting in Python.

## Current state and next steps

- Gap 4 is done for the beta: no grid cell waits on a gap. The clear overlaps
  left are G-5 (24, OCP's sphere volumes) and G-8 (3, one cause).
- Next on the roadmap: G-8's last cause, docs (R7), CI wheels (R8a), then the
  release; G-6 (673 other-placement cells) and G-7 (42) to place.
- Backlog from this run (`backlog.md`, "From the gap-4 cone and torus run"):
  decision 6's measurements (no entry needed); the near-tangent torus plane;
  slow meshes of a cone cut off its axis (16k–26k triangles, 0.7–2.5 s, the
  slowest cases of the new file); the slow reader. G-6 gains the 78 cells.
- The scratch worktree `/workspace/worktree/g4r2-run` (comparison scripts,
  results, probes, a copy of the built extension) is outside the branch and
  can be deleted.

## Wiki

`~/wiki` wasn't consulted in this run; nothing in it was relied on.

## For the catalog

- jefscad's constrained NURBS surface kind now has three sources: the ellipsoid
  (run 1), the elliptic cone and the elliptic torus. A cone, sphere or ring
  torus under any affine map is exact end to end: booleans, meshing, and STEP
  read back by OpenCascade (volumes 1e-10 relative off the closed form).
- One rule covers every pair of one map's images of coaxial revolved surfaces
  (cylinder, cone, sphere, torus): pull back into a frame where both are
  circular and coaxial, use the coaxial-circle rule, map the circles back as
  ellipses. Choose a frame that is a similarity of the map (not a cone's, whose
  frame also stretches against the axis).
- Geometry grid 7016 → 7646 of 8388 cells; clear overlaps 98.6%, other
  placements 79.6%; no cell waits on a gap.
- An elliptic torus against a curved surface that isn't affinely coaxial stays
  a named error through the beta.
