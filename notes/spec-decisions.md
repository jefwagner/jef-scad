# Spec design decisions (draft)

Decisions made while drafting `spec/` that are not obvious from the design pages.
Keep this file current if the spec changes before the run.

- **Single Rust crate at the repo root.** The original project used a workspace
  (`jefscad-core` / `jefscad-font` / `jefscad-py` in the roadmap). This run uses
  one crate with module boundaries (`src/geom.rs`, `src/boolean.rs`, ...) to
  minimise build friction. Splitting is a Tier 3 refactor, not a Tier 1 need.
- **Rooted, tracked Python build config.** `pyproject.toml` and `uv.lock` are
  tracked here (the lab template gitignores them). A fresh clone must build with
  maturin without regenerating the environment from memory. `.gitignore` and
  `.devcontainer/setup-python.sh` were adjusted; `anywidget` and `maturin` were
  added to the setup script.
- **Vertical slice first.** The milestone order is M1 (extrude + mesh + export),
  M2 (planar boolean), M3 (ruled boolean + font + dice), not “all Phase 1
  primitives, then booleans”. This guarantees a renderable artifact early.
- **Tier 1 includes plane–ruled SSI.** The glyph engraving needs the extrusion’s
  lateral ruled faces in the boolean, not only planar faces. The flush case is
  handled by the aligned coincident-face rule and by reusing the outline edges
  at the top of the ruled faces (see `boolean-ops.md` §7.2). The poke-through
  case is the de-risking path.
- **Immutable authoring values (`Node` and `Path2D`).** There is no user-visible
  `Context` in Tier 1. Both types are handles over a hidden append-only arena;
  every operation returns a new handle, and the `Path2D` builder is persistent
  (`p2 = p1.line_to(...)` leaves `p1` unchanged). Chosen for marimo reactivity:
  cells track changed variables, not hidden mutations. The cost is append-only
  memory; an explicit `Context`/`Document` is a Tier 3 extension if discarding a
  model becomes necessary.
- **Per-candidate PIS classification for Tier 1.** The wiki design prefers
  topological propagation as the workhorse. For this run, classifying every
  candidate with PIS is simpler and sufficient; propagation is a Tier 2
  optimisation and must not change results.
- **Viewers are offline JS; WebGL is primary for meshes, Canvas is fallback.**
  No three.js, CDN, network access, or headless-browser dependency. Path2D
  renders as SVG. `MeshViewer` uses WebGL for GPU depth occlusion and large-mesh
  responsiveness, with a cached/backface-culled canvas painter fallback. Mesh
  payloads use MessagePack with compact JSON fallback, and feature edges come
  from DCEL `MeshEdge.feature` flags. This supersedes the earlier "no WebGL
  requirement" decision; the requirement is now "no WebGL dependency, with a
  working offline fallback."
- **Font winding is normalized by nesting depth.** Do not assume TrueType vs CFF
  orientation. Compute signed area and containment; force even-depth contours
  CCW and odd-depth contours CW.
- **No golden files inherited.** The original repo is not available. Regression
  tests are analytic oracles (volume, watertightness, containment) plus
  self-created goldens only where an exact deterministic output is the contract.
- **Acceptance tiers are declared downward.** If Tier 2 features exist but a
  Tier 1 acceptance test fails, the run reports Tier 1 (or lower), not “mostly
  Tier 2”.
- **Parallel ruled walls intersect in 2D, analytically (2026-12-13).** The spec
  fixed the conic case (`parallel_wall_rulings`: elliptical and circular walls
  with parallel axes) but not walls with Bézier profiles, so glyph-against-glyph
  booleans (multi-digit dice labels) were an "unsupported surface pair", and a
  plane containing the extrusion direction against a quad or cubic wall was an
  error ("plane parallel to extrusion direction"). Chosen: the analytic
  reduction. Two surfaces swept along one direction meet only in rulings, so
  the problem is the 2D crossing of their cross-sections. Projection along the
  direction is affine, which keeps a Bézier a Bézier and a conic a conic, so
  the sections are exact (`src/section2d.rs`). Line or conic against anything
  uses the implicit function's sign changes, bisected (as the conic case
  already did); Bézier against Bézier uses convex-hull subdivision and Newton.
  Not the numeric marcher: the rulings are exact `Line` edges, the 2D roots
  converge to roundoff, and the marcher has no seed or step control for a
  ruled pair (its curves are straight lines). Tangent sections are contact
  (even-order roots give no sign change; a Bézier pair checks the tangents'
  cross product). Sections overlapping along a stretch (coincident curved
  walls) are a named error, not attempted: no case needs it yet. Spec:
  `boolean-ops.md` §3.2, "Parallel ruled walls". Run
  `agent/2026-12-13-multi-digit-labels`.
- **Quality refinement splits shared b-rep edges, on both faces at once
  (2026-12-14).** Goal 2026-12-14 needs every triangle of a refined die above
  π/180 rad, and aims at π/9. The R2–R4 refiner (`notes/mesh-refinement-plan.md`)
  kept every b-rep edge locked and rejected any circumcenter that encroached
  one; on the dice that is almost every bad triangle (the first refined table in
  `notes/dice-2026-12-print-ready.md`: nothing inserted at π/180 on any die).
  The spec forbade splitting a shared boundary edge during face refinement
  (`meshing-export.md` §4.3) because a face-local split would crack the mesh.
  Chosen: an opt-in, whole-mesh Ruppert refinement (`split_brep_edges`) that
  splits a segment with the DCEL's `split_edge`, which splits the triangles of
  both incident b-rep faces and shares the new vertex, placed on the b-rep
  curve. Watertightness is kept by construction. Rejected: unlocking edges in
  the per-patch refiner (it splits one side only), and re-sampling the b-rep
  edges and re-meshing until no segment is encroached (needs every face
  re-triangulated per round, and the mesher has no quality triangulator).
  Triangles on quadrics and tori are not refined: walking to a far
  circumcenter through tangent charts was unreliable there (a cylinder test
  cascaded into 1e-6 triangles); the dice need planes and extrusions only.
  Spec: `meshing-export.md` §4.4. Run `agent/2026-12-14-print-ready-dice`.
