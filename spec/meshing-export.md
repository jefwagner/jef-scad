# Meshing and export

Meshing is the only place analytic surfaces become facets. Mesh smoothness is a
mesh-time parameter; the b-rep never stores a tessellation.

## 1. Mesh data model

The internal mesh is a DCEL/half-edge structure so adjacency and refinement are
first-class:

```rust
pub struct Mesh {
    vertices: Vec<MeshVertex>,   // position, optional uv, optional normal
    half_edges: Vec<HalfEdge>,   // origin, twin, next, prev, face, edge
    edges: Vec<MeshEdge>,        // one per undirected edge, feature/locked flags
    faces: Vec<MeshFace>,        // one per triangle, one half-edge
}
```

The indexed triangle form is **output-only** and is never stored as the mesh:

```rust
pub struct IndexedMesh {
    pub vertices: Vec<Point3>,
    pub triangles: Vec<[u32; 3]>,     // CCW when viewed from outside
    pub normals: Option<Vec<Point3>>, // per-vertex, optional
    pub uvs: Option<Vec<[f64; 2]>>,   // per-vertex, optional
}
```

`Mesh::to_indexed()` produces the output form for STL/OBJ export, Python
accessors, and viewer payloads. `read_stl` / `read_obj` parse a temporary indexed
form and immediately call `Mesh::from_indexed()`; the triangle list is not
retained.

### Invariants (MUST)

1. Each triangle face has exactly three half-edges, forming a `next` cycle.
2. Every half-edge has exactly one `twin`; `twin.twin == self`.
3. Every undirected edge has exactly two half-edges (manifold).
4. The mesh is watertight: no boundary half-edge, every edge has two incident
   triangles.
5. Triangle winding is CCW viewed from outside the solid.
6. No zero-area triangles (`area > eps_rel * ref_scale²`).
7. Shared b-rep edges use the **same** mesh vertex IDs on both adjacent faces.

`Mesh::validate()` checks the DCEL invariants and `validate_closed()` additionally
requires a watertight solid. The independent `is_watertight()` / `is_manifold()`
helpers rebuild incidence from `to_indexed()` so they can catch a DCEL bug rather
than trusting the structure they are validating.

## 2. Parameters

```rust
pub struct MeshParams {
    pub linear_deflection: f64,   // max chord deviation, model units
    pub angular_deflection: f64,  // max angle between adjacent facet normals, radians
}
```

Defaults: `linear_deflection = bbox_diagonal * 1e-3`,
`angular_deflection = π/12 rad` (≈15°). The dice example uses explicit values
(e.g. 0.05 mm linear, π/12 rad angular) so output is printable.

Deflection is a **mesh-time** parameter. Changing it never changes the b-rep and
never recompiles the CSG tree.

## 3. Boundary sampling (watertightness first)

Shared b-rep edges MUST be sampled once and reused by both adjacent faces. Do this
**before** triangulating any face:

