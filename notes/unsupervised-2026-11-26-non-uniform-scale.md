# Run report: non-uniform scale (2026-11-26)

Branch `agent/non-uniform-scale`. Budget 7 steps / 16 commits / 4.5 h; used 7 steps, 8 commits, under 1 h.

## What changed
- `Ellipse2` and elliptical-arc profile segments (`Path2D.ellipse_arc_to`), exact `Ssi` ellipse cap edges.
- `scale(sx,sy,sz)` on extrusions and cylinders (profile mapped by the 2x2 part; xy-uniform keeps exact cylinder/cone). Sphere, cone, oblique and reflected maps raise named errors.
- Plane x elliptical wall; parallel conic walls meet in rulings; equal walls are the same surface (stacked/identical ovals, coaxial slices).
- Tests: non-uniform scale, ellipse extrusion, plane-ellipse, ellipse pairs, scale sweep 1e-6..1e6, three end-to-end models.

## Matrix before/after
Non-uniform scale: extrusion and cylinder rejected -> done; sphere/cone rejected -> named errors. Elliptic segment: none -> done.

## Decisions
Bottom cap edges use reversed parameter (s=-t, normal -w) because `Curve2` cannot express a parameter flip. Rim attach restricted to extrusion walls and to pieces inside the wall face. Reflection check added to extrusion building (a reflected extrusion was silently invalid).

## Stalls
None.

## Open
Tangent box face on an ellipse end (roundoff-dependent xfail); elliptical wall vs sphere/cone/crossing cylinder (clean "unsupported surface pair"); ellipsoid and elliptic cone; scaling a boolean result; shear and reflection. Carried over: tangent sphere sections, tool through cone apex, curved partial overlap of coplanar outlines, pinched internal tangency.

## Suggested next
Elliptical wall against sphere/cone, or revolve/torus surface breadth.

## Final counts
cargo 201 passed / 2 ignored; pytest 1175 collected, 0 failures, 28 xfail.