- **Numeric intersection edges export as `INTERSECTION_CURVE` with a fitted B-spline
  (2026-12-15).** Decided in control (goal 2026-12-15, decisions 2–5): the kernel never
  stores an approximate curve; the B-spline exists only in the file, under
  `INTERSECTION_CURVE(.CURVE_3D.)` naming the two surfaces, so a reader knows the exact
  definition. Chosen here: a cubic B-spline *interpolating* points of the exact curve
  (chord-length parameters, knots by averaging), refined span by span. Rejected:
  Hermite cubics with the curve's tangent `n_a x n_b`, because the tangent vanishes at
  the Steinmetz solid's singular points, where its edges end. Rejected: a least-squares fit,
  because it needs a parameterization to minimize against and an iteration, and gives
  nothing that interpolation plus refinement doesn't. Tolerance rule: within half the
  declared uncertainty (`1e-9` of the diagonal) of both surfaces and of the exact curve, at
  15 samples inside every span, checked at export time; more than 1000 control points
  is a named error, never a looser fit. On the step-3 parts the fit needs 36 to 153
  control points per edge. The B-spline ends at the vertices' projections onto the curve, not
  at the vertices. A kernel vertex where a cut meets the sphere seam was measured 3.2e-9
  off the cylinder (half-uncertainty 1.5e-9), and pinning the curve there would carry that
  into the fit. A vertex more than the kernel's snap (`1e-6` of the diagonal) from its
  curve is a named error. No pcurves: OCP rebuilds them by projection and reads every
  test part as one valid solid. Spec: `meshing-export.md` §6.4, "Numeric intersection
  edges". Run `agent/2026-12-15-intersection-curve-export`.
- **The declared STEP uncertainty is the kernel's vertex snap (2026-12-15).** Decided in
  control (goal 2026-12-15 geometry grid, decisions 2–4): every file declares
  `U = 1e-6 x L`, the distance the kernel snaps vertices at, where `L` is the reference length
  the kernel used for that model, not the result's diagonal. Chosen here: `L` is a field of
  the `Context` (`reference_length`), the largest `scene_scale` of the booleans that built the
  model (each boolean's operand vertex box), kept as the max through `import_context` and
  multiplied by the map's stretch in `transform_set` (the similarity scale, else the Frobenius
  norm, an upper bound on the operator norm); the export takes the max of `L` and the
  exported set's own diagonal, so a model built by no boolean declares `1e-6` of its
  diagonal (`Context::vertex_snap_length`). The constant is `tolerance::VERTEX_SNAP_REL`,
  now also what the boolean snaps at. Rejected: the result's diagonal (a small result of a
  large scene is snapped at the scene's length, and the fit's vertex bound used the
  diagonal, which closes the backlog item on it). The fit keeps its tolerance, half of
  `1e-9` of the diagonal (`F <= U / 2` because `L >= diag`), and `step_reader.py` keeps
  checking `INTERSECTION_CURVE` B-splines at `1e-9` of the diagonal (from the file's sampled
  edges) while its vertex-on-curve and vertex-on-surface checks use `U`. **The B-spline still
  ends at the vertex's projection, not at the vertex** (the run's choice under decision 3):
  ending at the vertex would put the curve up to `U`, not `F`, off a surface near its ends,
  making the fitted curves less accurate, which decision 3 forbids; the projection costs
  nothing, since a reader checks the vertex against `U` either way. The proper fix, placing a
  three-surface vertex at its exact three-way intersection so `U` can be tightened again, is
  in `backlog.md`. Spec: `meshing-export.md` §6.4. Run `agent/2026-12-15-geometry-grid`.
- **Section pieces end at boundary crossings (2026-12-16, run
  `agent/2026-12-16-grid-kernel-bugs`).** Clipping a section to two faces by
  sampling alone misses a piece shorter than a step (0.003 of a cap's circle
  between a cone's seam and a tube's bore; 1e-4 of a section past a
  pentagon's corner). The points where a boundary edge of one face crosses
  the other surface bound every piece, so they seed the march, add samples
  to the clips, and are where a numeric branch's boundary ends go
  (`spec/boolean-ops.md` §4 steps 2 and 5, `spec/geometry.md` Seeds). The
  face polygon for `pip2d` keeps a pcurve's end where consecutive pcurves
  don't meet in uv (a cone's apex). The edge–plane crossing is the root of
  the raw distance, the band only deciding whether (§3.3). A section's scale
  is the box its two faces share (§11.1). No tolerance was loosened.
- **A section square to an oblique axis; a flat face among ruled walls
  (2026-12-16, same run).** A plane's circle on a sphere, or ellipse on a
  cone, takes its in-plane direction from `n × axis` only when that is at
  least 1e-3 long, else from `n × ref_dir` (§3.1 plane–sphere). A flat face
  containing a wall's direction meets it in rulings along that wall's
  direction, the face taken as its plane (§3.2 parallel ruled walls).
- **Non-manifold results are split, with a named-error fallback (2026-12-16,
  R2, brief `brief-2026-12-16-r2-policy.md`).** jef chose option B of
  `notes/r2-non-manifold-options.md`. A contact of dimension ≤ 1 that the
  operation's own cuts create gives manifold solids that share geometry, not
  topology: an edge used by 2k faces becomes k edges, paired by radial order,
  and loops touching at a point get coincident but distinct vertices. Where
  the pairing is ambiguous (faces tangent along the contact), the operation
  fails with "non-manifold result" and the contact's location. Why:
  - it extends §7.5's existing rule rather than replacing it;
  - it keeps the DCEL invariants, one `MANIFOLD_SOLID_BREP` per solid, and
    every contact that works today (OCP reads touching and self-touching
    solids back as valid);
  - refusing everywhere (A) would break those working contacts;
  - a non-manifold b-rep (C) can't export as a solid, mesh as manifold, or
    pass the grid's read-back.

  Spec: `boolean-ops.md` §7.5, "Contact made by the operation". Not
  implemented yet: order item 5.
