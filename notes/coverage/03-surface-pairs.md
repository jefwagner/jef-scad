# 03 — Surface pair → intersection curve

The core table. For each unordered pair of surface types: what curve is the
intersection, how the kernel computes it (**A** analytic closed form,
**N** numeric marcher `src/numeric.rs`), and status. Dispatch is in the SSI
loop of `boolean()` in `src/boolean.rs` (search `unsupported surface pair`).

Types: PL plane, WL line-profile extrusion wall (treated as PL via
`planar_surface()`), EX curved-profile extrusion, CY cylinder, CO cone, SP sphere.

|  | PL/WL | EX (quad/cubic) | EX (arc) | CY | CO | SP |
|---|---|---|---|---|---|---|
| **PL/WL** | line, A ✅ | profile image, A ✅ | ellipse / circle arc, A ✅ (state 6) | see below | see below | see below |
| **EX (quad/cubic)** | — | ∥ rulings, A ✅; crossing N ✅ | ∥ rulings, A ✅; crossing N ✅ | ∥ rulings, A ✅; crossing N ✅ | N ✅ | N ✅ |
| **EX (arc)** | — | — | ∥ rulings, A ✅; crossing N ✅ | ∥ rulings, A ✅; crossing N ✅ | N ✅ | N ✅ |
| **CY** | — | — | — | N 🟡 | N 🟡 | N 🟡 |
| **CO** | — | — | — | — | N 🟡 | N 🟡 |
| **SP** | — | — | — | — | — | N 🟡 |

