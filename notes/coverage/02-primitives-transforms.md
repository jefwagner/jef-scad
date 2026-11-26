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
| solid of revolution | — | `Revolution` (spec §3.7) | — | ⬜ not implemented |
| torus | — | spec §3.5 | — | ⬜ not implemented |
| font glyph / text | `font_glyph`, `font_text` | → paths → extrusion | quad, cubic | `test_font*.py` |

Not primitives but present: `union`, `intersection`, `difference`, `select_*`.

## Transforms × solids

Transform classes: translate, rotate, uniform scale, non-uniform scale, shear,
reflection. Python exposes `translate`, `rotate*`, `scale(sx,sy,sz)`.

| Solid | translate/rotate | uniform scale | non-uniform scale | shear | reflect |
|---|---|---|---|---|---|
| cuboid | ✅ `test_boolean_planar::test_cube_minus_rotated_box` | ✅ `test_primitives::test_rotation_and_uniform_scale` | ✅ (axis-aligned frame; stays a cuboid) | ❌ "sheared cuboid transform" | ❌ "reflected transforms" |
| extrusion / glyph | ✅ | ✅ | ❌ "non-uniform scale of an extrusion" | ❌ | ❌ |
| cylinder, cone, sphere | ✅ | ✅ | ❌ "non-uniform scale of a curved primitive" | ❌ | ❌ |
| pyramid / hull | ✅ `test_hull::test_hull_respects_node_transforms` | ✅ | ✅ (hull is re-hulled from transformed points) `test_probes::hull-nonuniform-scale` | ✅ `hull-rotate-then-scale` | ✅ `hull-reflected` |

Probes: `tests/test_non_uniform_scale.py` (2026-11-26): the extrusion and cylinder
cells are ❌ with the error texts above; sphere, cone and an oblique scale will get
named errors.

Consequence: **no elliptic cylinder, elliptic cone or ellipsoid can be built.**
Spec 3.6 intends elliptic cylinders to be `Extrusion` of an ellipse and the
elliptic cone/ellipsoid to need NURBS (Tier 3). Closing this means either
elliptical-arc segments (01) or a generalized quadric surface.

## Surface types that exist as code

`Surface` enum (`src/geom.rs`): `Plane`, `Extrusion`, `Cylinder`, `Cone`,
`Sphere`. Missing relative to the spec taxonomy: `Torus`, `Revolution`,
NURBS fallback, ellipsoid.