- **R2's pairing rule (2026-12-16, run `agent/2026-12-16-r2-split`).** The
  faces around an edge with 2k coedges are sorted by the angle of `n × t_c`
  about the edge; with that direction a face's material lies toward
  increasing angle exactly when its coedge is `Reverse`, so pairing needs no
  material test: the orientations must alternate, and each `Reverse` pairs
  with the next `Forward`. Vertices are split per fan of faces, not per pair,
  because a fan is what a vertex's neighbourhood is: in a plate whose two
  square holes meet at a corner, each material sector at the corner is
  bounded by one edge of each hole, so the hole loop stays one figure eight
  whose two visits to the corner get distinct vertices. Splitting that loop
  per hole was tried and is wrong (it joins edges across sectors). Spec:
  `boolean-ops.md` §7.5, "The pairing rule".
- **R2's tie-break is second order, by a step into each face (2026-12-16,
  same run).** Faces tangent along the contact (a half torus on a plane, a
  sphere in a tube of its radius) tie at first order. A point `δ` = 1e-3 of
  the edge's reach into each face separates them by about `κδ/2` (1.5e-3 rad
  for the grid's torus), far above roundoff; a tie that survives that means
  coincident surfaces, which is the fallback. No input in the grid or the
  tests reaches the fallback, so its message is tested in Rust on a box's
  faces given twice. Spec: §7.5, "The pairing rule".
- **Touching loops get distinct vertices, and such a face doesn't mesh yet
  (2026-12-16, same run).** Where two loops of one face touch at a point
  inside an edge of each (an internally tangent cylinder's hole in a cap),
  both edges are split there with a vertex each, as §7.5 decides; OCP reads
  the result back as a valid solid of exact volume. Meshing it needs a
  zero-area triangle: the crescent passes the touch point twice, through two
  vertices, so its boundary walk has a zero-length edge. The mesher drops
  zero-area triangles, and decision 7 of the run's goal allows only the loop
  check to change, so `test_coincident[cylinder-in-cylinder-*]` stay xfail.
  The ways forward, each outside that run: weld coincident vertices in the
  mesh; or split the two walls along their line of tangency (tangent
  surface intersection, R3), which makes it kind 2, whose figure-eight loop
  meshes. Spec: §7.5, "Loops that touch"; `meshing-export.md` §4.1.
- **Tangent sections are real edges (2026-12-17, run
  `agent/2026-12-17-r3-tangency`, R3 decision 3).** Where a plane is tangent
  to a cylinder or an elliptical wall along a ruling, the ruling is a line cut
  in both faces, found from the same distance test that used to return "no
  cut" (`|d| - r` within `1e-9 r`). The no-cut answer was wrong in a way that
  only showed by chance: a face's classification sample is the middle of its
  `u` range, which for a half cylinder is the crown, so a box tangent at
  90° or 270° put the sample exactly on the contact and read `Inside`
  ("edge has 1 coedges"), while every other angle passed. With the edge the
  wall is two faces either side of the contact and each samples away from
  it. Where the contact is interior to the flat face (a box face larger than
  the wall), the cut makes a zero-area cycle there and is dropped; where it
  spans the face (a half cylinder's flat back) it divides it, and the edge is
  paired at reassembly by §7.5. Spec: `boolean-ops.md` §3.2, "Tangent
  sections".
- **A coaxial section along an existing edge cuts the other face with that
  edge (2026-12-17, same run).** A section circle that is a boundary edge of
  one face (a torus's equator between its two faces, a half torus's corner
  circle) is never strictly inside that face, so the clip finds no interval
  and the other face went uncut. The face's own edges along the circle are now
  attached to the other face as cuts where their midpoints are strictly inside
  it, reusing the edge (`attach_existing_edge`), so no second edge exists at
  the same place. Spec: §3.2, "Sections along an existing edge".
- **Kind 4 is split along the tangent line (2026-12-17, run
  `agent/2026-12-17-r3-tangency`, R3 decision 2).** Two cylinders with
  parallel axes whose circles touch now cut each other along the tangent
  ruling (the same `tangent_ruling_cut`). For an internally tangent cylinder
  that alone isn't enough: the ruling ends on the hole circle cut into each
  cap, at the point where it touches the rim, and that cut wasn't split there,
  so the ruling dangled in the inner wall. Cuts are now split at other cuts'
  end vertices that lie inside them (where they share a face), and the cap
  becomes the figure eight of kind 2. Its arrangement then has four rays at
  the touch point, rim and hole leaving along the same tangent: the DCEL's
  angular sort tied and built a zero-area cycle. Ties within `1e-9` rad are
  ordered by bend (second order), the same idea as R2's tie-break at
  reassembly, one level down. The mesher is unchanged (decision 2): the
  figure eight meshes. Spec: `boolean-ops.md` §3.2, "A cut that ends on
  another cut"; §6 step 1.
- **Coincident vertices of one solid are one STEP vertex (2026-12-17, same
  run).** With the fan split, the cap's figure eight passes the touch point
  through two vertices. OCP's reader merges them while healing that wire and
  rewrites the cap's edges, but not the copy of the tangent ruling, which
  isn't in the cap: the wall's wire next to it is left open and
  `BRepCheck` fails (the kind 2 plate passed, apparently by the order OCP
  healed its faces in).
  Writing one `VERTEX_POINT` per position within a solid gives OCP the
  topology it ends up with anyway, for every face; separate solids keep
  their own vertices. The b-rep itself still has distinct vertices (§7.5).
  Spec: `meshing-export.md` §6.4.
- **A numeric branch ends at a cone's apex on the other surface (2026-12-17,
  same run).** A bore whose wall passes through the apex has a section that
  reaches the apex, where the cone's normal is undefined; the march's
  correction failed there and the whole branch was dropped, leaving the bore
  uncut ("edge has 1 coedges"). The apex is a vertex of the cone's faces, so a
  branch that nears it (1.5 steps, heading toward it) or fails to correct
  within 3 steps of it now ends there with a boundary stop. Offsets of 0.0999
  and 0.1001 of the 0.1 bore already passed; only the exact case failed. Spec:
  `boolean-ops.md` §3.2.
- **Parallelism of a plane and a cylinder axis is dimensionless (2026-12-17,
  same run, Step 4).** Five tests compared `|n · axis|`, a dot product of unit
  vectors, with `1e-12 × radius`. Below a radius of 1e-4 a rotated axis's
  roundoff (6e-17 after `rotate_y(π/2)`) exceeded it, so a cap plane parallel
  to a cylinder read as oblique, the degenerate "ellipse" gave no cut, and the
  truncated Steinmetz at 1e-5 and smaller was open. The test is now
  `|n · axis| <= 1e-12` (`PARALLEL_DOT`), the old value at unit radius.
- **The mesher's loop check rejects segments with disjoint boxes first (same
  run, Step 4).** `segments_conflict` used plain floating-point `orient2d`;
  for two collinear pieces of one line (the cut line of half a ring, on
  either side of the hole) roundoff can give each a sign on either side of
  the other, and at some scales (500, 1000, 2000 after a rotation and
  stretch) they read as crossing: "loop 0 is self-intersecting". Segments
  whose bounding boxes don't overlap can't meet; that test is exact and
  now comes first. Spec unchanged (it already requires a correct check).
