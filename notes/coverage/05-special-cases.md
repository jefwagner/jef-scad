# 05 — Special cases

Cross-cutting situations. Each row lists where it applies and its evidence.
`spec/boolean-ops.md` §7 (coincident faces), §7.5 (degenerate contact), §11
(degeneracy/scale) are normative.

## Coincidence and contact

| ID | Case | Status | Evidence |
|---|---|---|---|
| X-COPL | coplanar faces, straight outline algebra | ✅ ✅scale | `test_tier2::test_flush_pocket_contained_outline`, `test_union_contained_outline`, `test_nested_region_island_in_hole`, `test_scale_robust::test_flush_tool_cap` |
| X-COPL-C | coplanar faces with curved outlines | ✅ flush cuts (glyph engraving, `slot-flush-top`); ✅ touching/contained unions, intersections and differences (boss on a plate: circle, stadium, rounded rectangle; stacked cylinders; below the plate); ✅ partial overlap of two curved outlines (state 6); ✅ the grid's flush bottoms and stacked shapes with curved outlines (2026-12-19, run `agent/2026-12-19-g6-flush-faces`: 668 of the 673 G-6 cells pass; coplanar rims split where they cross, flush and stacked Bézier rims, stacked rings, shared corners); 🟡 5 `equal-radii:scale` cells of mapped revolves (backlog G-6) | `test_coincident::boss-*`, `stacked-*`, `round-rect-boss-union` (✅ ×3 scales); `boss-overhanging-union`, `stacked-stadiums-shifted-union` ✅ ×3 scales; `test_g6_flush_faces` (flush cylinders, Bézier extrusions on a prism, a tube on a cylinder, a pillow on a wavy square, mapped tubes) ✅ ×3 scales; grid `box:ex-cubic:*:coincident:*`, `cylinder:cylinder:*:coincident:*`, `cylinder:ex-arc:union:touch:*` ✅ |
| X-KISS | kissing solids (face contact) | ✅; ✅ a curved face tangent along a curve that is its own edge (a half torus on a box: two solids, R2 split, 2026-12-16); ✅ meshed since 2026-12-18: a disc inscribed in the square it stands on (the face pinched at the tangent points, a figure eight) and a prism standing on a cap it overhangs (no slit loops) (G-8, `test_grid_mesh_check`) | `test_tier2::test_kissing_cubes_union`, `test_kissing_cubes_intersection_is_empty`; `test_r2_split::test_kind3_*`; grid `*:rv-arc-off:union:touch:*` (7 cells); `test_grid_mesh_check::test_a_circle_inscribed_in_a_coplanar_square`, `test_a_prism_stood_on_a_cap_leaves_no_slit` (3 scales); grid `box:{cylinder,cone,rv-*}:*:touch:*` mesh |
| X-EDGE | edge-on-edge / point contact | ✅ | `test_tier2::test_curve_and_point_contact` |
| X-COCY | coincident cylindrical / spherical / conical surfaces | ✅ identical (all ops), coaxial equal-radius: longer, shorter, sub-range, overlapping, half of itself; ✅ a difference that leaves pieces touching along a circle of equal radius (R2 split, 2026-12-16) | `test_coincident::*-identical-*`, `cylinder-minus-*`, `overlapping-cylinders-*` (✅ ×3 scales; `test_scale_curved` ×11); `test_r2_split::test_kind1_*`; grid `*:equal-radii:*` R2 cells (16) |
| X-COCY-CAP | stacked equal cylinders (coplanar circular caps) | ✅ union, intersection, difference | `test_coincident::stacked-equal-cylinders-*`, `test_scale_curved::stacked-cylinders-union` |
| X-COPL-CV | coplanar cap vs curved face boundary (flush equator, cap corner) | ✅ | `test_plane_curved` (sph-half-through-center, cone-through-base-edge) |
| X-TANG | tangency (plane–cylinder) | 🟡 | see S-PL-CY-T |
| X-TANG-CC | tangency curved–curved | ✅ spheres, external and internal cylinders (all ops, mesh included, since 2026-12-17), half-cylinders back to back, a cylinder on a half torus's corner circle (`test_r3_tangency`) | `test_coincident::cylinder-in-cylinder-*`, `cylinders-external-*`, `sphere-on-cap-union` |
| X-IDEM | silent no-op guard (difference that removed nothing) | ✅ | `boolean.rs::ensure_not_silent_noop`, `test_boolean_errors` |

