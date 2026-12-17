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
| P-AR-EX | circular arc → extrude | ✅ stadium, D, circle from two arcs, arc annulus (clockwise hole arcs), rotated, uniformly scaled | ✅ vs planes (S-PL-EXA); arc wall × curved surface unsupported | `test_probes::test_arc_profile_extrusion_builds[...]` (6), `path.rs` unit tests (closing arcs, roundoff nesting). Spec §3.2 "builder rejects arcs" was out of date |
| P-EL-EX | elliptical arc → extrude | ✅ `Path2D.ellipse_arc_to`; full ellipse, half, ring with a clockwise elliptical hole, rotated, scaled | ✅ vs planes (`test_plane_ellipse_extrusion`); ellipse walls with parallel conic walls (rulings), equal walls (stacked/identical); ❌ against sphere, cone, crossing cylinder (clear error) | `test_ellipse_extrusion`, `test_plane_ellipse_extrusion`, `test_ellipse_pairs` (✅ ×3 scales) |
| P-LN-RV | line → revolve | ✅ cylinder / plane / cone by direction (`js.revolve`) | ✅ planes, coaxial pairs | `test_revolve` |
| P-AR-RV | circular arc → revolve | ✅ centred on the axis → sphere (split at the equator); off the axis → torus (convex and concave) | ✅ planes ⟂ / through the axis; coaxial pairs; tilted planes (gap 2, 2026-12-17, convex and concave); non-coaxial quadrics ❌ named error | `test_revolve` |
| P-BZ-RV / P-EL-RV | Bézier / elliptical arc → revolve | ❌ named error (general `Revolution` surface not built) | — | `test_revolve::test_revolve_unsupported_names_the_missing_piece` |

Notes:
- Cylinder/cone/sphere primitives are built directly (`build_cylinder_exact`,
  `build_cone_exact`, `build_sphere_exact`), not through extrude/revolve, so
  they have analytic `Cylinder`/`Cone`/`Sphere` surfaces.
- Open profiles are rejected at extrude (`test_primitives::test_open_path_is_rejected_at_extrude`).
- Multi-outer-contour extrusions are rejected (`src/path.rs`, "multi-outer extrusion").

Questions to settle: is a line-profile extrusion a `Plane` or a wall? (Today a
distinct `Surface::Extrusion` with `planar_surface()` adapting it to a plane
for SSI, with natural-uv "LineWall" projection.)


## Revolution column (probe 2026-11-26)

Profile → revolved surface: line ∥ axis → cylinder, ⟂ axis → plane, oblique → cone; arc centred on axis → sphere, off axis → torus; Bézier / elliptical arc → named error. All ❌ before Step 2 (`tests/test_revolve.py`).