- **A section tangent to a sphere's equator or seam meridian says what is tested
  (2026-12-17, run `agent/2026-12-17-gap1-extrusion`, Step 0).** §3.2 called it
  unsupported, but `test_curved_curved[ball-hole-x-tangent-to-equator]` and
  `[ball-hole-z-tangent-to-seam]` pass at 3 scales since 2026-12-16 (R3's
  backlog item). The sentence now names those two cases (a cylinder bored
  through a sphere, difference) and lists what is untested: other ops, other
  tools, a contact at a pole or where the equator meets the seam. No code
  change. Spec: `boolean-ops.md` §3.2.
- **Arc walls against cylinders, cones and spheres are marched (2026-12-17,
  run `agent/2026-12-17-gap1-extrusion`, Step 1).** Gap 1, decided in control
  (decision 4: exact where it's cheap, numeric otherwise). An arc wall is a piece
  of a cylinder, and the marcher now measures it as that whole cylinder: the
  distance and normal of the profile's unbounded curve in the cross-section
  (`Profile2::closest_unbounded`; for an arc, the circle). So the pair takes the
  existing numeric quadric section, `numeric_ssi_cuts`, and exports as an
  `INTERSECTION_CURVE`; parallel axes keep `parallel_wall_rulings`. A marched point
  is classified against a curved wall without clamping to the profile's range,
  since a clamped point past the wall's end read as on its end edge. Rulings of a
  plane against an arc or elliptical wall now end on the exact crossing with a
  curved boundary (`clip_ruling_to_faces`): a cylinder ending inside a stadium cuts
  its arc wall with its end disc along a ruling, and the ruling's bisected end sat
  2e-4 off the disc's rim, where the marched section ends exactly. Spec:
  `boolean-ops.md` §3.2, "Curved extrusion walls".
- **Elliptical walls, and conic walls crossing, are marched (2026-12-17, same
  run, Step 2).** An elliptical wall is an elliptic cylinder; the marcher
  measures it by the closest point on its whole ellipse. The grid's only
  elliptical cells are a stretched stadium against a stretched cylinder, and the
  kernel stores both as elliptical walls, so step 2 also opens two conic walls
  (arc or elliptical) whose directions cross; the crossings that involve a
  Bézier wall stay for step 4. `test_ellipse_pairs`' unsupported-pair inputs (an
  oval against a sphere, a crossing cylinder, a cone) work now; by the goal's
  decision 9 they became an oval against a torus (difference, union,
  intersection), which stays a named error through the beta.
- **The mesher doesn't wrap an extrusion wall's `u` (same run, Step 2).** A
  conic wall crossing a stadium cuts a hole in its half-circle arc wall, so the
  wall is meshed as a trimmed curved face and refined. An edge joining the arc's
  two ends differs by π in `u`; `edge_split_metrics` wrapped it as if `u` were
  periodic and put the midpoint on the back of the circle, and the chord's
  midpoint, which lies on the arc's axis, projected onto an end: a zero-area
  triangle. On walls `u` isn't wrapped, and a projected midpoint within 0.1% of
  the span from an end falls back to the uv midpoint. The b-rep was already exact
  (OCP, inclusion–exclusion to 1e-11). Spec: `meshing-export.md` §4.3.