"∥" is a pair with parallel ruling directions (S-EX-EX-RULED, below); a pair
whose directions cross is marched (N), since gap 1 (2026-12-17). An EX wall
against a torus still falls through to `unsupported("boolean: unsupported
surface pair")` (R6: out of the beta's matrix).

## Plane with each surface

| ID | Pair | Curve | Method | Status | Evidence |
|---|---|---|---|---|---|
| S-PL-PL | plane–plane | line | A `plane_plane_line` + `clip_line_to_faces` | ✅ ✅scale 1e-10..1e10 | `test_boolean_planar`, `test_scale_robust` |
| S-PL-EXL | plane–wall (line profile) | line | via `planar_surface` → S-PL-PL | ✅ | `test_boolean_planar`, glyph tests |
| S-PL-EXQ | plane–extrusion (quad/cubic profile) | same-degree Bézier image, or isoline | A `plane_extrusion_cuts` | ✅ ✅scale | `test_boolean_glyph`, `test_engrave_*`, `test_scale_robust` |
| S-PL-EXA | plane–extrusion (arc profile) | ellipse / circle arc, clipped to both faces | A: the wall is treated as a cylinder (`ArcWall::cylinder`), `plane_cylinder_ellipse` + `plane_ellipse_clipped_cuts`; natural uv via `ProjectSurface::ArcWall` | ✅ ✅scale 1e-3, 1e3 (stadium, D, ring; side, end, join, caps, tilted, pockets) | `test_plane_arc_extrusion::test_plane_tool_on_arc_extrusion` (21 cases × 3 scales), `test_arc_extrusion_as_tool` |
| S-PL-EXP | plane ∥ extrusion direction | rulings | A `plane_cylinder_rulings` for arc walls; `parallel_ruled_cuts` for quad/cubic profiles (2026-12-13) | ✅ ✅scale 1e-3, 1e3 | `test_plane_arc_extrusion` (straight-side, through-slab, pocket cases); `test_parallel_ruled_walls[dome-box-*]` (3 ops × 3 scales) |
| S-PL-CY-O | plane–cylinder, oblique/perpendicular | ellipse / circle, clipped to both faces, seam-split | A `plane_cylinder_cuts` | ✅ ✅scale | `test_plane_curved` (cyl-* cases, ×1e-3/1e3) |
| S-PL-CY-P | plane ∥ cylinder axis | 2 rulings | A `parallel_plane_cylinder_cuts` | ✅ (✅scale except tangent 1e-3) | `test_plane_curved` cyl-side-segment-*, cyl-through-slab |
| S-PL-CY-T | plane tangent to cylinder | line contact | A (tangent test) | ✅ ✅scale 1e-3, 1e3 (state 6) | `test_plane_curved::cyl-tangent-box` |
| S-PL-SP | plane–sphere | circle clipped to 4 faces | A `plane_sphere_ellipse` + `plane_ellipse_clipped_cuts` | ✅ ×3 scales; the oblique frame passes since 2026-12-16 (grid, `notes/grid-2026-12.md`) | `test_plane_curved` sph-*; ✅ grid `box:sphere:*:overlap:rotate`, `box:sphere:*:cross:rotate` (was backlog G-1); `test_grid_kernel_causes::test_box_and_sphere_under_an_oblique_rotation` |
| S-PL-SP-T | plane tangent to sphere | point | — | ✅ difference above/below and point-contact union | `test_probes::plane-tangent-sphere-*` |
| S-PL-CO-E | plane–cone, ellipse | ellipse | A `plane_cone_ellipse` | ✅ ×3 scales; the oblique frame and the box across the cone pass since 2026-12-16 (grid, `notes/grid-2026-12.md`) | `test_plane_curved` cone-perpendicular, -oblique-ellipse, -near-apex-cap; ✅ grid `box:cone:*:overlap:rotate`, `box:cone:*:cross:none|rotate` (were backlog G-1, G-2; scaled, gap 4) |
| S-PL-CO-H | plane–cone, hyperbola/parabola | hyperbola, parabola | N (falls to `numeric_ssi_cuts`) | ✅ ✅scale 1e-3, 1e3 (state 6) | `test_plane_curved::cone-parallel-hyperbola` |
| S-PL-CO-A | plane through apex | 2 generator lines (or 1 / point) | A `plane_cone_apex_lines` | ✅ ✅scale 1e-3, 1e3 (state 6) | `test_plane_curved::cone-through-axis` |
| S-PL-CO-2N | plane meeting both nappes | — | — | ➖ solids are a single nappe | — |

Interior pockets (a closed section entirely inside one curved face):
`cyl-interior-pocket`, `sph-interior-pocket`, `cone-interior-pocket` ✅.

## Curved with curved (all numeric today)

Numeric sections export to STEP as `INTERSECTION_CURVE`s since 2026-12-15
(`04-edges-pcurves.md`, "STEP form per edge curve"; `test_step_intersection_curves.py`
covers S-CY-CY-X, S-SP-CY-X, S-CO-CY-X, S-CY-CY-S).

| ID | Pair | Evidence | Status |
|---|---|---|---|
| S-SP-SP-L | sphere–sphere (analytic circle clipped to both faces) | `test_tier2::test_sphere_sphere_numeric_ssi_lens`, `test_scale_curved::sphere-lens`, `test_curved_curved::spheres-*` ✅scale 1e-6..1e6 | ✅ |
| S-SP-SP-D | sphere minus sphere (generic) | `test_curved_pairs::sphere-minus-sphere` | ✅ |
| S-SP-SP-S | sphere(5)−sphere(3)@(4,0,0) and diagonal (circle through a pole and a seam): difference, union, intersection | `test_curved_curved::spheres-5-3-*`, `test_scale_curved::spheres-5-3-symmetric` ✅scale | ✅ |
| S-SP-CY-I | sphere ∩ cylinder through | `test_curved_pairs::sphere-cap-cylinder`; ✅ grid `sphere:cylinder:*:overlap:none|rotate` (scaled: gap 4; was backlog G-2, fixed 2026-12-16) | ✅ (grid 2026-12-16, `notes/grid-2026-12.md`) |
| S-SP-CY-D | sphere − offset cylinder hole | `test_curved_pairs::sphere-minus-offset-hole` | ✅ |
| S-SP-CY-X | sphere − crossing/offset cylinder (x, y, z axes, oblique, blind, through the centre, side clip; union, intersection) | `test_curved_curved::ball-*`, `test_curved_pairs::sphere-minus-crossing-cylinder` ✅×3 scales; tangent to a seam meridian ✅ since 2026-12-16 (`ball-hole-z-tangent-to-seam`); tangent to the equator ✅ ×3 scales (`ball-hole-x-tangent-to-equator`, state 6) | ✅/🟡 |
| S-CY-CY-P | cylinder − parallel cylinder (inside, off-axis, breaking out, rotated, blind, cavity; union, intersection) | `test_curved_curved::bar-*`, `test_curved_pairs::cylinder-minus-parallel-cylinder` ✅×3 scales, `test_scale_curved::bar-off-axis-bore` 1e-6..1e6 | ✅ |
| S-CY-CY-X | cylinder − crossing cylinder (different radii) | `test_curved_pairs::cylinder-minus-crossing-cylinder` — passes since the arc bbox fix (`angle_in_range` for backward sweeps) and finer cap polygons; the earlier xfail was a symptom; meshed since 2026-12-18 (a cylinder half's chord between its seams was the bore's seam line), difference and union ×3 scales (`test_mesher_causes`::test_crossing_cylinders_of_different_radii) | ✅ |
| S-CY-CY-S | Steinmetz (equal radii, crossing) | `test_curved::test_steinmetz_bicylinder_intersection`, `test_scale_curved::steinmetz`, `test_r3_tangency::test_truncated_steinmetz_at_a_small_scale` | ✅ (the 1e-6 truncated variant passes since 2026-12-17) |
| S-CY-CY-ST | tangent cylinders | external union/intersection/difference ✅; internal ✅ all three ops, mesh included, since 2026-12-17: the walls are split along the tangent line (`test_r3_tangency::test_cylinder_internally_tangent_to_a_cylinder`, `test_coincident::cylinder-in-cylinder-*`) | ✅ |
| S-CO-SP | cone − sphere, sphere − cone | `test_probes::cone-minus-sphere`, `sphere-minus-cone`; ✅ grid `sphere:cone:*:overlap:none|rotate` (scaled: gap 4; was backlog G-2, fixed 2026-12-16) | ✅ (grid 2026-12-16, `notes/grid-2026-12.md`) |
| S-CO-CO | cone − cone, cone ∩ inverted cone | `test_probes::cone-minus-cone`, `cone-meets-inverted-cone`; ✅ grid `cone:cone:*:overlap:none|rotate`, `cone:rv-angled:*:cross:none|rotate` (scaled: gap 4; were backlog G-1, G-4, fixed 2026-12-16; `test_grid_kernel_causes::test_cone_tip_cut_off_by_a_crossing_frustum`) | ✅ (grid 2026-12-16, `notes/grid-2026-12.md`) |
| S-CO-CY-Z | cone − parallel-axis cylinder | `test_curved_curved::cone-bore-*`, `test_probes::cone-minus-cylinder-z` ✅×3 scales; through the apex ✅ ×3 since 2026-12-17 and beside it since 2026-12-16 (`cone-bore-through-apex`, `cone-bore-beside-apex`, `test_r3_tangency::test_bore_whose_wall_passes_through_a_cone_apex`); ✅ grid `cylinder:cone:*:overlap:none|rotate` (scaled: gap 4; was backlog G-2, fixed 2026-12-16) | ✅ (grid 2026-12-16, `notes/grid-2026-12.md`; scaled: gap 4) |
| S-CO-CY-X | cone − crossing cylinder | `test_probes::cone-minus-cylinder-x` (passes after the same fixes) | ✅ |
| S-SP-SP-T | tangent spheres (internal, external) | `test_probes::sphere-in-sphere-internal-tangent`, `spheres-external-tangent-union` | ✅ |
| S-CY-SP-T | tangent sphere/cylinder | — | ❓ not probed |

## Everything with Extrusion

| ID | Pair | Status |
|---|---|---|
| S-EX-EX | extrusion–extrusion (non-planar: arc, elliptical, quad, cubic walls), crossing directions | ✅ N (gap 1, 2026-12-17): `numeric_ssi_cuts`, the wall measured by the closest point on its unbounded profile; ×3 scales `test_gap1_extrusion` (every kind × a stadium, quad/cubic × a pillow); grid `ex-*:ex-*:*:cross` all pass |
| S-EX-EX-RULED | parallel ruled walls: quad/cubic wall against a quad/cubic, line, arc or elliptical wall, a cylinder, or a plane ∋ the direction | rulings through the 2D crossings of the cross-sections (`parallel_ruled_cuts`, `src/section2d.rs`; spec §3.2 "Parallel ruled walls"); tangent = contact; overlapping curved walls a named error, except walls swept from the same Bézier along parallel directions, which are one surface (§7.6, 2026-12-19: G-7, `test_g6_flush_faces::test_a_bezier_extrusion_against_itself` ×3 scales) | ✅ ×3 scales `test_parallel_ruled_walls` (dome-dome, cubic-dome-dome, dome-cylinder, dome-arc-wall, dome-box; 3 ops; two-glyph tool unions "10", "60", "00", "69"); `section2d` unit tests; the dice xfails d12 oblique, d100 regular and the two-digit tool union (2026-12-13) |
| S-EX-EX-PAR | elliptic/circular walls with parallel axes | rulings (`parallel_wall_rulings`); equal walls = same surface | ✅ ×3 scales `test_ellipse_pairs` |
| S-PL-EXE | plane–elliptical wall | exact ellipse via conjugate semi-diameters | ✅ ×3 scales `test_plane_ellipse_extrusion`, tangent-top included since 2026-12-17; `test_r3_tangency::test_box_tangent_to_an_elliptical_wall_along_a_ruling` |
| S-EX-CY / CO / SP | curved extrusion (arc, elliptical, quad, cubic) with a crossing cylinder, a cone or a sphere | ✅ N (gap 1, 2026-12-17): ×3 scales `test_gap1_extrusion` (4 kinds × 3 surfaces, 4 ops, OCP read-back); grid: all clear cells pass; flush or stacked cells against cones pass since 2026-12-19 (G-6) |
| S-EX-TO | curved extrusion with a torus | ❌ named error "unsupported surface pair" (R6), tested: `test_gap1_extrusion::test_a_curved_wall_against_a_torus_is_a_named_error`, `test_ellipse_pairs::test_unsupported_pair_is_a_clear_error` |

## Missing surface types (rows/columns to add later)

General `Revolution`; NURBS beyond the ellipsoid, the elliptic cone and the elliptic torus. See 02.

## Ellipsoid rows (gap 4 run 1, 2026-12-18)

| id | pair | section | status | tests |
|---|---|---|---|---|
| S-PL-EL | plane × ellipsoid | exact ellipse (`plane_ellipsoid_ellipse`) | ✅ | `test_gap4_ellipsoid` (box cap, 3 maps × 3 ops × 3 scales); `boolean::tests`; grid `box:sphere`, `box:rv-arc-on` under scale, all pass |
| S-EX-EL | extrusion (line, arc, ellipse, quad, cubic) × ellipsoid | line walls: ellipse; curved walls: marched | ✅ | `test_gap4_ellipsoid` (prism, 3 maps); grid `sphere`/`rv-arc-on` × `ex-*` under scale, all pass |
| S-CY-EL, S-SP-EL, S-EL-EL | cylinder, sphere, ellipsoid × ellipsoid | marched through the implicit equation; equal ellipsoids are coincident | ✅ | grid, all 282 cells of the "allowed" set pass |
| S-CO-EL | cone × ellipsoid | marched (or coaxial, below) | ✅ since run 2 | grid `sphere:cone`, `cone:rv-arc-on` under scale |
| S-TO-EL | torus × ellipsoid | coaxial only (below) | ✅ coaxial; else ❌ "unsupported surface pair" (out) | grid |

## Elliptic cone and torus rows (gap 4 run 2, 2026-12-18)

| id | pair | section | status | tests |
|---|---|---|---|---|
| S-PL-ECO | plane × elliptic cone | exact ellipse where closed, two rulings through the apex; parabola, hyperbola marched | ✅ | `test_gap4_cone_torus` (box, apex/parabola/hyperbola planes, 3 maps × 3 scales); grid `box:cone`, `box:rv-angled` under scale |
| S-EX-ECO | extrusion × elliptic cone | marched | ✅ | `test_gap4_cone_torus` (prism); grid `cone`/`rv-angled` × `ex-*` under scale |
| S-CU-ECO | cylinder, sphere, cone, ellipsoid, elliptic cone × elliptic cone | marched; equal elliptic cones coincident (`same_affine_revolved`) | ✅ | grid, all clear cells pass |
| S-AFF-COAX | one map's images of coaxial revolved surfaces (cylinder, cone, sphere, torus) | exact ellipses (`affine_coaxial_sections`), contacts included | ✅ | `test_gap4_cone_torus` (torus with cylinder, cone, sphere, torus, touch); grid `equal-radii`, `touch` under scale |
| S-PL-ETO | plane × elliptic torus | marched (exact ellipses where the coaxial rule applies) | ✅ (a plane near a tangent plane fails, as for the circular torus: backlog) | `test_gap4_cone_torus` (box, three planes); grid `box:torus`, `box:rv-arc-off` under scale |
| S-CU-ETO | elliptic torus × a curved surface not affinely coaxial | — | ❌ "unsupported surface pair (elliptic torus and …)" (out of scope) | `test_gap4_cone_torus`, `test_non_uniform_scale` |


## Torus rows (2026-11-26)

| id | pair | section | status | tests |
|---|---|---|---|---|
| S-PL-TO-P | plane ⟂ axis – torus | 0–2 concentric circles (`plane_torus_circles`) | ✅ ×3 scales | `test_revolve` (torus cut by a perpendicular plane, slab, block with a ring groove) |
| S-PL-TO-A | plane containing the axis – torus | 2 circles of the minor radius | ✅ ×3 scales | `test_torus_halved…`, `test_grooved_disc_halved` |
| S-PL-TO-O | other planes – torus | spiric / Villarceau, marched (`numeric_ssi_cuts`), `INTERSECTION_CURVE` in STEP | ✅ ×3 scales (2026-12-17, gap 2): one and two closed curves, convex and concave torus faces, 4 ops; the bitangent plane (Villarceau circles), a plane tangent along the top parallel, at an outer- or inner-equator point (figure eight) or at a tilted point; grid S-PL-TO, all 88 cells; ✅ since 2026-12-18 a plane just past a tangent plane of the tube (a narrow neck in the section: the march no longer stops there as at a singular point), circular and elliptic, offsets ±0.05 and ±0.0497 (tangent at ±0.0496) ×3 scales | `test_gap2_torus_plane` (201 tests), `test_mesher_causes`::test_a_torus_cut_near_a_tangent_plane |
| S-REV-REV | coaxial cylinder / cone / sphere / torus pairs | circles from the meridian crossings (`coaxial_revolved_circles`) | ✅ ×3 scales (10 pairs, inclusion–exclusion) ❌ through a profile vertex (xfail) | `test_revolve::test_coaxial_pairs_obey_inclusion_exclusion` |


## Coplanar partial overlap (2026-11-26, `agent/coincident-partial`)

`tests/test_coincident_partial.py`: 27 pairs x union / a-b / b-a / intersection (inclusion-exclusion
volumes), planar pairs at 1e-6..1e6, curved at 1e-3..1e3, plus partial-sweep flush cuts and two
end-to-end parts.

| id | configuration | status |
|---|---|---|
| S-CP-L | L / T shape against a flush half-space or box (inner wall, outer wall, top, two walls) | ✅ all ops, 5 scales |
| S-CP-NOTCH | corner notch / slot flush with one or two faces | ✅ |
| S-CP-STEP | steps, stairs, chained unions, overhanging front | ✅ |
| S-CP-POCKET | block over a pocket rim, block flush in a pocket | ✅ |
| S-CP-TOUCH | slab touching an L along two walls (difference) | ✅ |
| S-CP-CURVED | disc / stadium / boss over a plate edge (aligned and stacked) | ✅ except below |
| S-CP-CURVED-C | disc whose centre is on the plate's wall (a-b, intersection) | ❌ open result (rim arc has no midpoint split) xfail |
| S-CP-CURVED-S | disc over the plate edge at 1e-3 (a-b, intersection) | ✅ (state 6: `disc-on-plate-edge-aligned-*-0.001` pass) |
| S-CP-SWEEP | tube / cone sweep (270°) cut flush with an end cap or through the axis | ✅ ×3 scales (volumes) |
| S-CP-SWEEP-SP | sphere / torus sweep cut by a plane through the axis | ❌ xfail (open result at the pole / span-boundary meridian) |


## Gap close-out (2026-11-26, `agent/gap-closeout`)

| id | configuration | status |
|---|---|---|
| S-CP-CURVED-C | a disc / boss whose centre is on the plate's wall (aligned, stacked, corner) | ✅ ×3 scales (a crossing exactly at an edge sample was missed) |
| S-CP-SWEEP | tube, cone, sphere, torus partial sweeps (0.5 pi .. 1.83 pi) cut by half-spaces `x>0 y>0 x<0 y<0` through the axis (`test_sweeps_cut_through_the_axis_at_other_angles`) | ✅ 64 of 64 (cone and sphere at 1.83 pi with `x<0`, two wedges that touch along the axis, pass since the R2 split, 2026-12-16) |
| S-REV-MESH | torus / frustum partial sweeps meshed at every angle | ✅ (`test_partial_sweep_volumes_do_not_depend_on_the_angle`; the rims' sample counts were unequal) |
| S-XF-ROT-SCALE | rotation then non-uniform scale of circles, cylinders, arc extrusions, revolves on boolean results (`test_rotate_then_stretch_a_boolean_result`, mirrored too) | ✅ (one cell at scale 1000 xfail: the mesher's loop check) |
