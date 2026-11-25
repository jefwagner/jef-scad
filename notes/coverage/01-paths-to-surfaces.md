# 01 — Path segments → surfaces

`Path2D` segment types today (`src/path.rs`): **line, circular arc, quadratic
Bézier, cubic Bézier**. Elliptical arc is not a segment type (an ellipse would
come from a non-uniform scale of a circle, see 02).

Surface type produced by sweeping one profile segment:

| Segment | Extrude (linear) | Revolve about an axis |
|---|---|---|
| line, ∥ extrusion/axis-plane rule | Plane (as `Extrusion` w/ line profile, "wall") | cylinder (line ∥ axis), cone (line oblique), plane (line ⟂ axis) |
| circular arc | cylinder-like `Extrusion` (arc profile) | sphere, torus (by arc centre position) |
| elliptical arc | elliptic cylinder (`Extrusion`) | ellipsoid / spheroid, general revolution |
| quadratic Bézier | `Extrusion` (quad profile) | general revolution (conic of revolution) |
| cubic Bézier | `Extrusion` (cubic profile) | general revolution |

Current status:

| ID | Cell | Build | Boolean-ready | Evidence |
|---|---|---|---|---|
| P-LN-EX | line → extrude | ✅ | ✅ | `test_primitives::test_extruded_square`, `test_boolean_planar` |
| P-QD-EX | quad Bézier → extrude | ✅ | ✅ vs plane | `test_primitives::test_extruded_circle_quadratic_area`, `test_boolean_glyph` (glyphs are quad/cubic) |
| P-CB-EX | cubic Bézier → extrude | ✅ | ✅ vs plane | `test_boolean_glyph::test_glyph_engraving` |
| P-AR-EX | circular arc → extrude | ❌ construction fails validation: `coedge ... pcurve is inconsistent with its 3D curve (face on a plane)` — the mirrored arc on the top cap is on the wrong side (`mirror_v`, `Curve2::Arc` cannot express `t -> -t`) | ❌ (cannot build) | `test_probes::test_arc_profile_extrusion_builds[...]` (6 xfail: stadium, D, two-arc circle, arc annulus, rotated, scaled). The compiler accepts arcs; the spec §3.2 "builder rejects arcs" is out of date |
| P-EL-EX | elliptical arc → extrude | ⬜ no segment type | ⬜ | — |
| P-*-RV | any segment → revolve | ⬜ no `revolve` API, no `Revolution` surface | ⬜ | spec §3.7 only |

Notes:
- Cylinder/cone/sphere primitives are built directly (`build_cylinder_exact`,
  `build_cone_exact`, `build_sphere_exact`), not through extrude/revolve, so
  they have analytic `Cylinder`/`Cone`/`Sphere` surfaces.
- Open profiles are rejected at extrude (`test_primitives::test_open_path_is_rejected_at_extrude`).
- Multi-outer-contour extrusions are rejected (`src/path.rs`, "multi-outer extrusion").

Questions to settle: is a line-profile extrusion a `Plane` or a wall? (Today a
distinct `Surface::Extrusion` with `planar_surface()` adapting it to a plane
for SSI, with natural-uv "LineWall" projection.)