## Parametric singularities

| ID | Case | Status | Evidence |
|---|---|---|---|
| D-SEAM-CY | cut crossing the cylinder `u` seam | ✅ | `test_plane_curved::cyl-side-segment-seam` |
| D-SEAM-SP | cut crossing the sphere seam / hemisphere boundary | ✅ | `sph-cap-seam-side`, `sph-half-through-center` |
| D-SEAM-CO | cut crossing the cone seam | ✅ ✅scale 1e-3, 1e3 (state 6) | `cone-parallel-hyperbola` |
| D-POLE | section through/near a sphere pole | ✅ | `sph-cap-near-pole` |
| D-APEX | cut through the cone apex | ✅ plane (S-PL-CO-A); a cylinder through the apex since 2026-12-17 (S-CO-CY-Z) | S-PL-CO-A, S-CO-CY-Z |
| D-SEAM-CC | curved–curved cut across a seam | ✅ (state 6); a section tangent to a seam stays ❌ (S-SP-CY-X) | S-CY-CY-X |
| D-CAP | cut crossing a cap rim | ✅ | `cyl-steep-crosses-caps`, `cyl-cap-corner` |
| D-SEAM-1 | a cut across a face that wraps its own seam (a wall or torus band swept from one closed full-turn segment) | ✅ since 2026-12-18: a boolean's operand is built with the segment as two half turns; a primitive alone keeps its seamed face (its STEP seams) | `test_mesher_causes`::test_a_one_segment_closed_path_cut_through_its_centre (torus, ellipse; ×3 scales) |
| D-POLE-MESH | mesh at a sphere's pole under a large scale | ✅ since 2026-12-18: the mesher's same-point test is in 3D units (`sphere:ex-cubic:a-b:cross:rotate` at 1e3) | `test_mesher_causes`::test_a_pole_pcurve_is_judged_in_3d |

## Result topology

| ID | Case | Status | Evidence |
|---|---|---|---|
| T-SPLIT | difference producing 2 solids | ✅ | `test_tier2::test_cylinder_cut_in_two`, `cyl-through-slab` |
| T-EMPTY | empty result | ✅ | `test_boolean_planar::...disjoint`, `test_tier2::kissing` |
| T-INNER | interior void (closed pocket) | ✅ | `*-interior-pocket` |
| T-NOOP | disjoint subtractor | ✅ ✅scale | `test_scale_robust::test_difference_with_disjoint_subtractor_is_noop` |
| T-PARTIAL | partial / isolating reassembly (non-closed results) | ⬜ non-goal so far | — |
| T-NECK | a face with a hole whose bridge would run along another face's mesh segment (two piercing points of a straight edge, one on the outer loop and one on a hole) | ✅ meshed since 2026-12-18: the bridge goes through a Steiner vertex (G-8's last cells) | `test_mesher_causes`::test_a_bridge_along_another_faces_segment_is_split, grid `ex-line:rv-arc-on:b-a:cross:*`, `cargo test` mesher `a_bridge_along_*` |
| T-BAND | `Node.faces()` of a face whose outer loop encloses no area (a wall swept from one closed segment) | ✅ since 2026-12-18: described at the surface's uv centroid | `test_mesher_causes`::test_faces_describes_a_wall_swept_from_one_closed_segment |

## Scale and tolerance (spec §11.1)

| ID | Case | Status | Evidence |
|---|---|---|---|
| K-PLANAR | planar booleans, squares 1e-10..1e10, labels 1e-8..1e8 | ✅ | `test_scale_robust` |
| K-CURVED | curved pairs 1e-6..1e6 | ✅ (steinmetz-trunc 1e-6 passes since 2026-12-17) | `test_scale_curved` |
| K-PL-CV | plane–curved matrix at 1e-3, 1e3 | ✅ (state 6: no xfails) | `test_plane_curved` scaled params |
| K-ANISO | anisotropic uv (thin cylinders, fine cones) | ✅ | `cargo test` pip2d anisotropic tests, `test_scale_robust` |
| K-MESH | mesher legalization is scale invariant | ✅ cyl/cone | `test_plane_curved` scaled |

## Diagnostics

| ID | Case | Status | Evidence |
|---|---|---|---|
| E-MSG | failure messages name operation, operands, face, uv | ✅ | `test_boolean_errors` |
| E-DEPTH | engraving depth warnings | ✅ | `test_dice_fit` |
