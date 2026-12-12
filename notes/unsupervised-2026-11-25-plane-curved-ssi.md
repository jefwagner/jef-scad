# Unsupervised run 2026-11-25: plane-curved SSI

Branch `agent/plane-curved-ssi` (from `main` at `cd5b50c`). Start 2026-11-25T01:23Z.
Goal: `goal.md` (removed after the run; history at `c9be1ee`). Budget 7 steps / 16
commits / 5 h; used 7 steps, ~9 commits, ~1 h 40 min.

## Result

The everyday cuts work. `tests/test_plane_curved.py` is a 23-case matrix of boxes
(axis-aligned, tilted, steep, interior pockets, tangent, seam- and pole-crossing)
against a cylinder, sphere and cone, with a reference volume integrated from the
exact indicator functions. At the start **20 of 23 failed**, including a box
through the side of a cylinder and every interior pocket; **all 23 pass now**, also
at 1e-3 and 1e3 (three scaled cells xfail), plus two end-to-end parts. Curved–curved:
4 of 7 generic cases pass (`tests/test_curved_pairs.py`), 3 xfail.

## What was wrong (each a real bug, in order found)

1. The analytic plane-quadric cuts are whole arcs and never checked the *plane
   face's* domain: any tool wall smaller than the section failed. Now clipped.
2. Planar tool walls are extrusions with their own natural uv; there was no pcurve
   projection or marcher normal for them (the marcher found 0 seeds: no cut).
3. `add_cut_segment` reused any edge with the same endpoints (a rim arc for a chord).
4. The sphere code assigned both half-circles to one face of a four-face sphere.
5. The cone analytic code assumed the ellipse parameter is linear in `u`.
6. Reversed-sweep arcs (`t1 < t0`): `closest_point` and `split_edges` ignored them.
7. Mesher: pole handling (unwrap tie, duplicate-vertex uv images, degenerate
   triangles), constant-uv noise runs, raw-uv Delaunay on anisotropic charts, an
   absolute cone-singularity threshold.
8. Numeric seed grid aligned with the face rectangle.

Details and the table of fixes: `notes/tolerance-audit.md`, `notes/run-status.md`.

## Decisions

- One generic mechanism (clip the exact conic to both faces, endpoints at the middle
  of the tolerance band) replaced three special cases; the old whole-arc analytic
  path stays when the arc is entirely inside both faces (it is exact and cheap).
- The marcher is kept for true plane ∥ axis and for cone hyperbolas; direct rulings
  only for tool walls (the marcher cannot sample an extrusion's uv grid).
- Two of my first matrix cases were wrong (a "tilted" box centred on its plane
  removes the whole part); fixed in the test, not hidden.
- Exact tangency is roundoff-dependent and changes with scale: an xfail, not a fix.

## Open

- Plane through a cone's apex and a cone seam at 1e3: the apex is one DCEL node but a
  segment in the uv chart, so edges leave it in the same uv direction.
- Curved–curved: parallel cylinders (dangling cap arcs), crossing cylinders (pcurve v),
  sphere minus crossing cylinder (3 coedges), the symmetric sphere pair.
- Truncated Steinmetz at 1e-6.
- Debug traces behind `JEF_DEBUG` (`NUMSSI`, `BRANCH`, `TRIFAIL`, `EARFAIL`,
  `CUTSKIP`).
