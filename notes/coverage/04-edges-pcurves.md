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

## STEP form per edge curve (`src/step.rs`, `spec/meshing-export.md` §6.4)

| Edge (Curve3) | STEP entity | Read back by | Status |
|---|---|---|---|
| Line, `SsiKind::Line` | `LINE` | `step_reader.py`; OCP (`test_step_ocp_corpus.py`, 32 parts × 3 scales) | ✅ |
| Arc, circular `SsiKind::Ellipse` | `CIRCLE` | both | ✅ |
| `SsiKind::Ellipse` | `ELLIPSE` | both | ✅ |
| Quad / Cubic Bézier | `B_SPLINE_CURVE_WITH_KNOTS` (one span) | both | ✅ |
| Numeric (`NumericCurve`) | `INTERSECTION_CURVE(.CURVE_3D.)`: a cubic B-spline fitted within half the declared uncertainty, and the two faces' surfaces (since 2026-12-15) | both (`test_step_intersection_curves.py`: crossing cylinders union and difference, sphere and cone minus a crossing cylinder, Steinmetz, truncated Steinmetz; × 3 scales) | ✅; an edge the fit can't follow is a named error (none found that the kernel can build) |
| Degenerate (point) | not written; a loop of only that is a `VERTEX_LOOP` | both (cone, sphere, revolve parts) | ✅ |

OCP reads every corpus part valid with the exact volume (worst 3.4e-15 relative); the
predicted rejections (radius-0 cone apex, `VERTEX_LOOP` pole caps, void shells) don't occur
(run `agent/2026-12-15-intersection-curve-export`).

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