- **Quadratic and cubic walls are marched (2026-12-17, same run, Step 3).** A
  Bézier wall against a cylinder, cone or sphere is traced like an arc wall; the
  marcher measures it by the closest point on the Bézier polynomial extended past
  [0, 1]. A conic wall (arc or elliptical) against a Bézier wall whose direction
  crosses it is marched too, because a stretched cylinder against a Bézier wall
  (the grid's `cylinder:ex-quad:*:cross:scale`) is one; two Bézier walls crossing
  stay for step 4. Three fixes came with it:
  rulings of a plane against a Bézier wall that end on a curved boundary are
  refined as for arc walls (`parallel_ruled_cuts`, only where one side is a curved
  wall); a marched branch's end at a boundary moves to the exact crossing of the
  boundary edge nearest it, within a march step, dropping nodes it moved past (a
  cylinder against the wavy cap, crossing the cap's cubic outline at 10 degrees,
  ended 1.2e-3 from it, and the cap split into the wrong regions); and a boundary
  seed retries at a quarter and a sixteenth of the step, for a piece of section
  0.004 long between a sphere's split edge and a cap. No new tolerance: the reach
  (2e-3 of the scale, or a Bézier chord's sag) is `refine_curve_to_boundary`'s, and
  the step is the march's.
- **Any two curved walls crossing are marched (2026-12-17, same run, Step 4).**
  The last gap-1 pairs: two quadratic or cubic walls whose directions cross. The
  grid's pillow against the wavy extrusion meets in a small closed loop (the
  wavy wall's least x, 0.4667, just inside the pillow's apex at 0.475), and the
  loop was traced twice: a second seed on it lay more than 0.75 step from every
  node. A seed within half a step of a traced curve's *polyline* is now covered.
  Line walls are planes and needed nothing. The regression test's crossing tool
  moved from y = 0.1 to 0.13: at 0.1 it touched the pillow's apex and left a
  sliver under the wavy bump (whose mesh the mesher can't make: see backlog
  "Two-face slivers"), cases this test didn't set out to cover.
- **A tilted plane cuts a torus (2026-12-17, gap-2 run, Step 1).** A plane
  neither perpendicular to a torus's axis nor containing it gives a spiric
  section, now traced by the numeric marcher, seeded from the torus face (bounded,
  where a box face may not be), and exported as an `INTERSECTION_CURVE` (gap 5).
  No exact form, not even for the Villarceau circles (decision 3 allows one only
  where cheap and tested; the marcher was enough). A torus against a non-coaxial
  cylinder, cone, sphere or torus stays `unsupported surface pair`
  (`test_revolve::test_tilted_plane_through_a_torus_is_a_named_error` now uses a
  crossing cylinder). Two kernel changes came with it and four mesher ones
  (decision 6), each found by the regression tests
  (`tests/test_gap2_torus_plane.py`):
  - **Pair culling** (`spec/boolean-ops.md` §3.1): a torus face's box also holds a
    sample grid of its uv rectangle. A face's box comes from its loops, and the
    grid's half torus on a tube (corner circles of radius 0.3, bulge at 0.5) had
    its pair with a box's top face culled: 8 `rv-arc-off` `cross:none` cells.
  - **Legalization chart** (`meshing-export.md` §4.3): a trimmed torus face is
    legalized with `u` scaled by `R / r`, not `R` (`v` is an angle). The old chart's
    aspect grew with the model: at 1e3 and 1e-3 refinement didn't converge (up to
    530 s, wrong volumes); now the mesh is the same at every scale.
  - **Torus midpoints** (§4.3): `v` is unwrapped like `u`, strictly beyond π, and a
    chord across the tube (its midpoint within r/2 of the core circle) takes the uv
    midpoint, not the projection, which lands anywhere around the tube. Faces
    reaching the inner equator were meshed over the other half of the tube
    (watertight, a fifth of the volume).
  - **Stale edge-map entries** (§4.3 item 4): the mesh builder's edge map kept the
    ear-clip chord a later legalization flip removed, so a plane face on the same two
    vertices read as a third face ("more than two incident faces"). A stale entry is
    dropped; a curved face's final edges are recorded as used, and hole bridges
    avoid used pairs where another bridge is visible.
  - **Numeric edges get four segments at least** (§3): a section edge nearly
    straight in 3D bounding a sliver of a groove's lip collapsed the face's uv loop
    ("outer loop has zero area").
- **A torus's special planes (2026-12-17, gap-2 run, Step 2).** Decision 4's
  cases (the bitangent plane, a plane tangent along the top parallel, planes
  parallel to the axis tangent at the outer and the inner equator, a tilted
  plane tangent at one point), each with the box on either side and all four
  ops at three scales (`test_gap2_torus_plane::test_special_plane_against_a_torus`),
  pass. Two changes:
  - A closed numeric curve whose ends snap to one vertex is a point of contact
    and gives no cut (`spec/boolean-ops.md` §3.2). A plane tangent at the outer
    equator touches the torus on the edge between its two faces; the boundary
    seed there marched a curve of no extent and raised "numeric SSI closed curve
    has no extent". No test or grid cell raised it at the base.
  - Ear clipping that can only finish on another face's diagonal is retried from
    other starting vertices (`meshing-export.md` §4.3 step 1). The Villarceau
    section's lune near the inner equator is bounded by the same two section
    edges in the plane face and the torus face; the torus face's index-order
    fan left one quad whose only ear closed the plane's diagonal ("mesh edge has
    more than two incident faces", in 3 of the 8 Villarceau ops at every scale).
- **Every face's mesh edges are used (2026-12-17, gap-2 run, Step 3).** The
  grid reads each cell's STEP file back but doesn't mesh it; meshing the 88
  gap-2 cells found 4 (`box:rv-arc-off:a-b:{cross,overlap}:{none,rotate}`)
  that failed: the half torus's cylinder wall is meshed as a strip, whose
  diagonals were never recorded, and the torus face's ear clip took one.
  Every triangle edge is now recorded (`meshing-export.md` §4.3 step 1);
  `test_gap2_torus_plane::test_gap2_grid_cell_meshes` meshes 32 such cells.
- **The grid meshes its cells; three G-8 causes fixed (2026-12-18,
  grid-mesh-check run, steps 1–2).** Every non-empty grid result is meshed
  and must be watertight, manifold and outward (`notes/grid-2026-12.md`). Of
  the 37 cells that didn't mesh, 35 are fixed by root cause:
  - *A loop that touches itself* (`boolean-ops.md` §7.5): on a planar face,
    two edges of one loop that touch inside both are split through one vertex,
    a figure eight. Not on curved faces: there a loop meets itself through its
    seam's two visits and its poles (tried first; 50 grid cells and 22 tests of
    `test_curved_curved` regressed, all cones and spheres).
  - *Slits* (§7.5): an inner loop that runs along each of its edges once each
    way is dropped at reassembly, unless another kept face uses its edges.
  - *Spikes in ear clipping* (`meshing-export.md` §4.1): a vertex between two
    visits of one vertex at one uv point is dropped without a triangle. The uv
    point matters: a seam's samples share their ids on both sides.
  - *Quarter points in edge sampling* (`meshing-export.md` §3): an S-shaped
    cubic's midpoint lies on its chord.
  The fourth cause (2 clear cells, a hole bridged along another edge's
  segment) is open; backlog G-8 records the three attempts.
