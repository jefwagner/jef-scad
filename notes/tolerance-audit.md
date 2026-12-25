# Tolerance audit (scale robustness)

Status: Step 2 of the 2026-11-24 scale-robust-booleans run. Line numbers are
approximate (they drift); search for the constants.

## Headline finding

The unit-scale engraving failures in `notes/scale-sensitivity-booleans.md` were
**not** primarily a tolerance problem. The dominant cause was a units bug in
`boolean.rs::edge_face_intersections`: crossings were projected with the
*plane-frame* uv (`project_to_plane`, world units) and then classified against
`brep::face_uv_contours`, which are in the face's *natural* uv. For a
line-extrusion (planar ruled) tool wall the natural `u` is the normalized
segment parameter in `[0, 1]`, so a crossing of a workpiece edge with the wall
*plane*, far outside the wall, tested as "inside" whenever its world distance
along the wall was below 1. The workpiece's own edges were split with spurious
vertices, which broke the mesher. Results depended on the exact geometry and
scale (e.g. octahedron at s = 0.5, 1.0, 1.2, 1.5 failed on different faces;
s >= 2 happened to pass). Fixed by using `project_to_surface`.

How it was found: exact power-of-two scaling must give identical behaviour for
any purely relative tolerance. It did not (s = 1 failed, s = 2 passed), which
pointed at a mixed-units comparison rather than an epsilon.
`tests/test_scale_robust.py::test_untouched_octahedron_faces_gain_no_vertices`
pins it (fails with the bug at 2 of 4 scales).

## Changes made

| Where | Was | Now | Why |
|---|---|---|---|
| `boolean.rs` `edge_face_intersections` | plane-frame uv vs natural-uv contours | `project_to_surface` | units mismatch (above) |
| `tolerance.rs` | — | `MIN_SCALE = 1e-30` | single floor that only prevents a zero length scale |
| `.max(1.0)` length-scale floors in `boolean.rs` (scene scale, face bbox), `pis.rs`, `pip2d.rs`, `mesher.rs` (span, extrusion eps, uv scale, pcurve tol), `brep.rs` (edge endpoints, loop eps, pcurve consistency), `path.rs` (nesting diag, arc start), `refine.rs` | implicit "model is ~1 unit" | `MIN_SCALE`, or the magnitude of the coordinates involved | tolerances stayed absolute for models below 1 unit |
| `brep.rs` pcurve consistency | `1e-7 * r + 1e-12` absolute term | `1e-7 * r`, r includes coordinate magnitude | absolute term; message now reports face, t, error, tolerance |
| `boolean.rs` `pair_overlap_area(..) > 1e-9` (2 sites) | absolute area | `positive_overlap_area`: `1e-9 * (smaller face diagonal)^2` | area contact vs edge/point contact is a relative notion |
| `boolean.rs` `bbox_contains` margin `1e-9` | absolute | `1e-9 * diagonal` | |
| `boolean.rs` `face_loops_uv` point dedup `1e-9` | absolute | `1e-9 * face diagonal` | |
| `mesh.rs` triangle "zero area" `cross <= 1e-14` | absolute | `<= 1e-18 * longest_edge^2` | see note below |
| `python/jef_scad/dice.py` `_MIN_TOOL_OVERCUT = 1e-3` | absolute overcut | `1e-3 * depth` | 100% of a 1e-3-sized die, 0.001% of a 1e3 one; at 1e3 it caused a pcurve-consistency error exactly equal to the overcut |

Note on the `mesh.rs` check: a relative `1e-14` was tried first and failed
existing tests (`test_engrave_one_face_volume`, 1e4 labels). The old absolute
`1e-14` never fired on large models, so nearly-collinear **sliver triangles
(relative area ~1e-16) already exist in valid meshes at normal scale**. The
check is now strictly "genuinely zero area". Those slivers are a mesher quality
matter (see `notes/mesh-triangulation-slivers.md`), not changed here.

## Left as is, deliberately (dimensionless or already relative)

- `tolerance::Tolerance { eps_rel: 1e-10, abs_floor: 1e-12 }` and `dist()`:
  relative with a floor that is far below any physical length. Call sites were
  the problem, not the type.
