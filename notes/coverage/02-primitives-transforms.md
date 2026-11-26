# 02 — Primitives, surfaces, transforms

## Primitives → surfaces and edges

| Primitive | Python | Surfaces | Edge types (3D) | Build test |
|---|---|---|---|---|
| cuboid | `cuboid(dx,dy,dz)` | 6 Plane | line | `test_primitives::test_cuboid_mesh` |
| extrusion | `extrude(path, h)` | 2 Plane caps + walls (`Extrusion`) | line, quad, cubic (cap rims and vertical lines) | `test_primitives::test_extruded_*`, `test_boolean_glyph` |
| pyramid | `pyramid(path, h)` | planes | line | ✅ `test_probes::pyramid-volume`, `pyramid-rotated`, `cube-minus-pyramid`, `pyramid-minus-offcenter-cube`; ❌ `pyramid-minus-cube` (symmetric cube: classification sample on boundary) |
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
| cuboid | ✅ `test_boolean_planar::test_cube_minus_rotated_box` | ✅ `test_primitives::test_rotation_and_uniform_scale` | ✅ (axis-aligned frame; stays a cuboid) | ❌ "sheared cuboid transform" | ❌ "reflected transforms" |
| extrusion / glyph | ✅ | ✅ | ✅ profile mapped by the 2x2 part (ellipse walls) `test_non_uniform_scale` | ❌ named "oblique" | ❌ named "reflect" |
| cylinder | ✅ | ✅ | ✅ elliptic extrusion (xy-uniform stays a cylinder) | ❌ | ❌ |
| cone, sphere | ✅ | ✅ | ❌ named errors ("cone", "sphere"); xy-uniform cone ✅ | ❌ | ❌ |
| pyramid / hull | ✅ `test_hull::test_hull_respects_node_transforms` | ✅ | ✅ (hull is re-hulled from transformed points) `test_probes::hull-nonuniform-scale` | ✅ `hull-rotate-then-scale` | ✅ `hull-reflected` |

Closed 2026-11-26 (`tests/test_non_uniform_scale.py`): extrusions and cylinders
scale non-uniformly through elliptical-arc profile segments; sphere (ellipsoid),
cone (elliptic cone), oblique and reflected maps give named errors. An elliptic cone
or ellipsoid still needs a new surface kind or NURBS.


## Revolve (probe 2026-11-26)

`js.revolve` done 2026-11-26 for lines and circular arcs; non-uniform scale of a revolved solid is a named error.


## Transforms of boolean and select results (2026-11-26, `agent/boolean-transform`)

`Context::transform_set` + the rule table in `geom.rs` (spec `geometry.md` §5);
`tests/test_boolean_transform.py`: 11 parts x 11 maps (translate, rotations, uniform scale,
non-uniform scales, rotation-then-scale, mirrors) against |det| x volume, the mapped bbox, the
part built in place, solid and face counts.

| map | planar parts | cylinder / extrusion / revolve parts | sphere left in the result | rotate then non-uniform |
|---|---|---|---|---|
| translate, rotate, uniform scale, mirror | ✅ | ✅ | ✅ | n/a |
| axis-aligned non-uniform scale | ✅ | ✅ (cylinder to elliptic wall, arcs to ellipses) | ❌ named "sphere" | n/a |
| rotation followed by a non-uniform scale | ✅ (planes: any affine) | ❌ named "shears ... oblique" (a circle's image needs a parameter shift) | ❌ named | ❌ |
| curved-curved intersection curve on an elliptic wall (Steinmetz stretched) | | ❌ named | | |

Primitives under a reflection: ✅ for cuboid, cylinder, sphere, cone, extrusion, revolve (the world
mirror applied to the primitive built at `R * xform`).