- **The rational NURBS surface kind, for spheres (2026-12-18, gap-4 run 1,
  step 1).** `geometry.md` §3.8 and §5: `Surface::Nurbs`, the affine image of
  a sphere, stored by its affine frame (a centre and three conjugate
  semi-diameters) and evaluated in the source sphere's uv. Its rational
  B-spline form (degree 2 × 2, 9 × 5 control points, fixed quarter-arc knots)
  is derived from the frame, for STEP and for control-point bounds, and is a
  fixed reparameterization of that uv. Why the sphere's uv rather than the
  B-spline's parameters: every pcurve, face layout (quarter faces, pole edges,
  seams) and uv rule of the sphere carries over unchanged, an exact circle
  pcurve stays exact, and the two forms are tested to evaluate the same
  points. The design decision's constraints hold: only the engine makes one,
  no knots, weights or control points can be edited, no Python constructor.
- **The ellipsoid end to end; tubes and pucks as mapped extrusions (2026-12-18,
  gap-4 run 1, steps 2–3).** `geometry.md` §3.8 and §5, `boolean-ops.md` §3.2.
  - *Built, then mapped.* A primitive under a map that is not a similarity is
    built at a similarity and its b-rep mapped (`compiler::build_mapped`,
    `Context::transform_set`): each face takes its surface's row of §5. No
    per-primitive code for the ellipsoid.
  - *A sphere is built in its ellipsoid's principal frame*
    (`nurbs::principal_rotation`), so the poles are the ends of a principal
    axis. Why: with the poles off the principal axes (a rotation then a scale),
    OCP's projection of edges passing near a pole onto the B-spline form gave
    pcurves 8e-3 off their edges and read volumes 5e-5 off; in the principal
    frame they read like the axis-aligned scale (about 1e-6). The kernel was
    right either way (its mesh volumes agreed); this is for readers.
  - *A tube or a puck* (a full revolve of a rectangle along and across the
    axis) under such a map is built as the extrusion of an annulus or disc, as
    a scaled cylinder is (`revolve::axis_rectangle`). Why: the mapped revolve
    gave a whole-ellipse wall per cylinder, which `same_conic_wall` and the
    footprint tests met only partly (coincident walls of two tubes failed while
    two scaled cylinders passed); one construction for both keeps them alike. An
    oblique map gives the extrusion's "oblique" error, as for a cylinder.
  - *An extrusion of a whole ellipse has a periodic `u`* in the boolean's
    tolerance and footprint tests (`boolean::periodic_u`): a point on its seam
    projects to either end of `[t0, t0 + 2π]`.
  - *Ellipsoid × plane* is exact; *ellipsoid × curved* is marched through the
    implicit equation with no per-pair code; two ellipsoids with one centre and
    one form `L Lᵀ` are one surface (coincident).
  - *Meshing:* a wall face whose side is a marched section (samples between its
    ends) is not a ruled strip (`mesher::try_mesh_ruled` dropped the samples:
    an open mesh for a scaled puck crossed by a quadratic wall).
- **The elliptic cone (2026-12-18, gap-4 run 2, step 1).** `geometry.md` §3.8
  and §5. A second source of `Surface::Nurbs`: the affine image of a right
  circular cone, stored by its apex and the images of `tan(a)·ref`,
  `tan(a)·perp` and `axis`, in the cone's uv (`v` the axial distance from the
  apex). Locally it is the cone `ρ = z`, with the implicit `(ρ − z)/√2`.
  - *The face range is part of the surface* (`NurbsSource::Cone { v0, v1 }`):
    a cone's rational form is a ruling of degree 1 between two circles, so it
    needs the ends. `Context::transform_set` passes the faces' range, padded
    2%. A cone mapped with no known range is an error.
  - *Built turned about its axis* (`nurbs::principal_turn`), so the images of
    `ref` and `perp` are orthogonal. Why: every section across the axis is then
    an ellipse in principal form, as the sphere's principal frame does for
    readers. It is the same frame for a full revolve under a non-similar map.
  - *Cone × plane* is exact where the conic is closed (an ellipse) or the plane
    passes through the apex (two rulings); a parabola or a hyperbola is
    marched. *Cone × curved* is marched, with the apex handled as R3 does.
  - *Two elliptic cones are one surface* when their apices agree and their
    affine frames describe the same quadric (`boolean::same_affine_revolved`).
- **Affinely coaxial revolved pairs (2026-12-18, gap-4 run 2, step 2).**
  `geometry.md` §3.8. Two surfaces that are one affine map's images of
  surfaces revolved about one axis (a cylinder, a cone, a sphere, a torus,
  circular or elliptic) meet in that map's images of the coaxial pair's
  circles: `boolean::affine_coaxial_sections` pulls both back into the local
  frame of one of the pair's NURBS surfaces, checks that each is circular and on
  the local z axis there (`AffineRevolved::circular_in`), takes
  `coaxial_revolved_circles` (tangent contacts included) and maps the circles
  back as ellipses. Why one rule for every pair rather than per pair: the
  coaxial rule already handles every circular pair, contacts included, and an
  affine map keeps incidence and tangency, so the image is exact with no new
  case. It runs right after the circular rule in the dispatch, before the
  marcher, which cannot follow a tangent contact. *The frame is a sphere's or a
  torus's when the pair has one*: a cone's local frame also stretches the
  section against the axis by `tan a`, so a torus or a sphere pulled back by
  it is not circular (the elliptic cone against an elliptic torus failed so,
  20 grid cells).
