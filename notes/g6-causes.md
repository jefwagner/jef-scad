# G-6's causes (2026-12-19, step 1 of `goal-2026-12-19-g6-flush-faces`)

G-6 is 673 `other` cells at the base (`notes/g6-flush-faces-base.md`): flush (`coincident`)
or stacked (`touch`, and 9 `equal-radii:scale`) faces with curved outlines. Grouped by
root cause, not by message: each cell was run, its failure read, and a prototype of each
fix was run over all 204 groups holding a G-6 or G-7 cell (810 cells), separately and
together, to see which cells each cause holds. No cell that passed at the base failed
under either prototype.

| # | Cause | Cells it alone fixes | Messages at the base |
|---|---|---|---|
| 1 | coplanar rims are not split where they cross | 284 | cut pcurve leaves its face uv domain; open result (plane, wall, cylinder, cone, elliptic cone); classification sample on the boundary; edge endpoints off its vertices |
| 2 | a flush Bézier rim is rebuilt as a sampled cut | 162 | cut pcurve leaves its face uv domain; open result; classification sample on the boundary |
| 1 + 2 | both | 637 (210 of them need both) | all of the above |
| 3 | a stacked ring's equal outer rim is not welded (union only) | 18 left | open result: edge has 1 coedges (cylinder / mapped wall) |
| 4 | stacked quadratic on cubic: the outlines share their corners | 9 left | open result (union); mesh vertex is isolated (both differences) |
| 5 | mapped revolves' coincident walls: plane cuts come out as sampled pieces | 9 left | open result: edge has 1 coedges (plane / wall) |

Causes 1 and 2 together reach the gate: other placements 2783 + 637 = 3420 of 3498
(97.8%, the gate is 3324). Causes 3 to 5 are the stretch, 36 cells.

## 1. Coplanar rims aren't split where they cross (fix first: every one of the 637 needs it or cause 2)

Two faces in one plane, one of each operand (flush bottoms, or B's bottom on A's top), have
rims that cross in that plane. Phase 1 splits an edge only where it crosses a *plane* face
(`edge_face_intersections`: a sign change of the distance to the plane); an edge lying in
the plane never changes sign, and spec §3.3's edge-edge points were never implemented. So
each rim stays whole: a half-circle of B's bottom rim runs partly inside and partly outside
A's bottom, is attached to A's bottom face whole as a coincident rim, and its pcurve leaves
the face ("cut pcurve leaves its face uv domain"), or the pieces on the two sides end at
different vertices ("open result", "edge endpoints do not match its vertices").

Minimal case: two cylinders (radius 0.5, height 1) with their bottoms flush, B moved by
(0.17, 0.11): `cylinder:cylinder:*:coincident:none`, all four ops, at scales 1e-3, 1, 1e3
(the twin under `scale` fails "open result" on the elliptic walls, for the same reason).
`JEF_DEBUG_EDGES` shows no split at all; the rims cross at (-0.181, 0.466, -0.5) and
(0.351, -0.356, -0.5).

Fix: an in-plane edge-edge pass in Phase 1. For each coplanar pair of planar faces, one of
each operand, every boundary edge of one is split where it crosses a boundary edge of the
other (polyline seeds refined on the exact curves), and where an endpoint of one lies on
the other's interior. Edges on one carrier (equal rims, collinear sides) overlap along a
range and are split only at their endpoints. The existing rim paths (`rim_edges_on_ellipse`,
`attach_coplanar_boundary_edges`, the on-rim branch of `plane_cylinder_cuts`) then see
pieces wholly inside or outside the other face, with shared vertices.

## 2. A flush Bézier rim is rebuilt as a sampled cut

A quadratic or cubic extrusion wall whose rim lies in the other operand's plane
(`box:ex-cubic:*:coincident:*`, `ex-line:ex-quad:*:touch:*`): `plane_extrusion_cuts` treats
the plane as a transversal section and clips the profile against both faces by bisection.
Along the wall's own rim the strict test (inside both faces) is never true, so the clip's
end is the outer edge of the tolerance band, just outside the plane face: "cut pcurve leaves
its face uv domain" at sample 16/16, uv (1.0, 0.2378) in the box's top. And the cut is a new
curve on top of the existing rim edge. `attach_coplanar_boundary_edges`, which reuses rim
edges for the arc and ellipse walls, skipped Bézier edges (no pcurve).

