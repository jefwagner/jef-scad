# 02 — Primitives, surfaces, transforms

## Primitives → surfaces and edges

| Primitive | Python | Surfaces | Edge types (3D) | Build test |
|---|---|---|---|---|
| cuboid | `cuboid(dx,dy,dz)` | 6 Plane | line | `test_primitives::test_cuboid_mesh` |
| extrusion | `extrude(path, h)` | 2 Plane caps + walls (`Extrusion`) | line, quad, cubic (cap rims and vertical lines) | `test_primitives::test_extruded_*`, `test_boolean_glyph` |
| pyramid | `pyramid(path, h)` | planes | line | ✅ `test_probes::pyramid-volume`, `pyramid-rotated`, `cube-minus-pyramid`, `pyramid-minus-offcenter-cube`; ✅ `pyramid-minus-cube` (state 6) |
| convex hull | `convex_hull(points)` | planes | line | `test_hull.py` |
| cylinder | `cylinder(r, h)` | Cylinder (2 half-faces), 2 Plane caps | arc (rims, 2 half arcs each), line (seam) | `test_curved::test_cylinder_volume` |
| cone | `cone(r, h)` | Cone (2 half-faces), 1 Plane cap; apex point | arc, line (seam), apex vertex | `test_curved::test_cone_volume` |
| sphere | `sphere(r)` | Sphere as 4 faces (u-halves × hemispheres) | arc (equator, meridian halves), poles degenerate | `test_curved::test_sphere_volume`, `test_tier2::test_sphere_volume_exact_radius` |
| solid of revolution | `revolve(path, angle)` | Cylinder / Plane / Cone / Sphere / Torus per profile segment, full or partial sweep | arc (rims, seams, caps), line | `test_revolve` |
| torus | `revolve` of an off-axis circle | Torus (4 faces for a full ring of two arcs) | arc | `test_revolve::test_revolve[torus*]` |
| font glyph / text | `font_glyph`, `font_text` | → paths → extrusion | quad, cubic | `test_font*.py` |

Not primitives but present: `union`, `intersection`, `difference`, `select_*`.

## Transforms × solids

Transform classes: translate, rotate, uniform scale, non-uniform scale, shear,
reflection. Python exposes `translate`, `rotate*`, `scale(sx,sy,sz)`.

| Solid | translate/rotate | uniform scale | non-uniform scale | shear | reflect |
|---|---|---|---|---|---|
| cuboid | ✅ `test_boolean_planar::test_cube_minus_rotated_box` | ✅ `test_primitives::test_rotation_and_uniform_scale` | ✅ (axis-aligned frame; stays a cuboid) | ❌ "sheared cuboid transform" | ✅ (state 6); booleans of mirrored primitives sharing faces fail (`backlog.md`) |
| extrusion / glyph | ✅ | ✅ | ✅ profile mapped by the 2x2 part (ellipse walls) `test_non_uniform_scale` | ❌ named "oblique" | ✅ (state 6) |
| cylinder | ✅ | ✅ | ✅ elliptic extrusion (xy-uniform stays a cylinder) | ❌ | ✅ (state 6) |
| cone, sphere | ✅ | ✅ | sphere ✅ an ellipsoid, any affine map (gap 4 run 1, 2026-12-18, `test_gap4_ellipsoid`); cone ✅ an elliptic cone, any affine map (gap 4 run 2, 2026-12-18, `test_gap4_cone_torus`); xy-uniform cone stays a cone | ✅ both | ❌ |
| torus (ring) | ✅ | ✅ | ✅ an elliptic torus, any affine map (gap 4 run 2, 2026-12-18, `test_gap4_cone_torus`); horn and spindle ❌ named | ✅ | ❌ |
| pyramid / hull | ✅ `test_hull::test_hull_respects_node_transforms` | ✅ | ✅ (hull is re-hulled from transformed points) `test_probes::hull-nonuniform-scale` | ✅ `hull-rotate-then-scale` | ✅ `hull-reflected` |

Closed 2026-11-26 (`tests/test_non_uniform_scale.py`): extrusions and cylinders
scale non-uniformly through elliptical-arc profile segments; sphere (ellipsoid),
cone (elliptic cone) and oblique maps give named errors; reflections work (state 6). An elliptic cone
or ellipsoid still needs a new surface kind or NURBS.

2026-12-18 (gap 4 run 1, `tests/test_gap4_ellipsoid.py`): the ellipsoid is the
rational NURBS surface (`spec/geometry.md` §3.8), for an axis-aligned scale, a
rotation then a scale, a shear and a mirror, alone and against an unscaled box
and prism (3 ops, 3 scales, OCP read-back, mesh, closed-form volume). The
elliptic cone and torus waited on run 2.

2026-12-18 (gap 4 run 2, `tests/test_gap4_cone_torus.py`): the elliptic cone and
the elliptic torus are two more sources of the same surface kind, under the
scale, rotate-then-scale and shear maps at three scales: alone, the cone against
an unscaled box and prism and cut by an apex, parabola and hyperbola plane, the
torus against an unscaled box and cut by three planes, and affinely coaxial pairs
(the torus with a cylinder, a cone, a sphere, a torus and a contact), each with
solid count, OCP read-back, `mesh()` and a closed-form volume.


## Revolve (probe 2026-11-26)

`js.revolve` done 2026-11-26 for lines and circular arcs; non-uniform scale of a revolved solid is a named error. Since 2026-12-18 (gap 4 run 1) the b-rep is mapped face by face: a sphere face is an ellipsoid, a tube or puck (a revolved rectangle along and across the axis) is built as the extrusion of an annulus or disc (elliptic walls, plane caps; ✅ vs a box at 3 scales); a cone or torus face (`rv-angled`, `rv-arc-off`) is an elliptic cone or torus since run 2 (2026-12-18); quadratic and cubic revolves stay a named error (gap 3).


## Transforms of boolean and select results (2026-11-26, `agent/boolean-transform`)

`Context::transform_set` + the rule table in `geom.rs` (spec `geometry.md` §5);
`tests/test_boolean_transform.py`: 11 parts x 11 maps (translate, rotations, uniform scale,
non-uniform scales, rotation-then-scale, mirrors) against |det| x volume, the mapped bbox, the
part built in place, solid and face counts.

| map | planar parts | cylinder / extrusion / revolve parts | sphere left in the result | rotate then non-uniform |
|---|---|---|---|---|
| translate, rotate, uniform scale, mirror | ✅ mapping a result (state 6: *building* coincident unions in a rotated or mirrored frame fails, and a sphere minus a box panics: `backlog.md`) | ✅ | ✅ | n/a |
| axis-aligned non-uniform scale | ✅ | ✅ (cylinder to elliptic wall, arcs to ellipses) | ✅ an ellipsoid (2026-12-18; was ❌ named "sphere") | n/a |
| rotation followed by a non-uniform scale | ✅ (planes: any affine) | ✅ for an in-plane rotation (`test_rotate_then_stretch_a_boolean_result`); ❌ named "oblique" for a tilt then an off-axis scale (state 6) | ❌ named | ❌ |
| curved-curved intersection curve on an elliptic wall (Steinmetz stretched) | | ❌ named | | |

Primitives under a reflection: ✅ for cuboid, cylinder, sphere, cone, extrusion, revolve (the world
mirror applied to the primitive built at `R * xform`).