- **The elliptic torus (2026-12-18, gap-4 run 2, step 3).** `geometry.md` §3.8
  and §5. A third source of `Surface::Nurbs`: the affine image of a ring torus,
  stored by its centre and the images of `R·ref`, `R·perp`, `R·axis`, in the
  torus's uv (the branch `v_mid` kept); locally a torus of major radius 1 and
  minor `m = r/R`, implicit `|(ρ − 1, z)| − m`. The rational form is 9 × 9,
  degree 2 × 2.
  - *Horn and spindle tori stay out*: the revolve rejects them unmapped too.
  - *Torus × plane* is marched, except a plane across the local axis or through
    it (circles in the local frame, ellipses mapped back).
  - *Against a curved surface* only an affinely coaxial pair (step 2) is
    supported; any other is "unsupported surface pair", now naming the two
    kinds.
  - *Ray test*: the quartic is solved with the ray's direction normalized in the
    local frame (unnormalized, its coefficients spanned the scale's powers and
    the inside test failed at 1e-3 and 1e3).
  - *Meshing*: an edge is split at its uv midpoint (there is no singular point,
    and projecting a chord across a stretched tube could land on its far side);
    the `v` wrap keeps an edge whose ends are `π` apart, to rounding, on its
    branch (it was wrapped onto the other half of the tube, and the mesh came
    out 32% short at some scales only).
  - *Seeds at vertices*: the marcher's boundary seeds also start from a face's
    vertices that lie on the other surface. A boundary edge already split at a
    plane has its crossing at a vertex, where the signed distance is zero or a
    rounding either side of it, and the sign-change scan found it only by luck:
    a short piece of section in a corner lost its seed at scale 10 and not at 1.
  - *Similar ellipses share a sample count* in the mesher, as coaxial arcs
    do: an elliptic torus face's rims and meridians are images of coaxial
    circles, which the bisection sampled unequally, so the structured patch
    failed and the face fell back to a refined Delaunay mesh (36k triangles,
    5 s, for a torus alone; 4.6k and 0.01 s with the patch).
  - *The elliptic cone's apex test is a world length* (`du` against the
    deflection's length scale): its `v` is the source's axial distance, and the
    circular cone's ratio `du / dv` was dimensionless for it, so at scale 1e3
    the whole face counted as the apex and refinement hit its pass cap
    (54,740 triangles, 21 s; 12,714 at every scale now).