Minimal case: the unit box with the wavy extrusion (`ex-cubic`) moved by (0.17, 0.11), tops
and bottoms flush (`box:ex-cubic:*:coincident:none`), at 3 scales.

Fix (decision 3, exact): when the plane holds one of the wall's rims, the section is that
rim; its pieces inside the plane face (split by cause 1) are attached as they are. A planar
Bézier rim's pcurve on the plane is the Bézier of its control points' images (the plane's
uv is affine), at the same parameter.

## 3. A stacked ring's equal outer rim isn't welded (18 cells, union only)

A tube or frustum (`rv-par`, `rv-angled`, `rv-perp` on top of `rv-angled`) stacked on a
shape whose top has the same outer radius 0.5: the union removes the contact annulus from
both, so A's top rim and B's bottom rim, two edges on one circle, each keep one coedge:
"open result: edge has 1 coedges ... (cylinder)". Intersection and both differences pass.
§7.6 welds the rims only for an `Equal` footprint; here B's footprint (an annulus) is inside
A's (a disc), with the outer rims equal. Cells: `cylinder:rv-par`, `cylinder:rv-angled`,
`rv-par:rv-angled`, `rv-par:rv-perp`, `rv-perp:rv-angled`, `rv-angled:rv-angled`,
`union:touch:*` (none, rotate, scale).

Minimal case: `union(cylinder(0.5, 1), tube(0.25, 0.5, height 1) on top)`, at 3 scales.

## 4. Stacked quadratic on cubic: shared corners (9 cells)

`ex-quad:ex-cubic:*:touch:*`: the pillow stacked on the wavy square. Their outlines share all
four corners (±0.4, ±0.4) and cross between them. Union: "open result: edge 24 has 1 coedges",
a piece from the corner (-0.4, -0.4, 0.5) to the first crossing; both differences: the mesh
fails "mesh vertex is isolated". Intersection passes. Evidence: the crossing pass skips
points within the snap of an edge's end, which is right at a shared corner, but the pieces
next to a corner are then on one side of the other's outline only by their tangent
direction; the outline algebra's footprint relation near a shared corner is the next thing
to look at.

Minimal case: the grid's `ex-quad` on `ex-cubic` (`touch`), 3 scales.

## 5. Coincident walls of mapped revolves (9 cells, `equal-radii:scale`)

`rv-angled:rv-angled:*:equal-radii:scale` (4), `rv-par:rv-par:*:equal-radii:scale` (4),
`rv-arc-off:rv-arc-off:union:equal-radii:scale` (1). Scaled by (1, 1.3, 0.7), the revolves'
cylinder walls are elliptic extrusions; B moved 0.3 up the axis has its walls on A's. The
plane cuts across them come out as sampled pieces (edges from (-0.25, -3.7e-8, …) to
(-0.231, -0.124, …): a sampled point off the exact ellipse's vertex), not one ellipse, and
the pieces of the two operands don't share vertices. As the backlog's minimal case (the
stepped revolve scaled (1, 1.3, 0.7), united with itself moved up 0.3); unscaled it passes.

## G-7

None of G-7's 42 cells changes under causes 1 and 2: they fail with the named error
"coincident walls with curved profiles are not implemented", before Phase 1.

## Outcome (step 2 and 3, 2026-12-19)

| # | Commit | Cells | Other placements after |
|---|---|---|---|
| 1 | `57069ae` coplanar rims split where they cross | 284 | 3067 of 3498 (87.7%) |
| 2 | `6d2d4e6` a flush Bézier rim is its own cut | 353 | 3420 (97.8%: the gate) |
| 3 | `c842c42` a stacked ring's shared rim pieces welded | 18 | 3438 (98.3%) |
| 4 | `9f84478` overlapping coplanar rims' shared corners welded | 9 | 3447 (98.5%) |
| 5 | `45235eb` a plane face's own elliptic rim as its section (partly) | 4 | 3451 (98.7%) |
| G-7 | `93a8b8f` walls swept from one Bézier are one surface | 42 | 3493 (99.9%) |

Cause 1 first lost the inscribed-circle cells (a tangent contact split as a crossing) and
cause 4 first lost `test_curve_and_point_contact` (two cubes along an edge welded at a
corner); both were finished before their commits (transversal contacts only; corners
welded only where the faces overlap with positive area). Cause 5 left 5 cells after two
attempts (stall rule; `backlog.md`, G-6).