1. For each `Edge`, compute a parameter list `ts`:
   - start with `t0` and `t1`;
   - subdivide recursively until, for every consecutive pair, the chord deviates
     from the exact curve by <= `linear_deflection` and the tangent angle change
     is <= `angular_deflection`. The chord's deviation is the larger of the
     curve's midpoint's distance from the chord's midpoint and its quarter
     points' distances from the chord: an S-shaped piece (a cubic with an
     inflection) can have its midpoint on the chord and parallel end tangents,
     while its quarter points stand off it (G-8, 2026-12-18: a wavy cubic cap's
     sides were sampled as chords).
   - use the curve’s exact `eval` and `dt`; for `SsiCurve3` use its `eval`.
   - a numeric section edge (`Curve3::Numeric`) gets at least four segments: one
     nearly straight in 3D can still bound a thin region of a curved face, whose
     uv loop collapses onto its other edge with the two ends alone (gap 2: a
     plane cutting a groove's lip next to its corner circle).
   - of several edges with the same two vertices that are sampled at their ends alone (a line
     and a nearly straight arc, or two lines where a cavity touches a wall), all but one get
     a midpoint: each needs a mesh edge of its own (2026-12-24).
2. Create one mesh vertex per `(EdgeId, t)` sample. Store
   `edge_samples: HashMap<EdgeId, Vec<(f64, u32)>>`.
3. For each face, its boundary loops are assembled from these shared vertices in
   loop order. A vertex that belongs to two edges (a b-rep vertex) is one ID.

A **degenerate edge** — a pole, stored as a constant 3D curve with a full-`u`
pcurve (`geometry.md` §3.4) — contributes exactly one mesh vertex, and that
vertex is used on both sides of the loop. Collapse its samples before
assembling the loop so the pole becomes a single vertex with a triangle fan;
never emit a duplicate pole vertex, and never emit a zero-area triangle.

This cache is the reason adjacent faces cannot crack apart. Never weld mesh
vertices by coordinate after the fact; identity comes from the shared sample.

## 4. Face triangulation

All triangulation happens in the face’s uv domain, then vertices are lifted with
`surface.eval(u,v)`. For an `AntiAligned` face, reverse the triangle winding after
lifting.

### 4.1 Planar faces

A planar face is triangulated from its boundary loops:

1. Project all loop samples to `(u,v)`; outer CCW, holes CW.
2. If there are holes, bridge each hole to the outer loop with a non-crossing
   cut: choose the hole’s rightmost vertex, cast a ray to the outer loop, pick the
   closest visible vertex, and duplicate the bridge endpoints to make one simple
   polygon. Process holes in decreasing rightmost-x order. A bridge that would run
   along a mesh segment another face owns (a b-rep edge's sample segment, or a
   diagonal of a face meshed before) goes through a Steiner vertex at its uv
   midpoint instead, a point of the surface there: the segment would otherwise
   take a third triangle. Two piercing points of a straight edge, one on the outer
   loop and one on a hole, made that bridge (G-8, 2026-12-18). A bridge that would run
   through a third vertex (a side of the hole, prolonged, ends in a corner of the outline: the
   letter "a") is taken only when there is no other: a later ear would fold the polygon over that
   vertex and lose a triangle.
3. Ear-clip the resulting simple polygon into triangles. Skip ears whose diagonal
   crosses an edge or lies outside the polygon, and avoid a diagonal that is a
   b-rep edge's sample segment (another face's side: a chord across a cylinder
   half between two vertices of its seams can be a bore's seam line) or another
   face's diagonal, whichever face is meshed first. On failure, return
   `Degenerate("ear clipping failed")`. A loop that visits one vertex twice (a
   figure eight, or a bridge's two ends) leaves, once the region between the visits
   is clipped, a spike: a vertex whose two neighbours are that one vertex, or two
   copies of it side by side. It bounds no area and is dropped without a triangle;
   an ear there would repeat an edge that is already a triangle's side (G-8,
   2026-12-18).
4. Lift all vertices to 3D. Planar faces need no interior refinement.

A straight extrusion wall is meshed as a strip between its two rims only if its other two sides have
no vertex between their ends; one that has (another part ends there) is triangulated like any planar face.

Before triangulating, the loops are checked: no zero-length edge, no loop crossing
itself or another, every hole inside the outer loop. Two boundary segments that meet
only at coincident but distinct vertices (an endpoint of each at one position, not
overlapping) do not count as crossing: that is how a result that touches itself
along a curve or at a point is bounded (`boolean-ops.md` §7.5, R2).

Planar faces with holes are required in Tier 1 (the cube top with a glyph inner
loop). The ear-clipping implementation MUST be tested on a square with a square
hole and on a glyph-shaped hole.

### 4.2 Ruled/extrusion faces

The uv domain is `(profile_parameter, height)`. Boundary loops are already
sampled. Use the same ear-clipping triangulation as planar faces, then lift with
the extrusion’s `eval`. The only curvature is along the profile (and, for a
skewed `dir`, a linear shear); if the profile is curved, the boundary sampling
already satisfies deflection, and the interior is ruled (no additional curvature
normal to the boundary). If a triangle’s interior deviates more than
`linear_deflection`, subdivide it (below).

### 4.3 Curved faces (cylinder, cone, sphere, revolution, torus)

0. **Standard patch mesh, then refine.** Each face type has a standard mesh in
   its own `uv`:

   - cylinder and cone lateral patches, and revolution patches: a structured
     grid, `n_u` along the curved direction and `n_v` along the ruled direction;
   - disks (cylinder/cone caps, sphere poles excluded): rim plus fan, or rim
     plus concentric rings;
   - a hemisphere: a grid whose `v`-extreme row collapses to the pole vertex.

   The grid's boundary row MUST be exactly the boundary edge samples from §3;
   only interior rows are free. Resolution along the curved direction therefore
   comes from the boundary sampling (which already honours
   `angular_deflection`), not from an independently chosen count. A face with an edge inside
   its uv rectangle (a notch at a cone's tip) takes step 1 instead (2026-12-24).

1. Start from the same boundary-loop triangulation in uv (ear clipping). Ears are
   taken in index order, avoiding a diagonal another face already used (both of its
   sides are taken); where the clipping can only finish on one, it is retried from up
   to 64 other starting vertices, and the first result that needs none is kept (gap 2:
   the lune between two Villarceau branches is bounded by the same section edges in
   the plane face and the torus face). Every edge of every face's triangles is
   recorded as used, whichever path made them (the patch grid, a ruled or strip
   wall, or ear clipping and refinement): a strip's diagonal across a half torus's
   cylinder wall ended on the torus face's boundary too.
2. Refine by **longest-edge bisection in uv**:
   - For each triangle, compute the midpoint of its longest edge in uv.
   - Evaluate the surface at the midpoint. Compute the distance from the 3D
     midpoint to the chord of the edge, and the angle between the two adjacent
     facet normals.
   - If either exceeds the deflection, split that edge and the two adjacent
     triangles (or one, on the boundary).
   - On an extrusion wall `u` is the profile's parameter over the face's own range,
     never periodic: the midpoint is not wrapped by 2π, and where the projection of
     the chord's midpoint lands within 0.1% of the edge's `u` span from either end
     (the chord between the two ends of a half-circle arc passes through its axis,
     where every point of the arc is closest) the uv midpoint is used (gap 1,
     2026-12-17).
   - The uv midpoint is also used on a cylinder or cone between ends π apart in `u`, whose
     chord meets the axis; and on a ball or ellipsoid between two samples of the face's
     boundary when the projected midpoint is within `linear_deflection` of the boundary. If
     that is a great circle, the midpoint is one of its samples and would get a second vertex
     (2026-12-24).
   - A cone is split by the two deflections alone, with no length target near its tip, and an
     edge that ends at the tip is a straight ruling and is not split (2026-12-24).
   - Legalizing never flips an edge into one that is a boundary segment of a face still to be
     meshed (2026-12-24).
   - On a torus both `u` and `v` are angles and both are periodic: an edge's far end
     and its projected midpoint are unwrapped to within π of its first end, in `v` as
     in `u` (an edge from the outer equator, v = 0, to the inner one, v = π, keeps its
     ends). A chord whose midpoint lies within half the tube radius of the core circle
     (across the tube) projects to an arbitrary tube angle; the uv midpoint is used
     (gap 2, 2026-12-17).
   - Before refinement a trimmed curved face's ear-clipped triangulation is legalized
     in its arc-length chart: `u` scaled by the radius for a cylinder or a wall, by
     `R / r` for a torus (both of its parameters are angles: the chart is `(R u, r v)`
     up to the factor `r`, so its aspect doesn't change with the model's size).
3. **Never split a shared b-rep boundary edge during face refinement.** Boundary
   edges are pre-sampled in §3 to the final resolution; only interior edges may be
   split. This keeps the watertight guarantee.
4. Use an edge-keyed map (`(u32,u32)` with `min/max`) so a split is shared by both
   incident triangles, and recursively propagate. An entry whose half-edge no longer
   joins its two vertices (a legalization flip or a split moved it) is stale: a later
   face on the same two vertices makes a new edge. Every edge of a legalized and
   refined curved face is recorded as used, so a later face's ear clipping and hole
   bridging avoid it where they can (a plane face on a torus's section curves, gap 2).
5. Terminate at a maximum depth (e.g. 20) and return `Degenerate` if deflection
   cannot be met; this catches a broken surface/domain.

If a curved face is a trimmed patch whose loops were already sampled, ear clipping
gives a valid coarse triangulation; refinement improves the surface approximation
without changing the boundary.

**Seam edges are not special.** A seam between two smooth patches of the same
surface (the two half-faces of a cylinder or cone) is an ordinary mesh edge and
is not drawn as a wireframe feature. Feature edges come from the source b-rep
`EdgeClass` (surface continuity), not from a mesh dihedral threshold and not
from b-rep edge identity alone — a cap rim is `Feature`, while a lateral seam is
`Smooth`. The mesh edge inherits the source class. Dihedral thresholding is only
a fallback for imported meshes with no b-rep provenance. The same classification
drives the wireframe in the mesh viewer.

Per-face refinement currently locks every b-rep boundary edge, including smooth
seams. A future global remeshing mode may explicitly allow smooth-seam flips;
it must not do so accidentally in the face-local split/flip path.

### 4.4 Quality refinement (opt-in, after meshing)

`mesh()` never does this; a caller asks for it on the finished mesh
(`Mesh.refine(..., split_brep_edges=True)`, `RefineOptions::split_brep_edges`).
It is Delaunay refinement (Ruppert's algorithm, Shewchuk's formulation) on the
whole DCEL mesh, with every mesh edge on a b-rep edge as a constrained segment:

1. A segment seen from an adjacent triangle's apex at more than a right angle
   is encroached and is split. So is a segment that blocks the walk from a bad
   triangle to its circumcenter, or that the circumcenter encroaches.
2. A segment split is one `Mesh::split_edge`: it splits the triangles on
   **both** sides, which belong to the two b-rep faces sharing the edge, so
   the new vertex is shared and the mesh stays watertight (§3's guarantee is
   kept by construction, not by re-sampling). The vertex lies on the b-rep
   edge's own curve; its uv on each side is that face's surface projection.
   Next to an input vertex with an acute angle the split point is on a
   concentric shell (a power-of-two distance from the vertex).
3. Otherwise the circumcenter (in the triangle's plane, projected onto the
   source surface) is inserted and the triangles around it are legalized by
   flips (§4.3 legalization, the 3D-chart incircle test).
4. Triangles are refined on planes and extrusions only. Triangles on a quadric
   or torus are left as meshed; their b-rep edges may still be split for a
   neighbour.
5. A bad triangle whose shortest edge joins two segments of an input corner
   narrower than π/3, and which lies inside the shell through that edge, is
   not refined; neither is a triangle whose smallest angle is a whole input
   corner. They are reported as `exempt`. No refinement beats a sharp input
   corner, and refining there does not terminate.

This is the one place a shared b-rep edge is split after §3's sampling; §4.3's
rule (never split a boundary edge during face refinement) still holds for the
mesher's own per-face refinement.

## 5. Normals and orientation

- STL uses **facet normals** computed from the triangle winding:
  `n = normalize((v1-v0) × (v2-v0))`.
- OBJ MAY write per-vertex normals. For smooth shading, evaluate the surface
  normal at each vertex (`FaceSense::AntiAligned` negates it) and average only
  within the same face. Across a sharp b-rep edge, do not average: distinct
  vertices with different normals are expected.
- For flat faces, all vertices use the face’s outward normal.
- Outward orientation is checked by signed volume (§7); if negative, the caller
  has an orientation bug and export MUST error rather than silently flip.

## 6. Export

### 6.1 STL

- `export_stl(&Mesh, path, binary: bool) -> Result<()>`.
- Binary: 80-byte header (ASCII, zero-padded), little-endian `u32` triangle
  count, then 50 bytes per triangle: 3×`f32` normal, 3×3 `f32` vertices, `u16`
  attribute = 0.
- ASCII: `solid jef-scad`, one `facet normal ... outer loop` with three
  `vertex ...` lines per triangle, `endloop endfacet`, `endsolid jef-scad`.
- No units in the file; the caller is responsible for model units (millimetres in
  the dice example).

### 6.2 OBJ

- `v x y z` for each vertex.
- `vn x y z` if normals are present.
- `f v/vn v/vn v/vn` with **1-based** indices, one line per triangle.
- No materials, groups, or texture coordinates required. UVs MAY be written as
  `vt`.

### 6.4 STEP (AP242)

`Node.export_step` (`src/step.rs`) writes the b-rep, not the mesh: schema
`AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 1 1 4 }`, an
`ADVANCED_BREP_SHAPE_REPRESENTATION` of `MANIFOLD_SOLID_BREP`s (or `BREP_WITH_VOIDS` for a
solid with inner shells), the length unit as `SI_UNIT(.MILLI.,.METRE.)` by default.

| Kernel | STEP |
|---|---|
| `Vertex`, `Edge`, `CoEdge`, `Loop`, `Face`, `Shell`, `Solid` | `VERTEX_POINT`, `EDGE_CURVE(v0, v1, curve, same_sense)`, `ORIENTED_EDGE`, `EDGE_LOOP` / `VERTEX_LOOP`, `ADVANCED_FACE` with `FACE_OUTER_BOUND` / `FACE_BOUND`, `CLOSED_SHELL`, `MANIFOLD_SOLID_BREP` / `BREP_WITH_VOIDS` |
| `Curve3::Line`, `SsiKind::Line` | `LINE` |
| `Curve3::Arc`, a circular `SsiKind::Ellipse` | `CIRCLE` (the kernel's `axis`, `ref_dir`, same parameter) |
| `SsiKind::Ellipse` | `ELLIPSE`, major semi-axis first: `a` along `ref_dir`, `b` along `normal x ref_dir` and the same parameter when `a >= b`; otherwise `b` along `normal x ref_dir`, `a` along `-ref_dir` and the parameter a quarter turn on (a reader keeps an ellipse's first semi-axis the major one: OCP turns the frame and the parameter otherwise) |
| `Curve3::Quad` / `Cubic` | `B_SPLINE_CURVE_WITH_KNOTS`, degree 2 / 3, knots `(0, 1)` with full multiplicity |
| `Curve3::Numeric` | `INTERSECTION_CURVE('', curve_3d, (pcurve_1, pcurve_2), .CURVE_3D.)`: `curve_3d` a cubic `B_SPLINE_CURVE_WITH_KNOTS` fitted at export time (below), the pcurves on the surfaces of the faces the edge joins; `EDGE_CURVE` with `same_sense` `.T.` |
| `Plane` | `PLANE` (axis = `u_dir x v_dir`, reference = `u_dir`) |
| `Extrusion`: line / arc profile | `PLANE` / `CYLINDRICAL_SURFACE` (a wall is that plane or cylinder) |
| `Extrusion`: ellipse / Bezier profile | `SURFACE_OF_LINEAR_EXTRUSION` with the profile as `ELLIPSE` (major semi-axis first, as above) / B-spline and the wall's `dir` |
| `Cylinder`, `Cone`, `Sphere`, `Torus` | `CYLINDRICAL_SURFACE`, `CONICAL_SURFACE` (radius 0 at the apex placement, semi-angle = half angle), `SPHERICAL_SURFACE`, `TOROIDAL_SURFACE` |
| face `Color` | `STYLED_ITEM` -> `PRESENTATION_STYLE_ASSIGNMENT` -> `SURFACE_STYLE_USAGE` -> `SURFACE_SIDE_STYLE` -> `SURFACE_STYLE_FILL_AREA` -> `FILL_AREA_STYLE_COLOUR` -> `COLOUR_RGB` |

Conventions that matter and were checked by an independent reader (`tests/step_reader.py`):

- `same_sense` is found per face: the STEP surface's natural normal (ISO 10303-42: `Su x Sv`; outward
  for cylinder, cone, sphere, torus) against the face's outward normal at a point of its boundary, so a
  mirrored extrusion (whose arc wall has an inward natural normal in the kernel) is still right.
- A loop is counter-clockwise seen from the outward normal. A solid's inner shells are written inside
  out (every `same_sense` flipped, bounds with orientation `.F.`) and referenced by
  `ORIENTED_CLOSED_SHELL(.F.)`, as `BREP_WITH_VOIDS` requires.
- Degenerate (zero-length) edges, a sphere pole or a cone apex, are not written: the loop closes at the
  shared vertex. A loop with nothing else is a `VERTEX_LOOP`. A seam is one edge used twice in one loop.
- Distinct vertices of one solid at the same position (where a result touches itself, one vertex per
  fan, `boolean-ops.md` §7.5) are written as one `VERTEX_POINT`. A reader heals a wire that passes a
  point twice through two vertices by merging them, and only in the faces whose wires it heals: OCP
  then leaves an edge outside that face on the old vertex and the wire next to it open (R3,
  2026-12-17). Vertices of separate solids are never merged.
- **Cavities that touch the outside (2026-12-24).** OCP decides whether an inner shell is a void
  or a second solid by its first vertices, and one that lies on an outer face says neither. An
  inner shell with a vertex within `U` (below) of an outer *face* is written starting from the
  vertex farthest from the outer faces; if all of them touch, an edge that leaves the
  outside is written in two pieces to give one. If no edge leaves the outside, the export
  raises `RuntimeError`, which says that the cavity touches the outside and suggests a slightly
  smaller or larger cut, and writes nothing. The booleans join shells that share an edge
  (`boolean-ops.md` §9), so no such solid is known to come out of them.
- Reals always contain a `.`; the numbers are never scaled by `units`.
- **Declared uncertainty.** The context's `UNCERTAINTY_MEASURE_WITH_UNIT` is the length the kernel
  snaps vertices at, `U = 1e-6 x L` (`tolerance::VERTEX_SNAP_REL`), so every vertex in the file lies
  within `U` of the exact curves and surfaces it stands on. `L`, the model's reference length, is the
  largest reference length of the booleans that built it: each boolean snaps against the diagonal of
  its two operands' bounding box (the box of their vertices). `L` is carried through imports and
  scaled by transforms (by the similarity's scale, or a bound on the map's stretch, the Frobenius
  norm, otherwise), and is never less than the exported set's own diagonal: a model built by no
  boolean declares `1e-6` of its diagonal. `U` is never less than twice the fit tolerance (below). It
  is not the result's own diagonal: a small part cut by a large tool declares the tool's scene.

#### Numeric intersection edges

A `NumericCurve` has no closed form: it is the intersection of two exact surfaces, and the
kernel MUST keep it so (no approximate curve is ever stored). STEP's `INTERSECTION_CURVE`
names the two surfaces but still needs a 3D curve, so the exporter fits one for the file
only (`src/curvefit.rs`):

- **Form.** Every edge on a `NumericCurve` is an `INTERSECTION_CURVE` with master
  representation `.CURVE_3D.`. Its `associated_geometry` is the two `PCURVE`s on the
  surfaces of the faces on either side of the edge (below, "Pcurves"). Its `curve_3d` is a clamped,
  non-rational cubic `B_SPLINE_CURVE_WITH_KNOTS` running from the edge's start vertex to its
  end vertex, with knots on `[0, 1]`. An edge whose two faces aren't on two distinct
  surfaces is a named error.
- **Fit.** The B-spline interpolates points of the exact curve (`NumericCurve::eval`, which
  is Newton-corrected onto both surfaces), with chord-length parameters and knots by
  averaging (Piegl & Tiller, *The NURBS Book*, §9.2.1). Its ends are the projections of the
  edge's vertices onto the exact curve. The fit starts from 9 points, equally spaced in the
  curve's parameter. It is then refined: every span that misses the tolerance gets the exact
  point at its middle parameter, and the interpolation is solved again.
- **Tolerance rule.** The fit tolerance `F` is half of `1e-9` of the bounding-box
  diagonal of the exported set; it MUST be at most `U / 2` (`U`, the declared uncertainty,
  above), which holds because `U` is at least `1e-6` of the diagonal. At 15 samples inside
  every span (16 sub-intervals), checked at export time, the B-spline MUST be within `F` of
  both surfaces and of the exact curve. The distance to the curve is how far the marcher's
  Newton correction moves the sample. A reader checking the curve allows `2F` (`1e-9` of the
  diagonal), the other half being left for the stretch between samples. A fit that would
  need more than 1000 control points, or a sample that can't be projected onto the curve
  (the surfaces are tangent there), is a named `Unsupported` error naming the edge's
  surfaces and end points. The tolerance is never loosened to make a fit pass. The fitted
  curve is held to `F`, not `U`: the file's curves are as accurate as before the
  uncertainty followed the vertices.
- **Vertices.** The kernel places vertices to its snap, `U`, not to `F`. A vertex where a
  cut meets a seam can be a few times `F` off one surface (measured: 3.2e-9 off the
  cylinder in a unit sphere minus a crossing cylinder, against `F` = 1.5e-9). So the
  B-spline ends at the vertex's projection onto the exact curve, not at the vertex, and
  stays within `F` of both surfaces to its ends. The vertex MUST be within `U` of that
  projection, or the export is a named error. Every check of a *vertex* against a curve or
  surface (here, and in `tests/step_reader.py`) uses `U`; checks of the curve use `F`.

#### Pcurves

Every edge carries, besides its 3D curve, its curve in the parameters of each face it
bounds (a pcurve), so a reader never has to rebuild one by projection (goal 2026-12-18,
`notes/pcurves-probe.md`: OCP's projected pcurves on a sphere moved the lens's volume by
2.8e-5, backlog G-5; with the written ones OCP's volume is exact to 1e-10).

- **Form.** An exact edge's `EDGE_CURVE` names a `SURFACE_CURVE('', curve_3d, (pcurve_1,
  pcurve_2), .CURVE_3D.)`: `curve_3d` is the curve of the table above, and each
  `PCURVE('', surface, DEFINITIONAL_REPRESENTATION('', (curve_2d), context_2d))` lies on the
  surface of one of the two faces the edge joins. An edge both of whose sides are one face
  (a seam) is a `SEAM_CURVE` with the same arguments, the pcurve of the face's forward use
  first. A numeric edge is an `INTERSECTION_CURVE` whose associated geometry is the two
  faces' `PCURVE`s. `context_2d` is one `( GEOMETRIC_REPRESENTATION_CONTEXT(2)
  PARAMETRIC_REPRESENTATION_CONTEXT() REPRESENTATION_CONTEXT('2D SPACE','') )` per file.
  Faces on one kernel surface share one surface entity; a reader matches a pcurve to its
  face by geometry, not by the order of the list (OCP does, measured). Degenerate edges
  (poles, apexes) are not written, as before; an edge not used by exactly two coedges
  keeps its bare curve.
- **Parameters.** A pcurve is written in its surface's ISO 10303-42 parameters and in its
  3D curve's parameter: the surface at `pcurve(t)` is the 3D curve at `t`. For a
  `CYLINDRICAL_SURFACE`, `CONICAL_SURFACE`, `SPHERICAL_SURFACE` and `TOROIDAL_SURFACE` the
  surface's parameters are the kernel's uv (the placement is the kernel's frame); for a
  `PLANE` (a plane, or a line-profile wall), the coordinates in its placement's frame, an
  affine map of the kernel's uv; for an arc wall written as a `CYLINDRICAL_SURFACE`,
  `(±u, |dir| v)` (the sign that of the profile's turn about the extrusion direction); for
  a `SURFACE_OF_LINEAR_EXTRUSION`, `(u + o, |dir| v)`, `o` the swept ellipse's quarter turn
  when it is written major-first (above), else 0; for the B-spline surface, the rational
  form's `(s, t)` (`NurbsSurface::param_of_angle_continuous`, a fixed nonlinear
  reparameterization of the kernel's uv in which a turn of `u` adds 4 to `s`, so a face at
  `u = 2 pi` has `s = 4`). A closed 3D curve (`CIRCLE`, `ELLIPSE`) is parameterized from the
  lower end of its edge's range taken into `[0, 2 pi)`, the period a reader finds from the
  vertices; a numeric edge's pcurves share its fitted B-spline's parameter, on `[0, 1]`.
- **Exact pcurves.** Where the image is a line, a circle, an ellipse with its parameter
  kept (perpendicular semi-axes turning counter-clockwise, the first the major one: STEP's
  2D placement has `y` a quarter turn from `x`, and a reader turns a minor-first ellipse)
  or a Bézier segment, it is written exactly: a 2D `LINE`, `CIRCLE`, `ELLIPSE` on an
  `AXIS2_PLACEMENT_2D`, or a one-span `B_SPLINE_CURVE_WITH_KNOTS`. On a `PLANE` the image
  is taken from the 3D curve (a line, a circle, an ellipse or a Bézier in the plane maps
  exactly); on the other surfaces from the kernel's pcurve under the affine map (a line
  along a ruling, a meridian or a rim; a Bézier profile curve on a cap). An exact pcurve
  is checked at 33 points of its range: the surface on it within `U / 2` of the 3D curve,
  and inside the surface's parameter range (a sphere's `v` in `[-pi/2, pi/2]`); otherwise
  it is fitted.
- **Fitted pcurves.** Every other pcurve (the image of a plane section on a cylinder, cone,
  sphere or torus; a numeric edge's; every pcurve on the B-spline surface; an ellipse
  traversed clockwise in the plane's frame) is a cubic B-spline fitted for the file only,
  as numeric 3D curves are. It interpolates the exact pcurve at given parameters (knots by
  averaging), starting from 9 equally spaced ones; every span is checked at 15 samples
  inside it, and a span that misses gets the exact pcurve at its middle parameter. The
  exact pcurve of an exact edge is the kernel's, mapped to the STEP parameters, and the
  check is the surface on the B-spline within the fit tolerance `F` of the 3D curve at the
  same parameter. A numeric edge's exact pcurve is its fitted 3D curve's projection onto
  the face's surface, on the branch of the kernel's pcurve; the check is the surface on the
  B-spline within `F` of the surface at that projection (the 3D curve is itself up to `F`
  off the surface, so the fit can't be held to the 3D curve), and then, at every sample,
  the surface on the B-spline within `U / 2` of the 3D curve, else a named error. More than
  1000 control points is a named `Unsupported` error naming the edge and the surface,
  never a looser fit. So every pcurve, exact or fitted, is within half the declared
  uncertainty of its 3D curve; an exact edge's fitted pcurve within `F`.
- **What readers recompute.** OCP builds its own pcurves on a `PLANE` (an exact projection)
  and for an edge ending at a pole or apex where it adds its degenerate edge, whatever the
  file says; it keeps every other written pcurve (measured 2026-12-18,
  `tests/test_step_pcurves.py`).
- The kernel stores no approximate curve: the fitted pcurves, like the fitted 3D curves,
  exist only in the file.

### 6.3 Readers (for tests)

Implement `read_stl(path) -> Result<Mesh>` for both binary and ASCII. Tests use it
to re-parse exported files and re-run manifold/volume checks. Do not trust an
export test that only checks the file is non-empty.

## 7. Measurement helpers

```rust
impl Mesh {
    pub fn signed_volume(&self) -> f64;   // sum dot(v0, cross(v1, v2)) / 6
    pub fn volume(&self) -> f64;          // signed_volume().abs()
    pub fn is_watertight(&self) -> bool;  // every undirected edge has 2 triangles
    pub fn is_manifold(&self) -> bool;    // + consistent orientation
    pub fn bbox(&self) -> Aabb;
}
```

- Signed volume > 0 for an outward-oriented closed mesh.
- Surface area is not required but is useful for debugging.
- `is_watertight` MUST be independent of the mesher’s DCEL: rebuild edge incidence
  from the triangle index list (sorted `(min,max)` pairs), so it can catch a
  mesher bug rather than trusting it.

## 8. Determinism and failure

- Face order follows `Shell.faces` / `SolidSet.solids` insertion order.
- Edge sample order follows loop order and the edge’s `t0 → t1`.
- Triangle order follows ear-clipping/refinement order; deterministic for a given
  model and parameters.
- If meshing fails any invariant, return `Topology("mesh: ...")` with the face or
  edge id. Do not export a broken mesh.

## 9. Tier requirements

| Tier | Requirement |
|---|---|
| 1 | planar caps with holes + ruled lateral faces; watertight cube, prism, annulus, engraved die |
| 2 | curved cylinder/cone/sphere/revolution faces with refinement; watertight curved booleans |
| 3 | torus + constrained NURBS fallback; deflection controls verified on all surfaces |