- **STEP pcurves (2026-12-18, goal step-pcurves, step 2).** Decided in control (goal
  2026-12-18 STEP pcurves, decisions 1–2): every edge is written with a pcurve on each face
  it bounds (`SURFACE_CURVE` / `SEAM_CURVE` with two `PCURVE`s, a numeric edge's
  `INTERSECTION_CURVE` naming its two `PCURVE`s), exact where the image is a line, circle,
  ellipse or Bézier, else a cubic B-spline fitted for the file. Supersedes "No pcurves" in
  the intersection-curve decision above: the probe (`notes/pcurves-probe.md`) found OCP's
  projected pcurves near a sphere's pole moved G-5's lens volume by 2.8e-5, and with written
  ones it read 1e-10. Chosen here:
  - *Parameters* are the STEP surfaces' (ISO 10303-42), not the kernel's: equal for the
    cylinder, cone, sphere and torus; affine for planes and walls; the rational form's
    `(s, t)` for the B-spline surfaces, made continuous across the seam.
  - *A closed 3D curve's parameter* starts in `[0, 2 pi)` (what OCP finds from the
    vertices), so a conic pcurve turns its semi-diameters and a line moves back by the
    same shift. A sphere meridian written at `v + 2 pi` passed the 3D check by periodicity
    and OCP rebuilt it: exact pcurves are also checked to lie in the surface's range.
  - *Ellipses are written major-first*, 3D and 2D: OCP turns a minor-first `ELLIPSE` a
    quarter turn, frame and parameter, and then rebuilt the pcurves of an elliptic wall.
  - *A numeric edge's pcurve* is fitted to the surface at its 3D B-spline's projection, then
    checked against the 3D curve at `U / 2`: held to the 3D curve at `F` it never converged
    (a sphere's pcurves still deviated 1.3e-9 to 4.3e-9 at 1000 points in 28 overlap
    cells: the floor is the B-spline's own distance from the surface).
  - *Fit target* `F` for an exact edge's fitted pcurve: OCP keeps a written pcurve only when
    accurate (coarse fits of 9 to 40 samples were partly rebuilt, `notes/pcurves-probe.md`).
  Spec: `meshing-export.md` §6.4, "Pcurves".
- **A mesh segment belongs to the faces of its b-rep edge (2026-12-18, goal
  mesher-causes, step 1).** Decided in control (goal 2026-12-18 mesher causes,
  decisions 2–3): root causes, local fixes first, a constrained Delaunay triangulation
  only if they failed twice. G-8's last cells and the crossing cylinders of different
  radii were one cause: a face's triangulation used, as a hole's bridge or an ear's
  diagonal, a straight mesh segment that a b-rep edge of two other faces owns, so the
  segment had three triangles. The face's own loops can't show it (the segment joins two
  of its boundary vertices). Chosen here:
  - *Every edge's sample segments are known before any face is meshed* and count as used
    diagonals for every face: the order the faces are meshed in no longer matters.
  - *A bridge that would be such a segment goes through a Steiner vertex* at its uv
    midpoint (decision 3's first local fix, a vertex in the neck): bridging elsewhere
    moved the bridge and ear clipping then stalled in the narrow neck (the mesh-check run).
    The vertex is a point of the surface, refined and given normals as any other.
  - *No CDT*: the local fixes passed at the first attempt.
  Spec: `meshing-export.md` §4.1.
- **A boolean's operands have no face that wraps its own seam (2026-12-18, goal
  mesher-causes, step 2).** Decided in control (decision 5: fix a one-segment closed path
  in the boolean or build it as two half-turn edges, whichever is the root cause). The
  root cause is the boolean's assumption that every face lies in one branch of its uv,
  which the primitive builders keep (angular spans of at most pi) except in the profile
  parameter of a one-segment closed path. Splitting the path for every build was tried
  first and broke the STEP pcurves contract (`test_a_seam_carries_both_sides`: a torus
  revolved from one circle is one band closed by seams in its file). Chosen here: the
  compiler builds such a path as two half turns only for a boolean's operand; a primitive
  alone keeps its seamed face. Teaching the boolean to split cuts at seams was not taken:
  every marched branch and every exact section would need it, where the operands' faces
  are the arrangement the boolean already handles.
  Spec: `boolean-ops.md` §2.
- **Coplanar rims are split where they cross (2026-12-19, goal g6-flush-faces, step 2,
  cause 1).** Decided in control (decisions 2–3: causes first, largest group first; flush
  and stacked outlines from the operands' exact curves). G-6's largest cause: the rims of
  two coplanar faces, one of each operand, cross in their plane, and Phase 1 split edges
  only where they cross a plane, which an edge lying in it never does (spec §3.3's
  edge-edge points were never built). Chosen here: an in-plane edge-edge pass in Phase 1,
  for coplanar pairs of planar faces only, splitting at crossings and at endpoints on an
  interior, where the edges cross transversally (a tangent contact stays the pinch that
  `insert_touch_vertices` makes: splitting there lost the inscribed-circle cells and
  `test_a_circle_inscribed_in_a_coplanar_square`); edges on one carrier only at endpoints. The crossings are refined on the
  exact curves, so the pieces stay pieces of the operands' own lines, circles, ellipses
  and Béziers. Not taken: intersecting every edge pair of the two operands (a 3D
  edge-edge pass), which the grid's cells don't need and which would split edges that
  only touch in space, away from any face they share.
  Spec: `boolean-ops.md` §3.3.
- **A flush Bézier rim is its own cut (2026-12-19, goal g6-flush-faces, step 2, cause 2).**
  Decided in control (decision 3: flush and stacked outlines from the operands' exact
  curves). `plane_extrusion_cuts` treated a plane holding a Bézier wall's rim as a
  transversal section and clipped the profile by bisection; on the rim the strict test is
  never true and the clip ended outside the plane face (162 cells alone, 210 more with
  cause 1). Chosen here: when every sample of the profile lies at height 0 or the wall's
  height in the plane (within the snap), the section is the rim, and its edges are
  attached as for arc and ellipse walls (`attach_coplanar_boundary_edges`), which now
  gives Bézier rims an exact Bézier pcurve. Not taken: fixing the bisection's end on the
  rim, which would keep a second, sampled-ended curve on top of the rim edge.
  Spec: `boolean-ops.md` §7.6, "Flush and stacked rims".
- **A touching union welds the rims two coplanar faces share (2026-12-19, goal
  g6-flush-faces, step 2, cause 3).** A ring stacked on a disc of its outer radius (18
  union cells: tubes and frustums on cylinders, tubes and pucks) had its contact removed
  from both faces by the `BInA` rule, and the outer rims, two edges on one circle, kept
  one coedge each. `weld_equal_rims` welded only `Equal` outlines, and failed on any rim
  piece without a partner. Chosen here: for `BInA` and `AInB` touching unions it welds
  the pieces that have a partner (both ends and the middle within the snap) and leaves the
  rest; `Equal` stays strict. The pieces match because cause 1 splits both rims at the
  same points.
  Spec: `boolean-ops.md` §7.6.
- **Coplanar rims that share a corner share its vertex (2026-12-19, goal g6-flush-faces,
  step 2, cause 4).** The pillow stacked on the wavy square (9 cells): the outlines share
  four corners, each two vertices, one per operand, so the pieces from a corner to the
  first crossing didn't connect. The straight coplanar groups weld their corners
  (`weld_coincident_vertices`, §7.4); curved ones didn't. Chosen here: the coplanar rim
  pass welds the ends of two in-plane edges that lie at one point where the edges cross
  transversally, when their faces overlap with positive area; ends where they are tangent
  (equal rims) are left to `weld_equal_rims`, which welds whole rims. Welding without the
  overlap test made two cubes touching along an edge share a vertex
  (`test_curve_and_point_contact`): solids kept separate keep their own vertices (§7.4).
  Spec: `boolean-ops.md` §3.3.
- **A section that is the plane face's own rim is that rim (2026-12-19, goal
  g6-flush-faces, step 2, cause 5, partly).** Mapped revolves moved up their axis
  (`equal-radii:scale`): the walls are elliptic extrusions on one surface, and a plane
  face of A crosses B's wall along A's own rim. `plane_ellipse_clipped_cuts` clipped the
  exact ellipse against the plane face, whose boundary is that ellipse, and got 16 pieces
  whose ends missed the other operand's. Chosen here: for an elliptic-extrusion wall, a
  section with rim edges on the plane face takes those edges, as the existing branch
  for an empty clip did. Fixes the tubes (4 cells). Left (5 cells, stall rule): the
  stepped revolve and `rv-angled`, where B's mapped wall halves report a uv range of a
  whole turn and the other half's rim tests on their boundary (requiring the rim's
  middle strictly inside was tried and didn't fix them), and the `rv-arc-off` union,
  whose tube wall meets the half torus with no cap. See `backlog.md`.
  Spec: `boolean-ops.md` §7.6, "Flush and stacked rims".
- **Coincident quadratic and cubic walls are one surface (2026-12-19, goal
  g6-flush-faces, step 3, G-7).** Decided in control (decision 4: the aligned
  coincident-face rule, exactly, from the profiles' own curves). A quadratic or cubic
  extrusion against itself, or stacked on itself (42 cells), was the named error
  "coincident walls with curved profiles are not implemented": `same_quadric` knew conic
  walls only, so the pair went to the ruled-section crossings, which can't intersect a
  curve with itself. Chosen here: `same_bezier_wall` (parallel directions, the same
  control points in order after moving them along the direction onto one plane) makes
  the walls one surface, resolved by §7.6's rules as arc walls are; and Bézier rims get
  exact traces (`bezier_trace_on_surface`), which the stacked union's rim weld needs. A
  reversed copy (the same Bézier run backwards) isn't taken: the rules compare the two
  faces' uv, and the grid has none. Other coincident Bézier walls (a sub-range, an
  overlap along part of a wall) are still the named error.
  Spec: `boolean-ops.md` §7.6.
