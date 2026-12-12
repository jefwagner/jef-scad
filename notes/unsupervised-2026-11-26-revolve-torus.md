# Run report: revolve and torus (2026-11-26)

Branch `agent/revolve-torus`. Budget 7 steps / 18 commits / 5 h; used 7 steps, 10 commits (with this report)
(including the goal), about 1 h of wall-clock.

## What changed
- `js.revolve(path, angle_rad=tau)` (`src/revolve.rs`): one closed profile of lines and
  circular arcs in the (r, z) half-plane. Each segment becomes the analytic surface it
  generates: cylinder, plane (disk/annulus), cone, sphere (centred on the axis, split at its
  equator, poles as in `sphere()`), torus (arc centred off the axis, convex or concave).
  Curved faces are split into spans of at most pi; a partial sweep adds two planar caps.
  Bezier / elliptical segments, holes, axis-crossing profiles and non-uniform scale give named
  errors.
- `Surface::Torus` (eval, derivatives, `project_uv` with a tube-angle branch `v_mid`, quartic
  ray solver, point in solid, closest point, structured patch meshing, `ProjectSurface::Torus`).
- Booleans: plane x torus for planes perpendicular to the axis or through it (circles);
  coaxial cylinder / cone / sphere / torus pairs from the crossings of their meridians; equal
  tori are one surface.
- Tests: `tests/test_revolve.py` (about 270 cases; suite total 1333 collected, 0 failures, 28 xfail): volumes, scale sweep 1e-6..1e6, cuts,
  coaxial inclusion-exclusion pairs, three end-to-end models.

## Matrix before / after
Revolve: absent -> lines and circular arcs. Torus: absent -> full surface, plane (two
orientations) and coaxial pairs. Spiric sections, Bezier/elliptical profiles: named errors.

## Bugs found on the way (all pre-existing, all fixed)
- DCEL leaving rays: `dir_b` was the arriving tangent and a decreasing edge parameter flipped
  both. A chord from vertex to vertex on an `AntiAligned` cap (any cylinder or tube cut by a
  plane through its axis) closed no region. Cycles of an `AntiAligned` face are now reversed
  to its convention instead of relying on the mirrored traversal.
- Ear clipping let a triangle step over a vertex a rounding error off its diagonal
  (T-junction, "open boundary").
- `ray_cone` returned nothing for a ray parallel to a generator, and the point-in-solid rays
  are at exactly 45 degrees to the axis: every 45-degree cone misclassified about a fifth of
  its points.
- The duplicate-point distance of uv loops was capped at 1e-12 absolute: a ring 2e4 across lost
  its hole (open result at scale 1000 only).
- `ray_torus` had to solve in units of the major radius (it failed at 1e-3 and 1e3).

## Decisions
- No general `Revolution` surface: revolved segments become the analytic surfaces they are, so
  every existing cylinder/cone/sphere path applies unchanged. Bezier profiles wait for it.
- A tilted plane against a torus stays an error: the numeric marcher gave a 10% wrong volume.
  The error is raised only when the torus face is near the plane face (`torus_face_near_box`),
  so engraving a label on a token with filleted rims works.
- `Torus::v_mid` stores the tube-angle branch in the surface (a chart property).

## Stalls / open
- Partial-sweep caps flush with a cutter face that also crosses the interior (and, without any
  revolve, an L-shaped box minus a half-space flush with its inner wall): planar coincident
  groups with partial overlap. xfail `test_partial_tube_cut_flush_with_a_cap_plane`.
- A cone whose meridian passes through a torus profile vertex: open result (xfail).
- Tilted planes against a torus (spiric); non-coaxial torus pairs; torus x extrusion wall.
- A sphere tangent to a cylinder at one point: pcurve tolerance 1e-37 (also `js.sphere`).
- Horn and spindle tori; STEP mapping; non-uniform scale of a revolved solid.

## Suggested next
Coincident planar groups with partial overlap (it blocks cuts flush with an inner wall, in
planar and revolved parts alike), then the general `Revolution` surface for Bezier profiles
(fonts-in-the-round, knobs with spline profiles), or tilted plane x torus by a proper
quartic-section tracer.
