# Boolean operations

Booleans are the risk concentration. This page specifies the pipeline, the
required analytic cases per tier, and the invariants each phase must restore.

The mental model is **split and regather**:

1. Find where the two boundaries cross.
2. Split both boundaries along the crossings.
3. Classify each resulting patch as inside/outside the other solid.
4. Keep the patches the operation selects.
5. Reassemble surviving patches into shells and solids.

The 2D-arrangement view is load-bearing: on each affected face, the original
loops plus the new intersection edges form a planar graph in the face’s uv
domain. Its cells are the candidate new faces.

## 1. Scope by tier

| Tier | Required SSI cases | Required operations |
|---|---|---|
| 1 | plane–plane, plane–extrusion (incl. glyph isolines) | difference (union/intersection MAY) |
| 2 | + plane–cylinder, cylinder–plane, one curved–curved case | union, intersection, difference |
| 3 | + plane–cone/sphere, broader curved pairs | all |

A boolean MUST return `Unsupported` for a surface pair it does not implement,
rather than guessing.

## 2. Working copy

`boolean(model_a, set_a, model_b, set_b, op) -> Result<CompiledNode>`:

1. Clone both input `Context`s into one working context, remapping all IDs.
2. Record the two operand `SolidSet`s in the working context.
3. Run phases 1–6 entirely in the working context.
4. Emit a new `SolidSet`, call `rebuild_indices()`, validate all invariants.
5. Return the working context. Inputs are untouched.

Any SSI/arrangement scratch data lives in local structs in `boolean.rs`, never in
`Context`.

No operand face wraps its own seam (spans a whole period of a parameter): the phases
clip and split in one branch of each face's uv. The primitive builders split their
curved faces in angular spans of at most pi, and a path segment that turns a whole
circle or ellipse (one closed segment, which a primitive alone keeps as one seamed face
for its STEP file) is built for a boolean's operand as two half turns (the compiler's
`operand` flag, 2026-12-18): a cut across a seamed face's seam had no pcurve in its
domain ("cut pcurve leaves its face uv domain", "open result").

## 3. Phase 1 — geometric intersection

### 3.1 Pair culling

Compute an axis-aligned bounding box per solid and per face. Only test face pairs
whose boxes overlap. AABB overlap must be conservative: expand by
`eps_rel * ref_scale`. A face's box comes from its loops; for a torus face it also
holds a 33 × 33 sample grid of the face's uv rectangle, padded by the grid's
largest spacing, because a torus face's boundary need not reach its bulge (a half
torus whose corner circles have radius 0.3 reaches 0.5 from its axis between them;
a plane there was culled, gap 2). A face with curved edges is padded by 1% of its box
(`BOX_SAG_REL`), since those edges' boxes are of sample points, and a ball's face takes the
whole ball's box: a patch of a tilted ball bulges out of the box of its edges (2026-12-24).

### 3.1.1 Independent groups

Before any splitting, partition the solids of both operands into groups
connected by solid-bounding-box overlap (expanded as above); only an operand-A
solid overlapping an operand-B solid connects. Run phases 1–6 per group that
contains solids from **both** operands; every other solid passes through
unchanged: union keeps it, difference keeps A's solids and drops B's,
intersection drops it. Solids that merely touch stay in one group.

Partitioning is only valid when each solid's bounding box really bounds it. A
face's box is built from its boundary curves, which is exact for planes and
extrusions but not for spheres, cones and cylinders, so any operand solid with
another surface kind disables partitioning (the whole pair is one group).

Consequences: unrelated tools (e.g. text on different faces of a die) cannot
interact, a failure in one group is reported as that group's, and no face of an
untouched solid is split, copied or reclassified.

### 3.2 Surface–surface intersection (SSI)

For each face pair `(fa, fb)` with overlapping boxes, compute the intersection of
their **unbounded surfaces**, then clip in Phase 2.

Required analytic cases:

**Torus and coaxial revolved pairs.** A plane perpendicular to a ring torus's axis cuts it in up
to two concentric circles, a plane containing the axis in two circles of the minor radius; a plane
that misses the torus (`|n·(p0-c)| > R|n_perp| + r`) in none. Any other plane (gap 2,
2026-12-17) gives a spiric section: one or two closed curves, a curve that crosses itself where
the plane is tangent at a saddle point of the inner half, or the two Villarceau circles of a
bitangent plane, which cross at its two points of tangency. It is traced by the numeric marcher
(`numeric_ssi_cuts`, seeded from a grid over the torus face, which is bounded where the plane
face may not be), clipped to both faces like any curved × curved section, and written to STEP as
an `INTERSECTION_CURVE`; no exact form is used, not even for the Villarceau circles. A plane
tangent at a point of the outer half touches without a section and gives no cut; where that point
lies on the equator between the torus's two faces, a boundary seed there marches a closed curve
of no extent (its ends snap to one vertex), which is contact too, not an error (it was
`numeric SSI closed curve has no extent`). A torus against
a cylinder, cone, sphere or torus that is not coaxial with it stays `unsupported surface pair`.
Two coaxial surfaces of
revolution (cylinder, cone, sphere centred on the axis, torus) meet in circles about the axis: the
crossings of their meridians in the (r, z) half-plane (line/line, line/circle, circle/circle;
tangent contacts give no cut), each clipped to both faces. Equal tori are the same surface.

**Plane–plane (Tier 1, M2).**
`n_a·p = d_a`, `n_b·p = d_b`. If the normals are parallel within angular
tolerance, the planes are parallel or coincident; no transversal SSI (coincidence
is handled in Phase 4.5). Otherwise the intersection is a line:
`dir = normalize(n_a × n_b)`, origin = minimum-norm point on the line. Emit a
`Line3` with a finite t-range covering both faces’ boxes.

**Plane–extrusion (Tier 1, M3).**
Extrusion `E(s,t) = Q(s) + t·dir`, plane `n·p = d`.
Let `c = n·dir`.

- `|c| > angular tolerance`: `t(s) = (d - n·Q(s))/c`. The intersection curve is
  the affine image `A·Q(s) + b` of the profile, where
  `A = I - dir·nᵀ/c`, `b = (d/c)·dir`. Degree is preserved:
  line → line, quadratic → quadratic, cubic → cubic. This is exact.
  - If `n` is parallel to `dir`, `t(s)` is constant: the **isoline** case. The
    3D curve is the profile at a fixed height. This is the dice case.
  - Otherwise it is still an affine image of the profile (with a varying height).
- `|c| <= angular tolerance`: the plane is parallel to the extrusion direction.
  It meets the wall in rulings, one through each transversal crossing of its
  trace with the profile: the parallel ruled walls rule below. A trace tangent
  to the profile touches along a ruling, which is contact, not a cut.
- If the profile segment is an arc, the affine image is an **elliptical arc**
  (a circle when the plane is perpendicular to the extrusion direction). The
  wall is a piece of a cylinder, so the section is the plane–cylinder conic
  (below), **clipped to both face domains** — the plane face and the wall's arc
  range × height range — with the wall projected in its natural uv: `u` is the
  profile's arc angle (not wrapped to [0, 2π)), returned within π of the middle of
  the wall's angle range so a point beyond the arc's end is not clamped onto the
  wall (`ProjectSurface::ArcWall`). A plane parallel to the extrusion direction
  gives the zero, one (tangent) or two ruling lines of the plane–cylinder case.
  Arc-profile extrusions build (stadium, D, rounded rectangle, circles from two
  arcs, holes drawn with clockwise arcs), mesh, and take planar tools. Supported:
  plane × arc wall, with the wall cut at any height and angle, across caps, ends
  and the join of a line and an arc, at any scale. An arc wall against a cylinder
  with a crossing axis, a cone or a sphere is traced by the marcher ("Curved
  extrusion walls", below), and so is an arc wall against any curved wall whose
  direction crosses its own. Unsupported:
  a tool face through an exact join vertex or a hole's seam vertex (degenerate,
  treat as untested); a *touching* union of coplanar faces with curved outlines
  (`coincident faces in union/intersection are not implemented`).

