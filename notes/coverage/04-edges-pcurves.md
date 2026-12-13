# 04 — Edge and pcurve types

Every b-rep edge has a 3D curve (`Curve3`) and, per adjacent face, a pcurve in
that face's uv domain (`Curve2`). Both must agree (checked by
`brep.rs` validation: "pcurve inconsistent with its 3D curve").

| Edge (Curve3) | pcurve forms (Curve2) | Origin |
|---|---|---|
| Line | Line | box edges, plane–plane, rulings, apex lines |
| Arc (circular) | Arc, Line (on cylinder/cone/sphere uv), `Ssi` | cap rims, equators, plane sections that are circles |
| Quad / Cubic Bézier | Quad / Cubic | extrusion profiles, plane–extrusion cuts |
| Ssi (`SsiKind::Line` / `Ellipse`) | `SsiPcurve2` (continuous u about the arc midpoint) | plane–cylinder/cone/sphere conic sections |
| Numeric (`NumericCurve`) | `NumericPcurve2` | curved–curved marched curves |
| Hyperbola / parabola | — (no exact type; goes through Numeric) | plane–cone off-ellipse |
| Degenerate (point) | full-uv segment | sphere poles, cone apex |
| Elliptical arc as a profile segment | not audited | ✅ built: `Path2D.ellipse_arc_to`, elliptical extrusions (state 6) |

## Pcurve projection per face surface

| Edge curve ↓ / face surface → | Plane | LineWall | Cylinder | Cone | Sphere | Curved Extrusion |
|---|---|---|---|---|---|---|
| Line | ✅ | ✅ natural u | ✅ | ✅ | ✅ (meridians) | ✅ |
| Arc | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ build only (bottom-cap arc edge has reversed parameter s = −t, circle about −w) |
| Ssi ellipse | ✅ | ✅ (`ProjectSurface::LineWall`) | ✅ | ✅ | ✅ | ❌ |
| Numeric | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ |

Evidence: `cargo test` `boolean::plane_curved_pcurves_round_trip`,
`geom` pcurve tests, `test_plane_curved.py`. The crossing-cylinder seam case (`cylinder-minus-crossing-cylinder`) passes
(state 6).

## Edge-level invariants (need tests named per cell if we want to track them)

- shared edges used by exactly 2 coedges (watertight/manifold): checked in every
  boolean test via the mesh; a validation error names the edge.
- seam edges appear as two coedges on the same face: ✅ cylinder/cone/sphere builds.
- arc sweep direction reversed (`t1 < t0`): fixed in the plane-curved run; ✅
  unit tests in `boolean.rs`.