- `snap = 1e-6 * scene_scale`, `bbox_overlap(.., 1e-9 * scene_scale)`,
  `1e-9 * edge_len` / `1e-9 * span` split dedup (parameter-space, relative).
- Cosine/dot thresholds against unit normals (`1e-12`, `1e-9 * la * lb`):
  dimensionless.
- `TANGENT_ANGLE_EPS`, `angular_deflection`: angles.
- `mesher.rs` linear deflection `bbox.diagonal() * 1e-3`: relative. (The
  absolute `1e-3` in `MeshParams::default()` is only used by Rust tests.)
- Periodic-u comparisons (`1e-9 * 2π`): angles.

## Still absolute or unit-assuming (open)

- `boolean.rs`: `(0.004 * scale).max(1e-4)` marching step (curved SSI path, two
  sites); `1e-12`/`1e-14`/`1e-15` degeneracy tests on uv-space areas and
  coefficients (`add_cut_segment`, ellipse/cone sections, region-area checks);
  `ts.dedup_by(.. <= 1e-12)`; `> 1e-12` polyline point dedup.
- `numeric.rs` (curved SSI marching): `scale = p.length().max(1.0)` in about
  seven places. Relative to coordinate magnitude, but floored at 1.
- `geom.rs` / `raycast.rs`: polynomial-root normalizations floored at 1.0.
- `quality.rs:151`, `linalg.rs`: relative with a `1.0` floor.
- Anisotropic natural-uv tolerances: extrusion faces have `u` in `[0, 1]` and
  `v` in model units, but `pip2d`/`brep` use one isotropic eps from the uv
  bounding-box diagonal. This is the likely cause of the remaining failure
  below.