**Plane–cylinder (Tier 2).**
`C(u,v) = p0 + r(cos u·ref + sin u·perp) + v·axis`, plane `n·p = d`.
If `|n·axis| > angular_tolerance`:
`v(u) = (d - n·p0 - r(n·ref·cos u + n·perp·sin u))/(n·axis)`.
The intersection is an **ellipse** in 3D — a circle when the plane is
perpendicular to the axis. Emit `SsiKind::Ellipse` with `center`, `normal`,
`ref_dir`, `a`, `b` derived from `r`, `n` and `axis`, and a domain equal to the
`u` range clipped to the face. The plane-side pcurve is that same ellipse in the
plane's `uv`. The cylinder-side pcurve is the sinusoid
`v(u) = c0 + c1·cos u + c2·sin u`, for which no authored `Curve2` kind exists:
store it as a sampled pcurve whose chord error is below
`eps_rel · ref_scale`. The **edge stays exact**; only the pcurve is sampled.
If `n·axis ≈ 0` the intersection is a pair of ruling lines or empty; handle the
tangent/parallel case explicitly (Tier 2 MAY return `Unsupported` for the
two-line case if acceptance does not need it).

**Plane–sphere (Tier 2).**
`S(u,v) = c + r(cos v(cos u·ref + sin u·perp) + sin v·axis)`.
For `n·p = d` the intersection is a circle whenever `|d - n·c| < r`: emit
`SsiKind::Ellipse` with `a == b`. Empty when `|d - n·c| > r`. Exact tangency
(`= r`) is a single point, i.e. a degeneracy, not a curve. The circle's (and a
plane–cone ellipse's) in-plane reference direction is `n × axis` only when
`|n × axis| ≥ 1e-3`; below that (the plane square to the axis) it is
`n × ref_dir`. In a frame not aligned with the axis `n × axis` is rounding
noise, and normalized it points out of the plane (2026-12-16).

**Plane–cone (Tier 2, ellipse and line only).**
`K(u,v) = apex + v·axis + v·k(cos u·ref + sin u·perp)`.
Substituting into `n·p = d` gives `v(u) = d' / (1 + m·cos(u − φ))` for constants
`d'`, `m`, `φ`. When the denominator has no zero over the clipped `u` range the
section is an **ellipse**; emit `SsiKind::Ellipse`. Otherwise it is a parabola or
hyperbola: **`Unsupported` until the numeric SSI curve lands**, and it must not
be approximated by a polyline edge. A plane through the apex is degenerate (one
or two ruling lines).

**Bounded planar faces and clipped sections (Tier 2).**
The conic of a plane × quadric pair is a curve on the *whole* surfaces; it
becomes cut edges only where it lies in both faces (Phase 2). A tool wall
smaller than the section, a section that leaves the quadric's face (a cap rim, a
hemisphere or `u` seam) or one that crosses several of the quadric's faces (a
cylinder, cone or sphere is split into half faces at `u = 0, pi`, the sphere also
at the equator) is the normal case, not an exception. Rules:

1. If the whole analytic arc over the quadric face's `u` range lies in the plane
   face, it is one cut (the plane face contains the arc).
2. Otherwise clip the exact conic (`Ellipse`) to both face domains: sample, find
   each transition, and place the endpoint at the **middle of the tolerance
   band** (the mean of the last strictly-inside parameter and the first
   not-inside one), never at an outer band edge, so the arc's endpoints lie on the
   boundary edges and match the vertices there. The `u` of an angular surface is
   tested at its periodic images (`u`, `u ± 2*pi`) so the band is symmetric at a
   seam. A conic that lies in both faces entirely is two half arcs.