These were left because they sit on the curved-SSI path (track 4's other half)
and the planar/engraving matrix does not reach them. Changing them without
curved-boundary tests risks regressions.

## Practical scale range after this run

Octahedron with 8 square engravings / 8 glyph labels, validated watertight and
volume-scaling as `s^3`:

| s | squares | labels |
|---|---|---|
| 1e-10 .. 1e10 | ok (13 points tested) | 1e-8 .. 1e8 ok (8 points tested; 1e-10 also ok) |

(History: before the `compile-cache` run squares failed at 1e5 and <= 1e-7 with
a silent uncut result at 1e-8; the `anisotropic-uv` run closed the whole range:
per-axis uv tolerances in `pip2d::classify_sampled`, brep winding, mesher and
`points_of`, plus a height-relative slack in the `raycast.rs` extrusion hit.)

Update (`compile-cache` run): the 1e-8 case returned the uncut solid because the
tool solid itself was junk: a 3e-9-wide extrusion could not be meshed (absolute
`1e-16` uv-area floor in `mesher.rs::ear_clip`), and several region/point
thresholds in `boolean.rs` (`1e-15` uv area in `split_face_candidates` and
`component_volume`, `1e-12` duplicate-point distance in `points_of`) were
absolute. They now scale down for loops smaller than one uv unit
(`uv_area_eps`), which moved the working range from 1e-6 to 1e-7. Below that
the boolean still fails (two attempts used; stall rule), but a difference whose
tool has a vertex strictly inside the minuend can no longer return the uncut
solid silently (`ensure_not_silent_noop`).

## Curved-surface scale sweep (anisotropic-uv run, Steps 4-5)

`tests/test_scale_curved.py`: six curved configurations that pass at unit scale in
`test_curved.py` / `test_tier2.py` (cube minus cylinder flush / interior,
cylinder cut in two, Steinmetz bicylinder, truncated Steinmetz, sphere lens),
every length multiplied by `s`, at 1e-6 .. 1e6.

**Step 4 (before any kernel change), 1e-4 .. 1e4:** plane/cylinder cases all ok;
Steinmetz failed at 1e-4..1e-2 (mesh empty / sample on boundary) and 1e3..1e4
(pcurve inconsistent); truncated Steinmetz failed at 1e-4..1e-2 (volume 1.1% off)
and 1e2..1e4; sphere lens failed at 1e-3, 1e-2 (triangulate).

**Step 5 fixes (every one was a units/absolute-threshold bug, not an epsilon):**

| Where | Bug | Fix |
|---|---|---|
| `numeric.rs::march_branch`, `march_to_singular`: `singular_stop`, `adapt_threshold`, `singular_tol` | compared the **dimensionless** `|n_a x n_b|` with `1e-6 * length_scale` etc.; singular crossings were undetectable for small models and "near singular" always for large ones | dimensionless constants (`1e-6`, `0.05`, `0.01`) |
| `numeric.rs` `p.length().max(1.0)` (7 places), steps `(0.01*scale).max(1e-4)` | length scale floored at 1 (a model 1e-3 across was marched with 10x-radius steps) | new `feature_scale(a, b, p)` = max(\|p\|, surface radii / height / cone slant), floor `MIN_SCALE`; no step floor |
| `boolean.rs` two marching sites `diagonal().max(1.0)`, `(0.004*scale).max(1e-4)` | same | `MIN_SCALE`, no step floor |
| `boolean.rs` radius / span / uv-extent floors `.max(1.0)` (8 sites) | unit-assuming | `MIN_SCALE` |
| `geom.rs::roots_quadratic` | normalised a, b, c (units 1, L, L²) by one `max(..).max(1.0)` scale: a genuine quadratic became linear once c reached 1e14 (models ~1e6 across), and the disc tolerance had an absolute floor below 1 | normalise by the invariant combinations `b²`, `4ac`; no floors; root dedupe relative to root size |
| `boolean.rs::find_numeric_seeds` | `snap` and seed-dedupe distances taken from the **uv extents** (u is an angle): `1e-6 * 2*pi` exceeds a 1e-6-radius model, so all but one seed were dropped | 3D face-pair diagonal |
| `geom.rs::NumericPcurve2::eval` | applied the angular seam logic (`u > 2*pi - 1e-6 -> u -= 2*pi`) to **plane** pcurves, where `u` is a length: any x above 6.28 was moved 2*pi away from its 3D curve | planes return the projected uv untouched |
| `boolean.rs::numeric_u_shift` | returned `TAU` for any face whose `u > pi/2`, including planes | only for cylinder / cone / sphere |

**After:** all cells at 1e-6 .. 1e6 pass except one: truncated Steinmetz at 1e-6
(`open result` at the singular crossing in the plane/cylinder cut stage, works at
1e-4; stays `xfail`, not investigated further). Steinmetz itself works to 1e-8.

Still absolute (not reached by any sweep case): `geom.rs` polynomial
normalisations `.max(1.0)` (`solve_quadratic/cubic`), `raycast.rs` cone/cylinder
quadratics (`1e-14 * aa.max(1.0)`), `linalg.rs`, `quality.rs`, and
`geom.rs` finite-difference steps `1e-6 * (t1 - t0).max(1.0)`.

## Plane-curved SSI run (2026-11-25): more mixed-unit bugs

Found by the scaled matrix (`tests/test_plane_curved.py`); each fixed, none an epsilon:

| Where | Bug | Fix |
|---|---|---|
| `mesher.rs` `delaunayize_face_uv` on trimmed cylinder/cone faces | circle test in raw uv, an anisotropic chart (`u` rad, `v` length): at 1e3 skinny triangles, 55 000 triangles, 57 s | legalise in `(radius * u, v)` (`LegalizeOptions::uv_u_scale`) |
| `mesher.rs::uv_is_parameter_singularity` (cone) | `du <= 0.15 * dv`: a length compared with the absolute 0.15, so every small cone was "singular everywhere" (38 000 triangles at 1e-3) | relative to the model size |
| `mesher.rs::unwrap_loop_u` | a half-period jump at a pole was resolved by `round` to +2*pi | half-period jumps are pole traversals: left alone |
| `mesher.rs` `loop_points` / `dedupe_loop` | two uv images of one pole vertex treated as duplicates | distinct unless the uv also coincides |
| `boolean.rs::find_numeric_seeds` | the sample grid lined up with the domain's round fractions; a section exactly on a grid row was skipped as "touching" | offset grid |
| `boolean.rs::clip_line_to_faces`, `clip_ellipse_to_faces` | endpoint at the outer edge of the tolerance band, up to 1e-9 of the face size off the boundary | middle of the band |
| `geom.rs` `Arc3::closest_point`, `boolean.rs::split_edges` | a backwards sweep (`t1 < t0`) was treated as empty | direction-aware |
| `geom.rs::SsiPcurve2::eval` | `u` projected into [0, 2*pi): an arc ending on a seam of a face spanning [pi, 2*pi] ended at 0 | continuous along the arc |
| `boolean.rs::add_cut_segment` | reused any edge joining the same two vertices (a rim arc for a chord) | midpoint must match |

## Arc-extrusion run (2026-11-25)

| Where | Bug | Fix |
|---|---|---|
| `geom.rs::angle_in_range` (arc bbox) | assumed `0 <= t0 <= t1`: a backward or negative sweep lost its extremes, so the bottom cap of any ring/hole extrusion had a too-small bbox and was culled from every pair | modular, direction-free |
| `brep.rs::face_uv_contours` | 16 samples per pcurve: a half circle's polygon moved the rim by 0.5% of the radius, wrong inside/outside for rays near a hole | 64 samples for arc/ssi/numeric pcurves |
| `brep.rs` edge-endpoint check | `eps_rel` (1e-10) vs the middle of a 1e-9 tolerance band | 10 `eps_rel` |
| `path.rs::close` / `point_in_contour_approx` | a closing line of a few ulps after `sin 2π`; nesting ray test without the closing edge | skip within `Tolerance`; closing edge in the test |
| `boolean.rs::split_edges` | reused any edge with the same two vertices for a straight piece | must be a line |

## Coincident-faces run (2026-11-25)

| Where | Bug | Fix |
|---|---|---|
| `geom.rs::roots_quadratic` | `4ac <= 1e-14 b^2` was read as "a is negligible" and the far root dropped; but a ray starting *on* a surface has c = 0 and a finite far root: wrong inside/outside for points on an extended cylinder | always the stable two-root form |
| `boolean.rs` edge-face splits | no vertex snapping unless a straight coplanar group existed: a seam crossing the other operand's rim made a second vertex | always `snap` |
| `raycast.rs::face_contains_uv` | curved outline = polygon (chords inside the curve by the sagitta): a ray through the rim hit one face and missed the adjacent one | 256 samples and a band of 1e-4 for curved outlines (retry on the double hit) |
| `brep.rs::face_uv_contours` | 16 samples per pcurve | 64 for curved pcurves |
| sample choice | a region's centre can lie on the other boundary (tangent contact) | ranked fallback samples |

## Curved-curved run (2026-11-25)

| Where | Bug | Fix |
|---|---|---|
| `boolean.rs::project_to_face_boundary`, `split_face_boundary_at_many` | distance to the *whole* curve of an edge, clamped to its range afterwards: an endpoint was moved to a neighbouring piece's end | clamp first, measure to the piece |
| `boolean.rs::clip_ellipse_to_faces` | crossing taken on a polygon of the face (sagitta, and tens of times more at a pole) | exact crossing with the boundary edge / sphere boundary planes |
| `boolean.rs::sample_region` | clearance in raw uv: an angle and a length mixed (cone cells failed at 1e3) | distances in the unit-scaled uv box |
| `mesher.rs::ear_clip` | no preference against ears that are flat in 3D at a pole, or chords across a sphere | flat ears last; on spheres chords longer than 0.6 of the polygon diameter last |
| `geom.rs::SsiPcurve2` | `u` at a pole undefined; end tangent by a difference that crossed the pole | `u` from the arrival direction; tangent taken inside the curve |

Not a scale bug but worth remembering: `Dcel::add_edge_with_tangents` takes `dir_b` as
the ray *leaving* `b`; `split_face_candidates` passes the forward tangent (arriving).
Corrected only at pole nodes: correcting it everywhere breaks two tests.

Still absolute: `mesher.rs::validate_domain_loops` zero-length test `1e-12`
(`d-hole-at-edge` at 1e-3).

Still open: the apex of a cone is one DCEL node but a segment in the uv chart
(plane-through-apex cuts at 1e3), and the symmetric configurations where a section
passes through several seam/equator crossings at once.

## R3 tangency run (2026-12-17): tangent sections

No global tolerance changed. Local thresholds of the tangent tests:

| Where | Threshold | Derived from |
|---|---|---|
| `boolean.rs` `TANGENT_REL` (plane ∥ cylinder axis, plane ∥ elliptical wall, parallel cylinders) | a gap within `1e-9` of the radius (the larger radius; the ellipse's larger semi-axis) | the same relative test that used to return "tangent: no cut" (`r - |d| <= 1e-9 r`, `(|dd| - r) <= 1e-9 scale`, `1e-9 max(r1, r2)` for parallel cylinders); dimensionless, so scale-invariant |
| `boolean.rs` `attach_boundary_edges_on_conic` | an edge lies on the section circle when 5 samples are within the vertex snap | the snap (`VERTEX_SNAP_REL` of the scene), unchanged |
| `dcel.rs` `TANGENT_TIE` | rays leaving a node within `1e-9` rad are tangent there and ordered by bend | an angle (dimensionless); tangents come from exact `dt`, so tangent curves tie to roundoff (~1e-16) and transversal ones differ by far more |
| `boolean.rs` bend probe | the chord to the point `1e-3` of the edge's parameter range along it | relative to the edge; the bend `d × c / |c|²` is about half the curvature, independent of the step to first order |
| `boolean.rs` `split_cuts_at_cut_ends` | an end vertex splits another cut when it is within the vertex snap of it and more than `1e-6` of its parameter span from its ends | the snap (unchanged) and the cut's own span |
| `numeric.rs` `APEX_ON_SURFACE_REL` | a cone's apex is on the other surface when within `1e-9` of the march's length scale (`feature_scale`) | relative, like `TANGENT_REL`; the march ends at the apex within 1.5 steps (3 when correction fails), the march's own step |
| `boolean.rs` `PARALLEL_DOT` | a plane is parallel to a cylinder's axis when `|n · axis| <= 1e-12` | dimensionless (two unit vectors); replaces `1e-12 × radius`, which wasn't, at five sites (the old value at unit radius) |
| `mesher.rs` `segments_conflict` | segments whose bounding boxes are disjoint never conflict | exact comparison, no tolerance |

## Gap 1 run (2026-12-17): curved extrusion walls

No global tolerance changed. Local thresholds added:

| Where | Threshold | Derived from |
|---|---|---|
| `geom.rs` `Profile2::closest_unbounded` | an ellipse sampled at 32 points over its middle ± π, a Bézier at 48 over [-1, 2], then up to 40 Newton steps clamped to the bracket | parameter counts (dimensionless); Newton converges to roundoff, so the distance is exact for the marcher |
| `mesher.rs` `edge_split_metrics` (extrusion walls) | a projected midpoint within `1e-3` of the edge's `u` span from either end falls back to the uv midpoint | relative to the edge's own span |
| `boolean.rs` `clip_ruling_to_faces` | an end moves at most `0.05` of the ruling's clipped length | relative to the ruling; reach as in `refine_curve_to_boundary` (2e-3 of the scale, or a Bézier chord's sag) |
| `boolean.rs` `find_numeric_seeds` | a boundary seed retries at `0.25` and `0.0625` of the march step | fractions of the existing step (dimensionless) |
| `boolean.rs` `numeric_branch_cuts` end snap | an end moves to the crossing on its nearest boundary edge when more than `1e-9` of the scale and at most one march step from it | the scale's roundoff and the march step (both existing); reach as in `refine_curve_to_boundary` |

## Gap 2 run (2026-12-17): a torus against a tilted plane

No global tolerance changed. Local thresholds added, all dimensionless or relative to
a size:

| Where | Threshold | Derived from |
|---|---|---|
| `boolean.rs` `cull_bbox` (torus faces) | a 33 × 33 grid of the face's uv rectangle, padded by its largest spacing | a sample count (dimensionless) and the grid's own spacing (relative); replaces `torus_face_near_box`'s 65 × 65 grid, which only decided whether to raise the gap-2 error |
| `mesher.rs` trimmed torus face legalization | the uv chart's `u` scaled by `R / r` | a ratio of the torus's radii (dimensionless). It was `R`, a length against `v` in radians: the chart's aspect grew with the model's size, and at 1e3 refinement of a trimmed torus face didn't converge in 20 passes (28 s, a wrong mesh) |
| `mesher.rs` `edge_split_metrics` (torus) | a chord midpoint within `0.5 r` of the core circle uses the uv midpoint; `v` unwrapped strictly beyond π | relative to the tube radius; π as for `u` |
| `mesher.rs` `sample_curve` (numeric edges) | at least 4 segments | a count (dimensionless) |
| `mesher.rs` `ear_clip_avoiding_used` | up to 64 starting vertices | a count (dimensionless) |
| `boolean.rs` `add_numeric_closed_cut` | a closed curve whose ends snap to one vertex is contact | the vertex snap (unchanged); it was an error |

### Grid mesh check run (2026-12-18, `agent/2026-12-18-grid-mesh-check`)

No global tolerance changed.

| Where | Threshold | Derived from |
|---|---|---|
| `mesher.rs` `sample_curve` | the chord deviation also measured at the quarter points, as a distance to the chord | `linear_deflection` (unchanged); quarter points are fractions of the parameter span (dimensionless) |
| `boolean.rs` `insert_touch_vertices` (one loop touching itself) | the existing `LOOP_TOUCH_REL` (1e-9 of the face's size); the pair's edges share no vertex | unchanged, relative |
| `boolean.rs` `drop_slit_loops` | an inner loop whose every edge it runs once each way | exact (topological, no tolerance) |
| `mesher.rs` `ear_clip` spikes | a vertex whose neighbours are one mesh vertex, or two copies of one side by side | exact (mesh ids, no tolerance) |

## Gap-4 run 1 (2026-12-18): the rational NURBS surface

| Constant | Where | Kind | Why |
|---|---|---|---|
| `1e-12 · |q|` (pole test) | `NurbsSurface::project_uv` | dimensionless (relative to the source-frame radius) | the sphere's own pole test, in the source frame: `u = 0` when the point is within 1e-12 of the axis relative to its distance from the centre |
| `1e-30 · q²` | `nurbs::sym3_eigenvalues` | dimensionless (relative to the matrix's trace) | a diagonal Gram matrix (an axis-aligned frame) takes the diagonal directly |
| `1e-32 · Σ a_ii²` | `nurbs::sym3_eigen` (Jacobi) | dimensionless (off-diagonal mass relative to the diagonal's) | stop when the off-diagonal part is below rounding; at most 64 sweeps |
| `1e-9` | `boolean::periodic_u` | dimensionless (radians) | an extrusion's ellipse profile spans a whole turn when `|t1 − t0| − 2π` is within 1e-9 |
| `1e-12 · max(size, r1)` | `revolve::axis_rectangle` | relative to the profile's size | a profile vertex is a corner of its bounding rectangle; `r0` within 1e-12 of `r1` of the axis is on it |
| `1e-9 · r²` (`r` = `NurbsSurface::scale`) | `boolean::same_quadric`, ellipsoid × ellipsoid | relative to the size squared | the forms `L Lᵀ` agree entrywise; the centres within `10 · snap`, as for spheres |

## STEP pcurves (2026-12-18, run `agent/2026-12-18-step-pcurves`)

No global tolerance changes. A fitted pcurve is held to the existing fit tolerance `F`
(half of 1e-9 of the diagonal) and every pcurve to half the declared uncertainty `U / 2`
(`U` the vertex snap); more than `curvefit::MAX_CONTROL_POINTS` (1000) is a named error.
New constants:

| Constant | Where | Kind | Why |
|---|---|---|---|
| 9 points, 33 samples | `step_pcurve::INITIAL_POINTS`, `EXACT_SAMPLES` | counts | the fit starts as the 3D fit does; an exact pcurve is checked at 33 points of its range (the fit's spans at `curvefit::SAMPLES_PER_SPAN`, 16) |
| `1e-12 · a·b`, `1e-12 · a` | `step_pcurve::conic` | dimensionless (relative to the semi-axes) | conjugate semi-diameters are perpendicular, and a conic is a circle, to rounding |
| `1 + 1e-12` | `step::major_first`, `step_pcurve::conic` | dimensionless | an ellipse whose second semi-axis is longer than its first by more than rounding is written major-first (a quarter turn) |
| `1e-9 · max(range, 1)` | `StepGeom::in_domain` | dimensionless (parameter units: radians, knots) | a pcurve point is inside a non-periodic parameter range (a sphere's latitude, a B-spline's knots) |
| `2π (1 − 1e-12)` | `step::Writer::surface_curve` | dimensionless (radians) | a closed curve's range starting a rounding below a whole turn starts at 0, where a reader finds the vertex |

## Mesher causes (2026-12-18, run `agent/2026-12-18-mesher-causes`)

No global tolerance changes. New or changed constants:

| Constant | Where | Kind | Why |
|---|---|---|---|
| `1e-7 · diag` (face's 3D bounding-box diagonal) | `mesher::validate_face_pcurves`, the same-point test | relative to the face's 3D size | was `1e-7 · max|uv|`, a uv size compared with a 3D distance: at a sphere's pole under a 1e3 scale the projection's 1.5e-8 rad of `v` is 7.5e-6 in 3D, and `sphere:ex-cubic:a-b:cross:rotate` failed at that scale only (item (c)) |
| `singular_stop` (1e-6, unchanged), 48 golden-section steps | `numeric::march_branch`, `min_cross_over_step` | dimensionless (`|n_a × n_b|` of unit normals; a fraction 0.618^48 < 1e-10 of the step) | where the normals' cross product grows over a step taken while approaching a low one, its least value over the step decides: at or below `singular_stop` a singular crossing was jumped (halve, as before), above it the section turns sharply but regularly (a torus cut near a tangent plane: item (d)) and the step stands |
| `2π (1 − 1e-12)` | `path::PathData::with_full_turns_split` | dimensionless (radians) | an arc or elliptical arc whose sweep is a whole turn to rounding is built as two half turns for a boolean's operand, so no operand face wraps its own seam (item (e)) |
| `1e-9 · diag²`, `1e-12 · extent` | `py::faces` band test, `py::face_center_uv` | relative (to the face's 3D diagonal squared; to its uv bounding box's area) | an outer loop enclosing less than 1e-9 of the diagonal squared in 3D is a band (a wall swept from one closed segment), described from the surface at its uv centroid, or at its pcurves' mean where the uv area is below 1e-12 of the box (item (f)) |

## G-6 flush faces (2026-12-19, run `agent/2026-12-19-g6-flush-faces`)

No global tolerance changes. New constants:

| Constant | Where | Kind | Why |
|---|---|---|---|
| `snap` (`VERTEX_SNAP_REL` · scene, unchanged), `10 · snap` | `boolean::coplanar_edge_crossings` (`planes_coincident`, unchanged), `edge_pair_crossings` | relative to the scene | two faces are coplanar, an edge lies in their plane (5 samples), an endpoint of one edge lies on another, a crossing is an edge's own end: the existing vertex snap, so a split lands on the vertex the other paths snap to |
| `1e-9 · size` (the two edges' larger bounding-box diagonal) | `boolean::edge_pair_crossings` | relative to the edges' size | a Gauss–Newton crossing of two in-plane edges is kept when its two points meet this closely (the curves are exact; a miss means no crossing there) |
| `1e-9 · span` | `boolean::edge_pair_crossings` | dimensionless (of the edge's parameter span) | a crossing inside an edge, as `split_edges` keeps one |
| 64 chords, 7 interior samples (2 on the other edge) | `boolean::edge_pair_crossings` | counts | the polyline seeds for crossings; two edges on one carrier overlap along a range and are split only at endpoints |
| `1e-4` (sine of the angle between the tangents) | `boolean::edge_pair_crossings` | dimensionless | a contact of two in-plane edges is a crossing only above it; a tangent contact (an inscribed circle) is left to `insert_touch_vertices` |
| `snap`, 9 samples | `boolean::plane_extrusion_cuts`, the rim test | relative to the scene | a plane holds a wall's rim when 9 profile samples lie at height 0 or the wall's height within the vertex snap (cause 2) |
| `10 · snap`, `1e-9` (of a unit direction) | `boolean::same_bezier_wall` | relative to the scene; dimensionless | two Bézier walls are one surface: parallel directions and control points within ten vertex snaps once moved onto one plane, as `same_conic_wall` |
| `1e-9 · size` (the rim's bounding-box diagonal), 7 samples | `boolean::bezier_trace_on_surface` | relative to the rim's size | the straight uv trace of a Bézier rim on a wall of the same Bézier is exact |