3. A plane parallel to a cylinder's axis gives two ruling `Line`s, clipped the same
   way (tangent: no cut). A plane through a cone's apex gives up to two generator
   lines; the apex end has an explicit `u` (the line's own), because the apex has no
   unique one.
4. A face boundary edge that already lies in the plane (a tool face flush with a
   sphere's equator, say) gets a pcurve on the plane face; it is not cut again.
5. A straight cut that runs entirely along straight boundary edges of its face
   is ignored: a coincident duplicate half-edge breaks cycle enumeration.

6. A cut line is sampled in even steps, and close to each point where a boundary edge of either face
   crosses it or ends on it: the edges have been split where they meet the other solid's faces, so
   most crossings are ends. A piece shorter than a step is kept if its middle is strictly inside each
   face, or on a straight boundary edge of the face that runs along the line.
7. A straight cut, or a piece of one, that joins the two ends of an operand's straight edge *is* that
   edge: the faces that don't have it yet get a pcurve of it. Two edges on the same place leave a
   region without area between them, and the regions on either side are traced as one.
8. A cut that hangs in a face, joined to no other (a tool's edge that rests on the face from inside),
   is walked along and back: a cycle that uses each of its edges once each way encloses nothing and
   is dropped, whatever sign rounding gives its area.

Planar *walls* (a straight-profile extrusion) are planes for SSI but have their
own natural uv; every pcurve on them is in that uv (`ProjectSurface::LineWall`).

**Analytic curved–curved pairs.** Three pairs have closed forms and do not use the
marcher:

- **Plane against an elliptical wall** (an extrusion of an elliptical arc, e.g. a
  non-uniformly scaled cylinder): the section `C0 + A cos t + B sin t` with conjugate
  semi-diameters `A`, `B` (the affine image of the plane–cylinder section), brought to
  principal axes, clipped to both faces; the wall projected in its natural uv
  (`ProjectSurface::EllipseWall`); a plane parallel to the extrusion direction gives the
  rulings where it crosses the base ellipse. Elliptical and circular walls (and
  cylinders) with **parallel axes** meet in rulings through the crossings of their base
  conics (`parallel_wall_rulings`); equal walls (same axis line and semi-axes up to
  order and sign) are the same surface and follow the coincident-pair rules. An
  elliptical wall against a sphere, a cone or a cylinder with a crossing axis, and
  two circular or elliptical walls whose directions cross, are traced by the marcher
  ("Curved extrusion walls", below).
- **Parallel ruled walls**: two surfaces swept along a common direction `d` (an
  extrusion of any profile segment, a cylinder, or a plane containing `d`) meet
  only in rulings along `d`, one through each transversal crossing of their
  cross-sections in a plane perpendicular to `d` (`parallel_ruled_cuts`,
  `section2d`). Projection along `d` is affine, so a cross-section is a line (a
  plane), a conic by conjugate semi-diameters (a cylinder, an arc or elliptical
  wall, taken whole), or a Bézier of the profile's degree. Crossings are found
  in 2D: sign changes of the line's or conic's implicit function along the other
  section, bisected; two Béziers by convex-hull subdivision and Newton. Each
  ruling is clipped to both faces. Tangent sections touch (contact, no cut);
  sections that overlap along a stretch (coincident curved walls) are a named
  error. A flat face containing `d` goes in as its plane, even when the face is
  itself a wall swept along another direction (a box's side): the rulings run
  along the other wall's `d`, not the flat face's own sweep (2026-12-16).
  Two conic walls keep their own closed form (`parallel_wall_rulings`),
  two cylinders theirs (`parallel_cylinder_cuts`). This is the glyph-against-glyph
  case of a multi-digit dice label.
- **Sphere–sphere**: one circle, in the plane perpendicular to the line of centres at
  `x = (d² + ra² − rb²) / 2d`, radius `sqrt(ra² − x²)`. It is clipped to both faces
  like a plane section, and the clip's crossings with each sphere's equator and seam
  plane (which contains the poles) are the exact parameters of those planes, not
  the crossing found on a polygon of the face (`sphere_boundary_params`).
- **Cylinders with parallel axes**: at most two straight lines (the intersection
  of the two circles, swept along the axis), clipped to both faces; tangent circles
  are contact, not a cut.
- **A cap plane against a cylinder wall** whose section leaves the cap: the exact
  ellipse clipped to both faces, with each clipped endpoint moved onto the exact
  crossing with the nearest circular, straight or Bézier boundary edge
  (`refine_to_boundary`), so it merges with the analytic cuts that end there. A
  Bézier edge is classified as a sampled polyline, so its reach is its chord
  sag (1% of the edge's size) rather than 2e-3 of the conic's radius.

A section that coincides with an *existing* edge reuses that edge. Region samples
used for classification are chosen with distances measured in the unit-scaled uv box
(an angle and a length have no common unit) and have ranked fallbacks.
A cut that ends at a sphere's pole needs the pole row (the degenerate top or bottom
edge of a u-half face) in the planar arrangement: virtual segments between the
nodes of the row, one DCEL node per (vertex, uv) at a pole. A section tangent to a
sphere's equator or seam meridian (one point of contact with a face boundary) is
tested for one tool, a cylinder of radius 0.3 bored through a unit sphere, as a
difference at scales 1, 1e-3 and 1e3: along x, its section loop touching the equator
(`test_curved_curved[ball-hole-x-tangent-to-equator]`), and along z, touching the
seam meridian (`[ball-hole-z-tangent-to-seam]`); both pass since 2026-12-16.
Untested, so not claimed: other ops, other tools (a cone, a sphere, a curved
extrusion wall), and a contact at a pole or where the equator meets the seam.
A cone's apex that lies on the other surface (within `1e-9` of the
march's length scale) is a point of the section where the cone has no normal and
the march can't correct: a branch that comes within 1.5 steps of it, heading toward
it, or whose correction fails within 3 steps of it, ends at the apex, a vertex of
the cone's faces, as at a face boundary (R3, 2026-12-17). A cylinder whose surface
passes through the apex and one beside it (2% of the height) both work.

**Curved extrusion walls (gap 1, 2026-12-17).** A wall swept from a curved
profile segment against a cylinder whose axis crosses the sweep direction, a cone
or a sphere has no closed form here; its section is a `Numeric` curve
(`numeric_ssi_cuts`, the Tier 3 marcher below), exported as an
`INTERSECTION_CURVE` (`meshing-export.md` §6.4). The marcher sees the wall as the
sweep of its profile's *unbounded* curve: an arc's whole circle (so an arc wall is
exactly the cylinder it is a piece of), and its distance and normal are those of
the cross-section, the profile plane being normal to the sweep
(`Profile2::closest_unbounded`). Classifying a marched point against a curved
wall projects it without clamping to the profile's range (`ProjectSurface`), so a
point past the wall's end reads outside it rather than on its end edge. Parallel
walls keep the rulings above; a wall against a torus stays `unsupported surface
pair` (R6). The pairs done: arc, elliptical, quadratic and cubic walls against a
cylinder, cone or sphere; any two curved walls whose directions cross (a
stretched cylinder is an elliptical wall). A line wall is a plane, so it meets a
crossing curved wall in the plane–extrusion section above. A quadratic or
cubic profile is a Bézier segment; its unbounded curve is the same polynomial for
parameters outside [0, 1], and the closest point on it is found by sampling
[-1, 2] and Newton's method on (B − q)·B′.

*Branch ends on a Bézier outline.* A marched branch ends where bisection on face
containment puts it, and a flat face whose outline is a Bézier curve is tested as
a polygon, so a section that crosses the outline at a shallow angle ended up to
1e-3 (of a unit part) from it, and from the end of the section on the adjacent
wall. Each end at a boundary moves to the exact point where the boundary edge
nearest it crosses the other surface (`boundary_crossings_on_edges`), when that
point is within a march step; nodes the end moved past are dropped. A piece of a
section shorter than a march step (one that dips out of the face pair and back)
is seeded at a quarter or a sixteenth of the step from its boundary crossing. A
seed within half a step of a curve already traced (measured to its polyline, not
only its nodes, which can be further apart than a step) starts no new trace: a
small closed loop of two near-tangent Bézier walls was traced twice.

*Rulings that end on a curved boundary.* A ruling of a plane against a curved
wall (a plane containing the sweep direction) is clipped to both faces
by bisecting on point-in-face, which tests a circular boundary as a polygon; each
end is then moved onto the exact crossing with a curved boundary edge near it
(`clip_ruling_to_faces`, as `refine_to_boundary` does for conics). A cylinder that
ends inside an extrusion has a disc face that cuts an arc wall along a ruling
ending on the disc's rim, where the marched section of the cylinder's wall also
ends: unrefined, the ruling's end sat 2e-4 off the rim (radius 0.5) and the two
never met.

**Curved–curved, other pairs (Tier 3).**
Use `SsiKind::Numeric` (`geometry.md` §6.1). No polyline SSI is permitted for a
curved–curved pair: if the marcher degenerates (tangency, no seed, no
convergence) report the degeneracy instead of falling back to a chord chain.

**Selection policy.** Choose the most exact representation available:

1. analytic SSI (`Line`, `Ellipse`, isoline / bezier-on-extrusion) via the pair
   table;
2. `Numeric` for any pair not in the table (Tier 3);
3. `Polyline` only where a case above explicitly permits it.

| Pair | Tier | Curve |
|---|---|---|
| plane × plane | 1 | `Line` |
| plane × extrusion | 1 | affine image of the profile: line / quad / cubic, `IsolineOnExtrusion`, `BezierOnExtrusion`, or `Ellipse` for an arc profile |
| parallel ruled walls (extrusion × extrusion / cylinder / plane ∋ `d`) | 1 | rulings (`Line`) through the 2D crossings of the cross-sections |
| plane × cylinder | 2 | `Ellipse` (circle when perpendicular) |
| plane × sphere | 2 | `Ellipse` with `a == b` |
| plane × cone | 2 | `Ellipse` in the ellipse case; parabola/hyperbola `Numeric`; a plane through the apex gives generator `Line`s |
| cylinder × cylinder, cone × cylinder, … | 3 | `Numeric` |
| curved extrusion wall × cylinder (crossing), cone, sphere | 3 | `Numeric` (gap 1) |
| curved extrusion wall × curved extrusion wall, directions crossing | 3 | `Numeric` (gap 1) |
| plane × ellipsoid (the NURBS surface, `geometry.md` §3.8) | 2 | `Ellipse`: the plane pulled back to the unit sphere's frame, the circle there mapped back (gap 4 run 1) |
| ellipsoid × cylinder, sphere, ellipsoid or extrusion wall | 3 | `Numeric`, through the implicit equation; no per-pair code (gap 4 run 1) |
| ellipsoid × cone | 3 | `Numeric`, as above (gap 4 run 2) |
| plane × elliptic cone | 2 | `Ellipse` where the conic is closed; two rulings (`Line`) through the apex; parabola, hyperbola `Numeric` (gap 4 run 2) |
| elliptic cone × any curved surface | 3 | `Numeric`; two elliptic cones of one quadric are coincident (gap 4 run 2) |
| plane × elliptic torus | 3 | `Numeric` (gap 4 run 2) |
| one map's images of coaxial revolved surfaces (cylinder, cone, sphere, torus, circular or elliptic) | 2 | `Ellipse`s: the coaxial pair's circles mapped back, contacts included (`affine_coaxial_sections`, gap 4 run 2) |
| elliptic torus × any other curved surface | — | `unsupported surface pair (elliptic torus and …)` |

**Tangent sections (R3, 2026-12-17).** Where two surfaces are tangent along a
straight ruling, the ruling is a section edge like any other: clipped to both
faces and added as a line cut, so that both faces get the contact as an edge.
The cases: a plane parallel to a cylinder's axis at distance `r` (a plane face or
a flat wall), a plane parallel to an elliptical wall's direction touching its
ellipse, and two cylinders with parallel axes whose circles touch, externally or
one inside the other. Tangency is decided relative to the radius (the larger
radius, or the ellipse's larger semi-axis): a gap within `1e-9` of it
(`TANGENT_REL`, the threshold the "tangent plane touches" test already used).
Without the edge a face's classification sample can land on the contact (the
middle of a half cylinder's `u` range is its crown) and read `Inside`; with it,
the pieces either side are classified separately, and at reassembly the edge is
paired by §7.5. Where the contact is in the interior of the other face too (a
crown line on a flat back), the cut doesn't divide that face: it is dropped from
its arrangement as a dangling edge, and only the face it divides keeps it.

*Sections along an existing edge.* A coaxial section circle that runs along a
boundary edge of one face is not strictly inside that face, so clipping finds no
interval for it (a cone through a torus's equator circle, which is the edge
between the torus's two faces; the corner circle of a half torus on a tube, lying
on another cylinder of the tube's radius). The face's own edges along the circle
are attached as cuts to the other face wherever their midpoint is strictly
inside it: the other face is cut along the existing edge, and no second edge is
made.

*A cut that ends on another cut.* A tangent ruling of two parallel cylinders ends
on the circles their walls cut in the caps, at the point where those circles touch
the rim (an internally tangent cylinder). Before the boundaries are split at cut
endpoints, each cut is split at the end vertex of any other cut that lies inside
it (more than `1e-6` of its parameter span from its ends, within the vertex snap),
where the two share a face: the face's arrangement needs that vertex on both. The
pieces keep the cut's curve, faces and pcurves.

**A cut that ends at a corner (2026-12-24).** A section can end where both operands already
have a vertex: a unit box's corner (1, 0, 0) on the unit sphere's equator. Three rules make the
cut connect there:

- The operands' coincident vertices at the ends of the cuts are welded, and straight edges that
  then coincide become one, each keeping its place in its face's chart (a cylinder's seam stays
  at `u = 2 pi` on the second half). Vertices that no cut reaches are not welded: solids that
  only touch at a corner stay separate.
- A section tangent to the face's boundary at that corner meets it in a double root, which a
  search finds only to the square root of roundoff. When the end is within the vertex snap of a
  corner that lies on the section, the end is the section's parameter at the corner.
- Whether a point is a sphere's pole is decided from its latitude by `atan2`, which is exact to
  roundoff there; `asin(z / r)` is not.

**Exactness of the split result.** A curved face split by an SSI curve keeps
that curve as the new edge: no polyline edge may be created from an analytic
SSI. Where a pcurve has no authored form (the cylinder-side sinusoid above) only
the pcurve is sampled, with chord error bounded by `eps_rel · ref_scale`.

### 3.3 Edge–face and edge–edge intersection points

These points are **topologically essential**: they terminate new edges and let
the arrangement close. They are not optional extra data.

For each edge of A against each face of B whose boxes overlap (and vice versa):

- Solve `curve(t)` against the surface:
  - plane: `n·curve(t) = d` (line/bezier polynomial root; arc analytic).
  - cylinder: substitute the curve into the cylinder equation (quadratic for a
    line, higher degree for beziers; use root isolation).
  - extrusion: solve in the profile plane (2D ray/curve) then the height.
- Keep roots with `t` inside the edge’s range. Where a root is found by sign
  changes of a distance widened by a tolerance band, the band decides only
  *whether* the edge crosses; the point is the root of the raw distance. A
  bisection of the banded distance stops at the band's edge, which a shallow
  crossing moves along the edge by the band over the crossing angle's sine,
  off the exact line two planes meet in (2026-12-16).
- Keep only points whose pcurve lies inside the face domain (`pip2d`).
- Create a vertex at the point, snapped to an existing endpoint if within
  tolerance.

For edge–edge pairs, use closest-point solve for lines/arcs; for beziers, sample
and refine. A crossing point becomes a new vertex.

**Coplanar rims (2026-12-19).** An edge that lies in a plane face of the other operand
never changes sign against it, so the edge–face pass above finds nothing where the rims
of two coplanar faces (a flush cap, a shape stacked on another) cross in their common
plane. For each pair of planar faces, one of each operand, whose planes coincide, every
boundary edge of one is split:

- where it crosses a boundary edge of the other: seeds from the two edges' polylines
  in the plane (64 chords each), refined by Gauss–Newton on the exact curves, kept when
  the two points meet within 1e-9 of the edges' size;
- where an endpoint of the other edge lies on its interior (within the vertex snap).

Both kinds of point count only where the two edges cross transversally (the sine of the
angle between their tangents above 1e-4): a tangent contact (a circle inscribed in a
square) is a pinch, which `insert_touch_vertices` resolves after Phase 4. Two edges on
one carrier (equal rims, collinear sides: two or more of seven interior samples of one on
the other) overlap along a range and are split only at those endpoints, whatever their
tangents. A point within the snap of the edge's own end is that vertex, not a split;
and where an end of each edge lies at one point (two outlines sharing a corner) and the
edges cross transversally there, the two vertices are welded into one before the edges
are split, so the pieces of both operands that start at that corner share it — when the
two faces overlap with positive area (their footprints aren't `Touch`, §7.6): solids that
only touch at the corner (two cubes along an edge) stay separate solids (§7.4, scope).
Every rim piece then lies wholly inside or outside the other face, and the pieces of the
two operands meet at shared vertices (§7.4's identity), so the coplanar rim paths of
§7.6 and Phase 2 see whole pieces.

**Edges that cross off a common plane (2026-12-24).** The pass above is for two plane faces. A
rim can cross an edge of a face that isn't plane: a cylinder's base circle and a ball's
equator. For every pair of edges, one of each operand, of which one is a circular or
elliptical arc, the other is followed to where it meets the arc's plane; a point there within
the snap of the arc splits both. An edge that lies in that plane goes through the pass above.

**Edges that start on the surface (2026-12-24).** A distance within rounding (`1e-14` of the
coordinates' size) is zero: where an edge touches a surface to a high order its sign is noise.
An edge with an end on the surface is looked at by halves up to that end, since it can cross
again before the first sample. A sample exactly on the surface is a crossing only if the
distance changes sign around it.

## 4. Phase 2 — clip SSI to both face domains

An SSI curve is between **surfaces**; a face is a bounded subset. A real new edge
is a contiguous part of the SSI that lies inside **both** face domains at the same
time.

For an SSI curve candidate:

1. Build its pcurve on face A and on face B.
2. Sample the curve at an adaptive set of parameters (start with 32, bisect where
   inside/outside status changes).
3. At each sample, compute `inside_a = pip2d(pcurve_a(t), face_a)` and
   `inside_b = pip2d(pcurve_b(t), face_b)`.
   The samples also include a pair either side of each point where a
   boundary edge of one face crosses the other face's surface
   (`boundary_crossings`: sign changes of the signed distance along the edge,
   bisected; for an extrusion of a curved profile, the distance in the
   profile's plane to the profile's closest point). Every piece of the section
   inside both faces ends at such points, so a piece shorter than the sampling
   step is still found (2026-12-16). Where the surfaces only touch along the section, no edge
   crosses the other *surface*; the points where the faces' edges cross the section itself
   are samples too, and so are its passes by the faces' corners. A piece found only from these
   counts if its middle is strictly inside both faces: a line that touches a cap's rim is
   within the boundary's band for a short way (2026-12-24).
4. Keep only intervals where both are `Inside`. Treat `OnBoundary` as inside for
   clipping, but record it: an endpoint on the boundary is expected; a long
   stretch on the boundary signals coincidence and is deferred to Phase 4.5.
5. At each transition, bisect to the boundary parameter and, where possible,
   compute the exact intersection with the face boundary edge. Snap to an
   existing vertex within tolerance. A numeric branch that stops at a face
   boundary ends at the nearest boundary crossing (step 2) within
   `2e-3 · scale`: the polygon test leaves it up to its sagitta off. The crossings include the
   vertices of the faces' edges that lie on the other surface: an edge already split there
   has no sign change left (2026-12-24).
   The face's polygon for `pip2d` keeps a pcurve's end where it doesn't meet
   the next pcurve's start in uv (a cone's apex, between its two seams), so
   the gap is closed along the domain's singular side, not by a chord that
   cuts a wedge off the face (2026-12-16).
6. Split a closed SSI that lies entirely inside both faces into two edges at
   stable parameters (`t0` and the midpoint) so no edge has `v0 == v1`.

Each surviving interval becomes a new `Edge`:

- `curve3` = the SSI curve subrange,
- `v0`, `v1` = endpoint vertices (new or existing),
- one `CoEdge` per participating face, with pcurves on that face and the same
  `t0/t1`,
- orientation chosen so the two coedges are opposite.

Distinct SSI candidates that produce coincident endpoints MUST share the same
`VertexId` after snapping. Endpoint identity is by ID, not coordinate.

**Sections along an edge that exists (2026-12-24).** A section can run along an edge of either
operand: a cylinder's cap on another's wall, a ball's equator in a cap's plane.

- A cut may reuse an edge only while a face or another cut still has it. An edge that has been
  split is replaced by its pieces, also in the cuts made before the split.
- A section along a rim that is in pieces is cut at the rim's own vertices and joined to those
  pieces, not built again over them.
- At a cone's tip, a section takes the angle of its other end: a generator has one. In the
  face's chart the tip is a row of nodes, one per angle, as a ball's pole is.
- A trace on a ball that ends at a pole takes the angle it arrives at.

**Traced curves (2026-12-24).** The marcher that follows closed curves gives up at the first
open piece and leaves the pair to the branch marcher, which starts from the seeds. A seed on a
line already traced, not only near one of its points, is not traced again.

## 5. Phase 3 — split existing edges and build the uv arrangement

For each face receiving new edges or vertices on its boundary:

1. **Split existing edges at new vertices.** If a new vertex lies in the interior
   of an existing edge (parameter within tolerance of `t0/t1` is an endpoint, not
   a split), replace the edge with two edges:
   - new vertices only where needed;
   - two new `Edge`s with the same curve and split t-ranges;
   - update every coedge that referenced the old edge, in **all** incident faces.
2. **Snap.** Every new edge endpoint must coincide with an arrangement node:
   - an existing face vertex,
   - a new vertex on an existing edge (now split),
   - an endpoint of another new edge.
   Snap within `eps_rel * ref_scale`. A dangling endpoint is a bug: return
   `Topology("dangling SSI endpoint")`.
3. **Build the per-face half-edge graph in uv.** Nodes are the uv positions of
   the face’s vertices; half-edges are the face’s coedges plus one coedge per new
   edge on this face. Each half-edge stores its `(u,v)` start/end and a
   tangent direction at each end. Twin pairing is by underlying `EdgeId`.

The graph is now node-consistent: every edge ends at a node, and every node has
all incident half-edges.

## 6. Phase 4 — DCEL cycles to candidate faces

Work per face in its uv domain.

1. For each node, sort incident half-edges by outgoing tangent angle (CCW).
   Rays within `1e-9` rad of each other (`dcel::TANGENT_TIE`; cyclically, so `π`
   and `-π` are one direction) are curves tangent at the node, as a crescent's
   rim and hole are where they touch (R3, 2026-12-17). They are ordered at second
   order by their *bend*, `d × c / |c|²` with `d` the unit tangent and `c` the
   chord to the point `1e-3` of the edge's parameter range along it (about half
   the curvature in uv, positive turning left): the ray that turns left more
   comes later counter-clockwise.
2. Define `next(half_edge)` as the next outgoing half-edge clockwise from the
   twin around the end node. Walking `next` enumerates the cycles of the planar
   graph.
3. Enumerate every cycle not yet visited. A cycle with positive signed area is a
   **CCW outer boundary**; negative is a **CW hole boundary**.
4. For each CCW cycle, create a candidate face with:
   - the parent face’s surface,
   - the cycle as outer loop,
   - all CW cycles immediately contained in it as inner loops (assign each CW
     cycle to the smallest containing CCW cycle by point-in-polygon),
   - the parent face id as a transient tag.
5. Keep a candidate only if an interior uv point of the cycle is inside the
   **original** face domain (`pip2d` against the parent’s original loops). This
   discards cells that lie in holes or outside the face.
6. Orientation: outer loops CCW, inner loops CW, as constructed. Do not flip.

The number of candidates is typically small (2–5 per affected face). The
arrangement is transient; candidate parent tags are discarded after Phase 5.

## 7. Phase 4.5 — coincident faces

Coincidence is recognized numerically, resolved by rule. Compare **outward**
normals (surface normal adjusted by face sense), not raw surface normals.

Two faces are coincident when:

- their surfaces coincide within tolerance (same plane, same cylinder, same
  extrusion profile/height, or same sphere/cone parameters), and
- their domains overlap with positive area.

Determine `aligned` (outward normals point the same way) or `anti_aligned`.

### 7.1 Rules

The rules are stated as set algebra on the members’ **outlines** in the shared
surface, where `A_outline` / `B_outline` mean the footprint of the face’s
domain on that surface (holes subtracted). Exact coincidence, where the outlines
are identical or one contains the other, is the special case that collapses to
keep-one-and-drop-the-other. Partial overlap is defined by the same rules; see
§7.3 for how the merged region is built.

| Operation | Relation | Result on the shared surface |
|---|---|---|
| difference A−B | aligned | `A_outline \ B_outline`: B’s patch is removed; A keeps the part not covered by B, whose inner boundary becomes a hole. No new curve is invented: the inner boundary is B’s outline, which in the flush case is the same geometry the SSI/edge pipeline produces. |
| difference A−B | anti-aligned | `A_outline`: A unchanged at the shared patch (touching only); B’s patch removed. |
| union A∪B | aligned | `A_outline ∪ B_outline`: one merged face; partially overlapping members collapse into a single patch. |
| union A∪B | anti-aligned | `A_outline △ B_outline`: the contact region becomes interior and is removed from both. |
| intersection A∩B | aligned | `A_outline ∩ B_outline`: keep the shared patch once, with the surviving face’s orientation; do not duplicate. |
| intersection A∩B | anti-aligned | `∅`: contact only. The two solids lie on opposite sides of the plane, so the overlap there has zero volume and must not be emitted as a face. |

Notes:

- Containment needs no special case. If B is entirely inside A, the merged
  outline is A’s, and B’s non-coincident faces are discarded by classification
  in Phase 5.
- Planar groups are always resolvable, so `Unsupported` is no longer a legal
  outcome for them.
- An anti-aligned intersection group contributes no face. If the solids only
  touch, the whole result is empty and Phase 6 emits an empty solid set; that is
  not an error.
- Coincident groups whose outline has **curves**, or that lie on a cylinder,
  cone or sphere, are resolved by whole-outline rules rather than outline
  algebra (§7.6).
- **Crossings at a sample.** An edge-face crossing is a sign change of the signed distance to the
  face's plane; a circle that crosses a plane exactly at its middle sample (a disc centred on a wall)
  has a zero there and no sign change, so the zero counts once, when the nearest non-zero samples on
  its two sides differ (a touch, or an edge lying in the plane, is not a crossing).
- **Cell rule.** The outline algebra treats each member face as wholly outside
  the other solid wherever it leaves the other face's outline. That fails when
  the face crosses the other solid's interior elsewhere (an L-shaped solid minus
  a half-space flush with its inner wall: the cutter's face is far larger than
  the wall it is flush with) or when the other operand has several faces in the
  plane. Such groups, and every coplanar pair with a curved outline that overlaps
  only partly, skip the merge: both faces are split by the cuts that the other
  operand's walls already make in them, so each cell lies wholly on or off the
  other face. A cell on the other face follows the §7.1 table (union/intersection,
  aligned: A's copy is kept and B's dropped; difference, anti-aligned: A's kept,
  B's dropped; the other combinations drop both); a cell off it is classified
  against the other solid like any other cell. Coincident corners of the two
  operands are welded to one vertex and duplicate straight edges between them to
  one edge, so the faces of both operands share the edges along the outline. The same rule applies to
  a pair with a curved outline when one outline lies inside the other but one of the faces also crosses
  the other solid's interior outside the overlap (a cutter flush with a partial sweep's end cap that cuts
  through the rest of it): `remainder_inside_other` decides, the faces are then not skipped whole.
- **Abutting faces.** Two aligned coplanar faces that only share a border are merged whole when the
  solids also share a coplanar patch, but not if either face runs into the other solid
  (`remainder_inside_other`) or is resolved against another face as well: a merge takes each of its
  faces whole. Then both stay, are cut, and each cell is classified by itself.
- **A merged face is larger than the wall it came from.** The surface it keeps is one operand's
  straight extrusion wall, whose profile segment and height are that wall's. Such a wall is a plane,
  bounded by the face's outline alone: a ray that classifies a point must not stop at the segment or
  the height, or it passes through the part of the face beyond them.
- The outline algebra asks on which side of each edge the result lies at a point beside the edge's
  middle. The point is nearer to the edge than any other edge is: two outlines can run closer to each
  other than any fixed step.
- The reference cases for partial overlap are the overlapping-cube union and
  intersection in `acceptance.md` §8.

### 7.6 Curved outlines and coincident quadrics

Implemented for faces that are not straight-outlined planes (the straight case
is §7.3). Each coincident pair is classified by footprint: `Touch` (no common
area), `BInA`, `AInB`, `Equal`, or `Partial`, from samples of the boundaries
(finely sampled along curves; the periodic images of an angular `u` are tried).
The §7.1 table is then applied as rules on candidate regions of the split faces:

| Operation | Relation | Rule |
|---|---|---|
| union | anti-aligned | the overlap is removed from both: `BInA` skips B's face and drops A's region under it, `AInB` the reverse, `Equal` skips both |
| intersection | anti-aligned | both faces are skipped |
| difference | anti-aligned | A's face is kept whole (its region on B's face is kept without classification), B's face is skipped |
| union, intersection | aligned | the overlap is kept once: A's region on B's face is kept without classification, B's face is skipped (`AInB`: the reverse) |
| difference | aligned | A's region on B's face is dropped, B's face is skipped (the flush-tool rule) |

An `Equal` touching union first **welds** the two solids' rim edges: vertices
are merged and the other solid's wall coedges are re-pointed to the first
solid's edges, with traces recomputed in the edge's own parameter. A `BInA` or
`AInB` touching union welds the rim pieces the two faces share and leaves the rest
(2026-12-19): a tube stacked on a cylinder of its outer radius loses the contact
annulus from both faces, and the outer rim, one circle, is then one edge between the
two walls; the tube's inner rim stays its own, between its wall and what is left of
the cylinder's top. Faces on the
*same quadric* (cylinder: same axis line and radius; sphere: same centre and
radius; cone: same apex, axis and half-angle; and, since 2026-12-19, two quadratic or
cubic extrusion walls swept along parallel directions from the same Bézier, its control
points in the same order once moved along the direction onto one plane) have no
transversal intersection
and no SSI cut; because the other operand's caps cut both faces along each
other's boundary, a partial overlap on a quadric is resolved too (A keeps the
overlap, B's copy is dropped). Identical operands, coaxial equal-radius
cylinders that are longer, shorter or cover a sub-range, and end-to-end contact
all follow. A Bézier rim's trace on a plane is the Bézier of its control points'
images, and on a wall swept from the same Bézier the straight line `(t, h)` of the wall's
uv (checked at samples against the rim), both at the edge's own parameter: welding the
rims of a Bézier extrusion stacked on itself needs them.

Tangent contact (a line or a point) is not a cut. A classification sample that
lies on the other solid's boundary is replaced by another point of its region
(off-centre points rank after centred ones), and only an unrecoverable region is
an error. The *result* of an internally tangent cylinder in a difference or union is
a pinched face / a solid that touches itself along a line and is not supported.
Unsupported: placements through a seam or join vertex, and pinched results. A
partial overlap of two coplanar faces with curved outlines (`boss` partly beyond
the plate edge) is resolved by the cell rule of §7.1 (2026-11-26,
`tests/test_coincident.py`, `tests/test_coincident_partial.py`).

**Flush and stacked rims (2026-12-19).** A plane face that holds a rim of the other
operand's wall (a cap flush with it, a shape stacked on it) gets that rim as its cut,
never a new section curve: the rim's edges, split by §3.3's coplanar rim points, are
attached to the plane face where they lie inside it (on or inside its outline), each with
an exact pcurve in the plane's uv — the image of an arc, an ellipse, a line, or a
quadratic or cubic Bézier (the Bézier of its control points' images, the plane's uv being
affine, at the edge's own parameter). A Bézier wall's plane section is otherwise clipped
by bisection against both faces; along the wall's own rim no point is strictly inside
both, and the clip ended outside the plane face. Likewise a plane's exact section of an
elliptic wall that is a rim of the plane face itself (two mapped tubes on one wall: A's
top crosses B's inner wall along A's inner rim) is that rim's edges, attached to the wall
where they run through it; clipped against the plane face, whose boundary is the same
ellipse, it flickered in and out along the boundary's chords.

### 7.2 Dice flush case

The important Tier 1 instance: cube top face (outward +z) and the subtractor
glyph’s top cap (outward +z) are **coincident and aligned**. Difference destroys
the shared patch:

- the glyph top cap is removed;
- the cube top face keeps its outer boundary and gains the glyph outline as an
  **inner loop** (the hole);
- the glyph side walls and bottom cap are inside the cube and are kept, reversed
  (outward normals point into the cavity);
- no thin sliver face remains between the cap and the cube top.

The glyph outline inner loop comes from the SSI/edge pipeline: the side walls
meet the top plane exactly along the outline. Phase 4.5 only decides the fate of
the coincident cap; it does not invent the hole boundary.

Implementation detail for this degenerate-but-required case: the SSI lies on the
**top boundary edge** of each ruled side face, not in its interior. Do not
create
a duplicate edge. Reuse the existing outline edge and add a coedge for the cube
top face to it; the top cap already has its own coedge on that edge. Phase 4.5
then removes the top-cap face and its coedges. After removal the edge has exactly
two coedges — cube top face and ruled side face — so the manifold invariant is
restored. If instead a duplicate edge is created, the result has three coedges
per outline edge and is invalid; treat that as a bug in Phase 2/4.5.

For a poke-through subtractor (glyph top above the cube top), there is no
coincidence: the top cap is outside the cube and is discarded by classification;
the side walls are split at the top plane; the cube top face gets the outline as
an inner loop from the split.

This is the contained-outline instance of the §7.1 difference row
(`B_outline ⊂ A_outline`); the inner loop is `A_outline \ B_outline`.

### 7.3 Coplanar groups and outline algebra

A **coplanar group** is the set of faces of A and B whose surfaces coincide
within tolerance and whose domains share positive area. Groups are formed per
coincident surface and may contain partially overlapping members; a face joins
at most one group per operation.

Resolve each group as one 2D problem in that surface’s parameter space:

1. Project every loop of every member face into the surface’s `uv` frame as a
   closed chain. Outer loops add area; inner loops subtract it.
2. Form the region implied by the operation and relation using the §7.1 algebra:
   union, intersection, or difference of the members’ outlines.
3. Emit **at most one** face per group from that region: outer loops CCW, inner
   loops CW, face sense taken from the surviving member’s outward normal. Drop
   every original member face and its coedges.
4. Never duplicate a patch: after the pass each boundary edge carries exactly
   two coedges.

Boundary provenance is the delicate part. The merged region’s boundary is made
of pieces of the members’ original edges. Where two outlines cross, the crossing
vertex is computed **once in the group’s `uv` frame** (2D segment/curve
intersection) and shared by every incident loop; the corresponding edge is split
at that vertex so the adjacent, non-coplanar face keeps referring to the same
edge and vertex. Because both outlines live in one plane, this split does not
need 3D vertex snapping: the two faces’ boundary curves are already `pcurve`s,
and the crossing is exact in `uv`.

Ordering within the pipeline: the group pass sits between Phase 4 (cycles) and
Phase 5 (classification), replacing the face-level keep/drop of the original
Phase 4.5. Members’ non-coincident neighbours are untouched and still classified
by PIS.

Reference checks for a 2D implementation, before any 3D wiring: two unit squares
offset by half a side in `u`, treated as **aligned** members — union area `1.5`,
intersection `0.5`, difference `0.5` (`A` minus `B`, the left half only),
symmetric difference `1.0`, all with outer loops CCW. For the same squares treated as
**anti-aligned**, the intersection group must emit no face at all (area `0`),
while union and difference behave as the table states.

### 7.4 Patch identity

Resolving a coplanar group means agreeing which vertex and which edge each
boundary piece is, across two operands that were built independently. Identity
is decided **once, up front**, in a table owned by the group pass. Nothing is
reconciled afterwards: no post-hoc vertex snapping and no edge merge pass.

Invariants:

1. **One vertex per point.** Vertices are interned by 3D position within
   tolerance, so a crossing point contributed by one operand and a corner
   contributed by the other are the same vertex.
2. **One edge per vertex pair.** A boundary segment is interned by its unordered
   vertex pair, so an overlapping rim piece supplied by both operands is one
   edge, and the faces on both sides of it share that edge.
3. **Splits are planned, not discovered.** Member edges are registered together
   with the crossings already computed for the group, producing one table edge
   per piece with its exact parameter range. The b-rep edges are split once,
   from that plan.
4. **Provenance, not pcurves.** A table edge records the b-rep edge and its
   parameter range. Its pcurve on the emitted face is *derived at emission* by
   projecting the edge's curve onto the face's surface over the curve’s **full
   parameter domain**. No pcurve is stored in the table.

Why the full domain matters: `split_edges` gives sub-edges the parent curve and
a sub-range of its parameters, and reuses the parent pcurve. A pcurve built from
the sub-edge’s endpoints is therefore inconsistent with `curve3.eval(t)`.

**Scope of identity.** These invariants govern the members of a group that is
being replaced by a merged face. Coincident geometry belonging to solids that
the operation keeps separate is expected and must **not** be unified: each solid
retains its own vertex and edge objects even where they occupy the same
position. Unifying across solids would break the one-solid-one-DCEL guarantee
(see §7.5).

Scope and extension:

- Tier 2 resolves **planar** groups whose member boundaries are straight lines.
  Groups with curved boundaries keep the Phase 4.5 keep/drop rule.
- Supporting curved coincident surfaces later does **not** change invariants
  1–4. It needs: (a) a surface `uv` map, including a period for wrapping
  parameters; (b) seam handling, either by requiring members to be split at the
  seam or by a periodic arrangement; (c) polyline sampling of curved boundary
  segments for the topology decision, with crossings refined against the exact
  curve.
- Because identity is keyed on 3D points and on edge provenance, the table
  itself survives that extension unchanged. Storing pcurves in the table would
  break that and force a rework.

### 7.5 Degenerate contact

Two solids may meet in a set of dimension lower than a face: along a curve, or at
a single vertex. Such contact carries no volume, so it is not an intersection and
it removes nothing under difference.

The rule is chosen by the **dimension of the contact set** `A ∩ B`:

| Dimension of A ∩ B | Rule |
|---|---|
| 3 (positive volume) | ordinary boolean (§3–§6) |
| 2 (positive-area coincident patch) | §7.1, merged or kept/dropped by relation |
| ≤ 1 (curve or point) | this section: the operands stay separate |

For dimension ≤ 1:

| Operation | Result |
|---|---|
| intersection A∩B | empty; if that is the only contact, the result is empty |
| difference A−B | `A` unchanged; likewise `B−A` |
| union A∪B | the operands remain **separate solids** in the result set |

Rationale: a b-rep solid satisfies the DCEL invariants — every edge has exactly
two coedges and every vertex has a manifold link. At a curve contact four faces
meet along the shared line, and at a vertex contact six meet at the point, so a
single solid cannot represent the union. Representing it as two solids is the
manifold-preserving answer, not a limitation to be worked around.

Face contact (dimension 2) is different: the shared patch becomes interior and
the result may be one manifold solid (§7.1), which is why the rule above is stated
by dimension of contact rather than as “any touching”.

**How the dimension ≤ 1 case is realised.** No separate detection pass is
required. The predicate is the normative characterisation; the outcome follows
from two local rules that are each independently justified:

1. **A cut lying on a face’s own boundary contributes no split.** It cannot
   divide that face; the split belongs to the neighbouring face’s arrangement.
   (Cuts that terminate on a rim are otherwise a source of dangling edges.)
2. **Classification keeps or drops on strict `Inside` only.** `OnBoundary` is
   never treated as a witness of overlap. A sample that lands on the boundary
   means the arrangement did not separate the cells and is an error, not a
   verdict.

With these, curve and vertex contact produce no cuts at all: intersection finds
no interior witness and is empty, difference keeps every face of the minuend,
and union keeps every face of both operands — which share no b-rep edge, so
reassembly yields two components, each watertight.

**Identity.** Coincident geometry across solids that stay separate must not be
unified (§7.4). The same holds for a single solid that curves round and touches
itself: the touch keeps two distinct face and edge objects, each edge still
carrying two coedges, so the data structure remains valid even though the point
set is non-manifold there. Splitting such a solid into separate shells is not
attempted; which side of the touch would form a component is an arbitrary choice.

**Contact made by the operation (R2, decided 2026-12-16).** The operation's own
cuts can create a contact of dimension ≤ 1. A difference can leave two pieces,
or one piece and itself, touching along a curve, and a tangent section can cut
the other operand's face along a curve that is also an edge. The result is
still manifold solids that share geometry but not topology. An edge used by 2k
kept faces is split into k edges. The faces are sorted by angle about the edge,
and each neighbouring pair that bounds the same material keeps one edge with
its own vertices. Loops of one face that touch at a point each get a vertex
there: distinct objects at the same position. Pieces that end up connected only
through such a contact are separate solids; otherwise the solid touches itself,
as above. Where the faces around an edge can't be paired unambiguously, for
example two faces tangent along the contact, the operation fails with the named
error "non-manifold result", giving the contact's location and faces. A
non-manifold contact never surfaces as "open result". Edges with more than two
coedges are not representable and never appear in a result
(`notes/r2-non-manifold-options.md`).

*The pairing rule* (done at reassembly, before the coedge-count check). At the
edge's parameter midpoint `p`, with `t` the edge's forward tangent, each kept
face's direction into the face is `d = n × t_c`: `n` its outward normal and
`t_c` its coedge's direction of travel. The faces are sorted by the angle of `d`
about `t`. With this `d`, a face's material lies toward increasing angle exactly
when its coedge is `Reverse`; so the orientations must alternate around the
edge, and each `Reverse` coedge pairs with the next `Forward` one, the two faces
bounding one wedge of material. The first pair keeps the edge and each other
pair gets a copy of it (same curve and parameters). Then, at each end vertex of
a split edge, the edges there are grouped into fans (two edges meeting at a
corner of one face are in one fan), and every fan after the first gets its own
vertex at the same point. Faces that leave the edge within 1e-6 rad of each
other (tangent along the contact, as a torus standing on a plane) are ordered
at second order: by the angle about `t` of the point a step `δ` into each face
(`p + δ·d` projected onto the face's surface), `δ` being 1e-3 of the edge's
reach from `p`. The fallback applies when a face has no direction or no such
point there, when the orientations don't alternate, or when two faces still
tie within 1e-7 rad at second order.

*Loops that touch.* (Since R3, 2026-12-17, the case that motivated this, a
cylinder internally tangent to another, no longer reaches it: the tangent ruling
of the two walls is a section edge (§3.2), so each cap is cut at the touch point
and is a figure eight whose two visits are in different fans, which meshes. The
rule stays for loops that touch without a tangent section.) Before the pairing,
every face with two or more loops is
searched for a point where an edge of one loop comes within 1e-9 of the face's
size of an edge of another, inside both edges (away from their ends). Both
edges are split there, each with a new vertex on its own curve, in every kept
face that uses them. The mesher accepts boundary segments, of one loop or two,
that meet only at coincident but distinct vertices (`meshing-export.md`
§4); nothing else in its loop checks changes. A face whose two loops meet that
way is valid b-rep and exports, but meshing it needs a zero-area triangle
across the touch (the region passes the point twice, through two vertices),
which the mesher doesn't make: such a face doesn't mesh yet. A figure-eight
loop whose two visits are in different fans (kind 2) meshes.

*A loop that touches itself* (G-8, 2026-12-18). The same search covers two edges
of one loop that share no vertex. There both are split through **one** new
vertex, not two: the loop becomes a figure eight that visits it twice, each
lobe's corner bounded by one half of each edge, which meshes. Two coincident
vertices would leave each lobe's corner between two of them, which needs a
zero-area triangle. The case: a cylinder of radius 0.5 stood on a unit box;
its bottom circle is inscribed in the box's top square, and the square minus the
disc is pinched at the tangent points.

*Slits* (G-8, 2026-12-18). An inner loop that runs along each of its edges once
each way encloses nothing: it is left where a section along an existing edge
ends inside a face (a prism's flat wall standing on a cap, its bottom edge
inside the cap's outline). Before the pairing, such a loop is dropped from its
face, unless another kept face uses one of its edges.

## 8. Phase 5 — classification

Each candidate face has a parent tag: “on A’s boundary” or “on B’s boundary”.
Choose an interior sample point and decide whether it is inside the **other**
solid.

### 8.1 Interior sample

In the candidate’s uv loops:

1. Pick a scanline `v` that does not pass through any vertex.
2. Compute all intersections of the scanline with the loops.
3. Sort them; pick the midpoint of an interval whose parity is inside
   (even-odd), with a margin from the boundary.
4. Map `(u,v)` to 3D through the surface.
5. Reject a sample closer than `eps_rel * ref_scale` to any loop; try another
   scanline. If no sample is found, return `Degenerate`.

### 8.2 Point-in-solid

`pis(point, solid, tol) -> Containment` is trinary. It is specified in §10 below
(implemented in `pis.rs`). For classification:

- The sample is an interior point of a split face on one solid’s boundary, so a
  correct split guarantees it is not on the other solid’s boundary.
- `OnBoundary` is a **bug signal** (missed split or missed coincidence). In
  debug, assert. In release, perturb the sample and retry once; if it still
  returns `OnBoundary`, return `Topology("classification sample on boundary")`.

### 8.3 Keep table

Let `in_b` mean the A-candidate sample is inside B; `in_a` mean the B-candidate
sample is inside A.

| Operation | Keep A faces | Keep B faces |
|---|---|---|
| difference A−B | outside B | inside A, **reversed** |
| union A∪B | outside B | outside A |
| intersection A∩B | inside B | inside A |

“Reversed” means negate the face sense (or reverse the loop winding) so the
surviving B face’s outward normal points out of the result. For difference, B
faces inside A become cavity walls.

Coincident patches resolved in Phase 4.5 are removed from the candidate set
before this table is applied.

### 8.4 Per-candidate vs topological propagation

Tier 1 REQUIRES per-candidate PIS classification: simple and correct. Tier 2
SHOULD add topological propagation as an optimization/robustness upgrade: within
a connected component of split sub-faces, classify one seed and flood-fill
across new edges (status flips across SSI edges, does not flip across original
edges). The public result must be identical; propagation is an implementation
detail.

## 9. Phase 6 — shell reassembly

0. **Weld edges in one place (2026-12-24).** Two faces that only touch leave no section, so an
   edge of one operand can lie along an edge of the other with nothing to make them one (a dome
   on a rod of its radius). Before step 2, two edges that each lack a partner and have the same
   ends and the same middle, within the snap, become one edge. Then a loop that walks an edge
   out and straight back, where no other face uses it, loses it: it bounds nothing. Before step
   5, a cavity whose rim lies along edges of the outer shell is joined to it there, and the
   solid is assembled again: a cone cut from the ball it is inscribed in leaves two pieces that
   meet in a circle, not a ball with a cavity.
1. Collect all surviving faces. Build `edge -> coedges` over the result.
2. Every edge MUST have exactly two coedges. More or fewer is
   `Topology("open result")`; report the edge and the operation.
3. Treat each face as a node and each shared edge as an adjacency edge. Find
   connected components. Each component is a **shell**.
4. For each shell, compute its signed volume (a coarse triangulation is enough
   for the sign, taken from the shell's own centre: from a far origin the error grows with
   the distance and can turn a small curved solid into a void, 2026-12-24):
   - positive → outer shell,
   - negative → inner shell (void boundary).
5. For each inner shell, find the outer shell that contains a sample point of the
   inner shell. Assign it as a void of that solid. The containment is by point-in-solid (§10),
   not by bounding boxes: a tilted ball's is a little small, and a cavity was dropped without
   an error (2026-12-24).
6. Emit one `Solid` per outer shell, with its assigned inner shells. The result
   `SolidSet` may contain zero, one, or many solids.
7. Set `source_csg_id` from the boolean node’s provenance.

A difference that cuts one solid into two produces two outer shells and therefore
two solids — this is required in Tier 2 and exercised by the “cylinder cut in two
by a thin block” acceptance case.

## 10. PIS — point-in-solid

```rust
pub fn classify(point: Point3, model: &Context, solid: SolidId,
                tol: &Tolerance) -> Result<Containment, JefScadError>;
pub fn contains(point: Point3, model: &Context, solid: SolidId,
                tol: &Tolerance) -> bool;
```

### 10.1 On-boundary first

For each face of the solid:

- compute the closest point on the face’s surface to `point`;
- if distance <= `eps_rel * ref_scale`, check that the closest point lies inside
  the face domain (`pip2d` in uv);
- if both, return `OnBoundary`.

`ref_scale` = solid bbox diagonal. This check is exact enough for selection and
user queries; classification’s assertion relies on it.

### 10.2 Ray casting

- Direction sequence (deterministic):
  `[(1, √2, √3), (1, -√2, √3), (-1, √2, -√3), (-1, -√2, -√3),
    (√3, 1, √2), (-√3, 1, -√2), (√2, -√3, 1), (-√2, -√3, -1)]`,
  each normalized.
- For each direction, intersect the ray with every face:
  - ray–plane: `t = (d - n·o)/(n·dir)`; reject near-parallel.
  - ray–cylinder: quadratic in `t`; keep hits on the correct axial range.
  - ray–extrusion: project the ray and profile into the plane perpendicular to
    `dir`; solve the 2D ray–profile intersection, then compute the height; keep
    `height ∈ [0, H]`.
  - ray–cone/sphere: quadratic.
  - Keep a hit only if its `(u,v)` is inside the face domain.
- Deduplicate hits at the same 3D point within tolerance (edge/vertex crossings
  produce duplicates). Count unique hits.
- Degeneracy: a hit within tolerance of a face boundary edge or vertex, two hits
  within tolerance of each other, or a tangent hit (discriminant near zero).
  Retry the next direction.
- A hit counts as near a rim within the band that a curved outline's polygon is given (1e-4 of
  the face): two hits within 1e-3 of the solid's size (`RIM_HIT_REL`), or one hit in the band,
  can be one crossing seen on two faces, or a miss seen on one. Such a ray is used only if no
  other one is clear (2026-12-24).
- Odd unique crossings → `Inside`, even → `Outside`.
- All eight directions degenerate → `Degenerate("pis: no non-degenerate ray")`.

Tier 1 needs only ray–plane and ray–extrusion. Tier 2 adds cylinder/cone/sphere.

## 11. Degeneracy and retry policy

- **Tangent SSI** (the surfaces touch without crossing): treat as non-crossing.
  Insert no new vertex and no split. This is conservative and avoids phantom
  topology.
- **Near-coincident entities** (within tolerance): snap to one entity before
  creating topology. Use `ref_scale` from the local feature, never raw
  coordinates.
- **Classification on-boundary**: bug signal; perturb and retry once, then error.
- **Ambiguous angular ordering** in the DCEL: merge geometrically identical
  half-edges; otherwise error rather than pick arbitrarily.
- Every retry sequence is deterministic. No PRNG.

### 11.1 Scale invariance

A boolean MUST be invariant to the units of the model: the result for operands
scaled by `s` is the result for the original operands scaled by `s`, with
identical topology (face, edge and solid counts) and volumes scaling as `s³`.
This holds over every scale at which the geometry is representable. The
reference implementation validates: planar and extruded solids from 1e-10 to
1e10 (octahedron with eight square engravings), eight glyph labels from 1e-8 to
1e8, and curved booleans (plane/cylinder, cylinder/cylinder, sphere/sphere) from
1e-6 to 1e6, with one documented exception (see `notes/tolerance-audit.md`).

Rules that keep this true:

- A tolerance is always `eps_rel × (a length scale of the geometry it
  compares)`. Use the scene or face bounding-box diagonal, an edge length, or
  the magnitude of the coordinates involved. Never `max(scale, 1.0)`; the only
  floor allowed is a value far below any physical length that merely prevents a
  zero scale (`tolerance::MIN_SCALE`).
- Thresholds on areas scale as the square of such a length.
- Dimensionless quantities (angles, cosines against unit normals, normalized
  parameters) keep fixed thresholds.
- A point may only be tested against a face's loops in that face's **natural**
  uv. Planar ruled faces (line extrusions) are planes for SSI, but their
  natural `u` is the normalized segment parameter, not a world distance;
  mixing the plane-frame uv with natural-uv contours silently accepts points far
  outside the face.
- Parameter spaces are anisotropic (an extrusion wall has `u` in `[0, 1]` and
  `v` in model units; a cylinder `u` in radians and `v` in model units), so a
  uv tolerance is per axis: contours and query points are mapped to the unit
  square by the contours' own extent along each axis before any distance or
  parallel test (`pip2d::classify_sampled`), and uv area tolerances are
  fractions of the uv bounding-box *area*. An angle or a normalized parameter is
  never used as a 3D length: seed spacing, snap distances and step sizes come
  from 3D sizes (face or surface bounding boxes, radii). For a section of two
  faces that size is the box the two faces *share* (the section lies in
  both), not the box around both: a long face must not make the section's
  seeds "covered" by its first branch (2026-12-16).
- Thresholds on dimensionless quantities (for example `|n_a x n_b|` of unit
  normals, used to detect singular SSI crossings) are fixed numbers, never
  multiplied by a length scale. Polynomial root finding normalises by the
  invariant combinations (`b^2`, `4ac` for a quadratic), not by a single scale.
- Tool geometry authored by helpers (for example the overcut that keeps an
  engraving tool's cap off the die face) must be relative to the cut, not a
  fixed length.
- A difference must not silently do nothing. If the subtrahend has a vertex
  strictly inside the minuend, the result must differ from the minuend in
  (faces, edges, solids); otherwise the operation fails with an error naming
  the operands. Touching, tangent, outside and containing tools never trigger
  it. The check is not applied to intersections, which can legitimately keep
  the face count of an operand.
- A cut that runs entirely along straight boundary edges of the face it is
  assigned to (for example a tool wall whose end sits within roundoff of the
  other solid's face) carries no information and is ignored; a coincident
  duplicate half-edge breaks cycle enumeration.

Test: `tests/test_scale_robust.py` runs the same engravings at scales
1 … 100 (and 1e-6 … 1e4) and compares topology and volume.

## 12. Required acceptance cases

Volumes are analytic oracles; the mesh-based measurement is in `acceptance.md`.

1. **Cube − box (planar, poke-through).** Cube 20³, box 5×5×10 centered on the
   top face, sunk 5 into the cube. Removed volume 125.
2. **Cube − rotated box.** Same, box rotated by π/6 rad about z. Exercises
   non-parallel plane–plane SSI.
3. **Cube − glyph extrusion (poke-through).** Glyph outline entirely inside the
   top face, subtractor top above the cube. Removed volume = footprint area ×
   depth. The top face becomes a face with an inner loop.
4. **Cube − glyph extrusion (flush/coincident).** Glyph top exactly flush with
   the cube top. Phase 4.5 destroys the shared patch; no sliver; volume as above.
5. **Cube − cylinder (Tier 2).** Cylinder r=3 through the top, depth 5. Removed
   volume 45π.
6. **Cylinder cut in two (Tier 2).** Cylinder r=5, h=20 centered at origin,
   subtract a block −1 ≤ z ≤ 1. Result: two solids; volumes sum to 500π − 50π.

7. **Scale-invariant engraving.** An octahedron with vertices at ±s on the axes
   and eight engraved glyph labels, for s from 1e-4 to 1e4, is a watertight
   manifold with identical topology and volume ∝ s³; the unit-scale case is
   `tests/test_unit_scale_d8.py`.

Cases 1–4 MUST be green for Tier 1; case 5 for Tier 2; case 6 for Tier 2’s
multi-solid requirement.
