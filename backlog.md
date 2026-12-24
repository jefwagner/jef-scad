# backlog

Raw ideas and mid-session discoveries, triaged in planning (`tdd-plan`). The
roadmap is `notes/remaining-work.md`; this file holds what isn't on it yet,
and the bugs it schedules. Triaged 2026-12-13 against `notes/state-2026-12.md`.

## Bugs found by the evaluation

Each has a minimal case. No kernel change was made in the evaluation
(decision 4 of the brief).

- [x] **Cubic Bézier signed area is wrong** (state 5). Fixed 2026-12-13:
      `cubic_power` returned its coefficients highest power first; the
      integration read them lowest first. Marks removed. Was: a closed contour
      (0, 0) → (3, 0) over the controls (0, 2) and (3, 2), closed by the base
      line, has area −3.6; `Path2D.area()` gives +9.0, and −6.3 for the
      reverse. Lines and quadratics are exact. `Curve2::signed_area`, cubic
      arm (`src/geom.rs:306–318`). Signed area drives winding and nesting, so
      `cubic_to` paths and CFF/OpenType fonts can be misoriented. Pinned:
      `tests/test_path_area.py` (strict xfails). v1 had a 2× bug here too
      (`archive/v1:backlog.md`).
- [x] **A repeated glyph is nested as a hole** (state 2). Fixed 2026-12-13:
      the hypothesis held, refined. The ray runs level with the twin's
      vertex, and the sampled outline was open there by an ulp; it is now
      closed by construction (`point_in_contour_approx`). Marks removed;
      `tests/test_repeated_glyphs.py`. Was:
      `js.font_text("tests/data/DejaVuSans.ttf", "11", target_size=0.3,
      margin=0.15).components()` gives 1 component (2 at size 1.0); extruding
      it fails with "contour 1 winding does not match nesting". Hypothesis, not
      established: `PathData::nesting` (`src/path.rs:439`) casts a +x ray from
      each contour's nudged start point (`representative_point`,
      `src/path.rs:551`) through the matching vertex of the other, identical
      glyph. Pinned: `test_repeated_glyph_splits_into_two_components`,
      `test_d20_regular_engraves` (strict xfails).
- [x] **A mesher panic** (state 1d). Fixed 2026-12-13: an unchecked index
      in the structured-patch path (the b-rep was sound);
      `tests/test_rotated_sphere_minus_box.py`. Was: `js.difference(js.sphere(1.0).rotate_z(0.7),
      js.cuboid(2, 2, 2).rotate_z(0.7)).mesh()` panics at
      `src/mesher.rs:765` (`MeshBuilder::mesh_face`, "index out of bounds: the
      len is 2 but the index is 16"); rotating only one operand works.
      `notes/probes-2026-12/oracle_probe.py`.
- [x] **Unions of mirrored primitives sharing faces fail** (state 1d).
      Fixed 2026-12-14 (`f951e25`): merged coplanar faces of a face
      anti-aligned with its surface came out with every loop a hole; each piece
      is now oriented by its own face. Was: `js.union(js.cuboid(2, 1, 1).scale(-1, 1, 1), js.cuboid(1, 2, 1).scale(-1,
      1, 1)).mesh()`: "open result: edge 2 has 1 coedges". Mirroring the union
      afterwards works. `oracle_probe.py`.
- [x] **Coincident unions built in a rotated frame fail** (state 1d).
      Fixed 2026-12-14 (`812ab72`): the mesher's loop-closing check and the
      snap to a welded-away vertex. Was: the transform test's `lshape` under `rotate-oblique`: "face loop 0 has a
      zero-length edge"; `three-boxes` under `rotate-translate`: "open result".
      Next to the dice path (labels on oblique faces). `oracle_probe.py`.

## From the print-ready run (2026-12-14)

- [ ] **Quality refinement: a developed-chart walk for curved glyph walls.**
      The small-text d100s stop below π/9: regular and
      oblique d100 at 0.4 × the auto size end at 0.198 and 0.034 rad (floor
      met): 1 and 8 circumcenters on curved glyph walls cannot be located, the
      walk through tangent charts cycles. Minimal case: the probe,
      `dice_probe.py one --dice=d100`. Likely fix: walk in a developed
      (arc-length × height) chart of the extrusion. Pinned at the floor in
      `tests/test_dice_refined.py` (`BELOW_TARGET`). Since 2026-12-16 the
      small oblique d12 stops there too (0.138 rad, three bad triangles on
      one glyph wall near (0.03, 0.066, -1.279)). It is the walk's test
      case, also in `BELOW_TARGET`.
- [ ] **Quality refinement skips quadrics and tori.** `split_brep_edges`
      refines only planes and extrusions; on a cylinder the walk to far
      circumcenters cascaded into 1e-6 triangles. Needed if a curved part is
      ever printed (spec `meshing-export.md` §4.4 item 4).
- [ ] **The per-patch refiner (R3/R4) can make a degenerate triangle**: at
      π/9 on d20 oblique auto and d100 regular auto the refined minimum was 0.0
      (`notes/dice-2026-12-print-ready.md`, first table). Not used by the dice.
- [x] **`spec/python-api.md` still shows `min_angle_deg=25.0`** Fixed
      2026-12-14 (`ecfea55`). Was: (line 313) for
      `Mesh.refine`; the API is `min_angle` in radians since 2026-12-14 (the
      spec's own line 7 says no degree conversion at any boundary). The run's
      goal allowed spec edits only with a step-1.3 fix, so it was left for jef.
      Same section lacks `split_brep_edges` and `quality(sharp_corner=)`.

## From the intersection-curve export run (2026-12-15)

OCP found nothing in jef-scad's STEP files to fix (all 32 corpus parts at three scales
are valid with exact volumes). What's here are the run's other findings.

- [ ] **Place a vertex where three surfaces meet at their exact three-way
      intersection.** A vertex where a cut meets a seam (or any edge where two
      cuts meet a third surface) is snapped at the kernel's `1e-6` of the scene,
      not solved on all three surfaces. Measured: in
      `js.difference(js.sphere(1.0), <cylinder r 0.4 along x through y=0.3>)`
      (`test_step_intersection_curves.py`, sphere-minus-crossing-cylinder;
      `test_step_uncertainty.py`) the vertex where the cut meets the sphere's
      seam, (−0.96437, 0, 0.26458), is exactly on the sphere and the seam plane
      but 3.2e-9 off the cylinder, against a fit tolerance of 1.5e-9 there. So
      every STEP file declares the snap as its uncertainty (`U = 1e-6` of the
      model's reference length, run `agent/2026-12-15-geometry-grid`, spec
      `meshing-export.md` §6.4), three orders looser than its curves (`1e-9` of
      the diagonal). The task: solve such a vertex as the intersection of its
      three surfaces (Newton on the three implicit equations from the snapped
      point), so it lies on all three within the fit tolerance; then the
      declared uncertainty can be tightened back towards the curves'. OCP
      doesn't notice today (its tolerance floor is 1e-7).
- [x] **The fit's vertex bound uses the result's diagonal; the kernel snaps
      at the scene's.** Closed 2026-12-15 (run `agent/2026-12-15-geometry-grid`):
      the bound is now the declared uncertainty, the snap of the model's
      reference length, which is the scene's. Was: a small result cut by a much
      larger tool could fail the export with "vertex … off the curve".
- [x] **Sphere minus a long crossing cylinder fails in the kernel.**
      Fixed 2026-12-16 (run `agent/2026-12-16-grid-kernel-bugs`, `7c144c3`):
      a numeric section is scaled by the box its two faces share, not the
      box around both; the long cylinder's scale had every seed "covered" by
      the first loop. Test: `test_sphere_and_a_long_crossing_cylinder`.
      Was: `js.difference(js.sphere(1.0), js.cylinder(radius=0.4, height=h)
      .rotate_y(pi/2).translate(-h/2, 0.3, 0))` gave "boolean: cut pcurve
      leaves its face uv domain" for `h` = 100 and 1e4; `h` = 4 and 1e6 worked.
- [x] **Meshing crossing cylinders of different radii fails.** Fixed 2026-12-18 (run `agent/2026-12-18-mesher-causes`, `notes/unsupervised-2026-12-18-mesher-causes.md`): a half of the big cylinder, meshed before the bore, took a chord between its seams that is the bore's seam line; every edge's sample segments now count as used diagonals before any face is meshed. The reader gets mesh bounds again.
      Was:
      `js.difference(cyl_z(1.0), cyl_x(0.6))` (radius 1 along z and 0.6 along
      x, both length 4 centred on the origin) compiles and exports to STEP, but
      `.mesh()` raises "mesh edge (145, 144) has more than two incident faces
      (from (−1, 0, −0.6) to (1, 0, −0.6))". That is the bore's seam line.
      `test_step_intersection_curves.py` passes no mesh bounds to the reader
      for this reason.
- [x] **G-5. OCP moves sphere-face volumes.** Fixed 2026-12-18 (run
      `agent/2026-12-18-step-pcurves`): the file now carries every edge's
      pcurves (`spec/meshing-export.md` §6.4, "Pcurves"), OCP uses them, and its
      volume of the lens reads 1e-10 off; all 24 cells pass and left
      `tests/grid_xfail.toml`. Test: `tests/test_step_pcurves.py::test_g5_lens`.
      Was: OCP moved sphere-face volumes when a face's boundary isn't
      an iso-line of the sphere, even with exact geometry. The
      intersection-curve run measured 5.7e-7 (a lens under its closed form
      5π/12). The geometry grid finds 2.8e-5 of the lens (1.1e-5 of the
      operands, over the 1e-6 bar): `sphere:sphere:*:overlap:none|rotate`,
      two radius-0.5 spheres 0.4218 apart, read 0.2119702 against the closed
      form 0.2119761 (24 cells, also with `rv-arc-on`). Not the kernel: every
      vertex lies on both spheres and the cut plane to 1e-16, OCP's own
      `BRepAlgoAPI_Common` of the same spheres reads 1e-10 off, the declared
      uncertainty makes no difference, and the same lens built along a
      sphere's pole axis reads exactly. OCP rebuilds the pcurves by
      projection; the cut circle passes 0.0128 from sphere A's pole, and the
      projected B-spline pcurves stray up to 1.7e-3 from the circle
      (`ShapeFix_Edge.FixAddPCurve` at 1e-12 gives the same). Writing pcurves
      (`SURFACE_CURVE` / `PCURVE`) in the STEP file would probably remove it,
      and help any reader. Pinned as wrong volumes in `tests/grid_xfail.toml`.
- [ ] **This OCP build can't turn shape healing off on read**
      (`STEPControl_Reader.GetShapeProcessFlags` returns an unbound
      `std::bitset`). So "OCP accepts the file" is checked as no load or
      transfer messages, face counts equal the kernel's, and tolerances at
      OCP's floor, not as a read without healing.

## From the STEP pcurves run (2026-12-18)

From `agent/2026-12-18-step-pcurves` (`notes/unsupervised-2026-12-18-step-pcurves.md`).
Found while building `tests/test_step_pcurves.py`'s parts; each was replaced
there by a part that works, so none is pinned.

- [x] **A closed path of one full-turn segment, cut through its centre, fails
      the boolean.** Fixed 2026-12-18 (run `agent/2026-12-18-mesher-causes`, `notes/unsupervised-2026-12-18-mesher-causes.md`): such a segment makes a face that wraps its own seam, which the boolean can't cut across; a boolean's operand is built with it as two half turns (a primitive alone keeps its seamed face, as its STEP file needs). Was: A torus revolved from one full-circle arc, less a half space
      through its centre (or any centre): "open result: edge 26 has 1
      coedges". An extruded closed ellipse path of one `ellipse_arc_to` from 0
      to 2π, less a tilted half space through its centre: "boolean: cut pcurve
      leaves its face uv domain". The same shapes built from two half-turn
      segments pass. Minimal case: `js.difference(torus, half_space)` with the
      torus `Path2D().start_contour(0.85, 0).arc_to(0.6, 0, 0.25, 0, 2π)` revolved
      and the half space above the plane through the origin with normal
      (0.3, 0.2, 1).
- [x] **`Node.faces()` can't describe an extruded full circle's wall** (fixed 2026-12-18 (run `agent/2026-12-18-mesher-causes`, `notes/unsupervised-2026-12-18-mesher-causes.md`): a face whose outer loop encloses no area in 3D is described from the surface at its uv centroid). Was:
      "cannot compute center for face 2" (a seamed extrusion wall, one
      full-circle `arc_to`). The solid compiles and exports; only the
      description fails.
- [ ] **Fitted pcurves add export time on elliptic extrusion walls.** A tube
      under the grid's scale (an elliptic `SURFACE_OF_LINEAR_EXTRUSION`) crossing
      another: export 1.4 s -> 4.0 s (`rv-par:rv-par:cross:scale`, union; the
      group 20 s -> 27 s). The fit projects onto the wall at every sample;
      memoizing the projection took it from 26 s to 4 s, and where the rest
      goes isn't measured.

## From the gap-4 cone and torus run (2026-12-18)

From `agent/2026-12-18-gap4-cone-torus` (`notes/unsupervised-2026-12-18-gap4-cone-torus.md`).

- [ ] **Decision 6 (OCP's pcurves on the cone and torus): no cell needed an
      entry.** OCP reads every elliptic cone and torus of the grid and of
      `tests/test_gap4_cone_torus.py` back as a valid solid within the tests'
      tolerance. Measured 2026-12-18, the cone (radius 0.5, height 1.2) and the
      torus (0.6, 0.25) alone under the scale, rotate-then-scale and shear maps:
      OCP's volume 1.4e-10 and 2.3e-10 relative off the closed form. The cone's
      apex row is on the local axis by construction (`principal_turn`), so the
      ellipsoid's pole problem (above, run 1's entry) doesn't arise. `PCURVE`s
      stay the next STEP item. (2026-12-18: written since run
      `agent/2026-12-18-step-pcurves`; OCP keeps the written ones and reads the
      elliptic cone and torus cut by a plane 5e-10 and 1.4e-9 off.)
- [x] **A torus cut by a plane near one of its tangent planes** (fixed 2026-12-18 (run `agent/2026-12-18-mesher-causes`, `notes/unsupervised-2026-12-18-mesher-causes.md`): the marcher halved its step wherever the normals' cross product grew while approaching a low one, so it stopped as Singular at the neck's positive minimum; it now steps through a minimum above `singular_stop`. The offset sweep through the band passes at three scales, circular and elliptic)
      (found 2026-12-18, gap 4 run 2). A plane whose offset is within
      about a fifth of the minor radius of a tangent plane of the tube (the
      section has a narrow neck) fails "coedge pcurve is inconsistent with
      its 3D curve" at the marched section's end, for the circular torus too.
      Minimal case: the torus (0.6, 0.25) at (0.1, -0.2, 0.05) intersected with
      the half space below the plane with normal (0.3, 0.2, 1) at offset 0.05
      from its centre (tangent planes at ±0.060); offsets 0 and 0.1 pass. An
      affine map keeps tangency, so the elliptic torus fails the same planes.
      Not in the grid (its planes cut the torus elsewhere).
- [ ] **Slow meshes of a cone cut off its axis** (found 2026-12-18, gap 4
      run 2). A cone whose face is trimmed by a curve that is not a row of
      constant `v` (a tilted plane, an elliptic cone cut by a plane that the
      map tilts in its frame) is meshed by Delaunay and refined; refinement
      near the apex reaches its pass cap. A circular cone cut by a tilted
      plane: 16,564 triangles in 0.66 s; the elliptic cone under the shear map
      minus a box: 25,946 in 2.2 s (126 triangles, 0.01 s, when the cut is a
      row). Valid, watertight meshes; only the cost.
- [x] **The in-repo STEP reader is slow on marched edges over the torus's
      B-spline form** (2026-12-18): it projects each edge sample onto the 9 × 9
      rational form in Python, 4 s for a torus alone and 137 s for a torus cut
      by a tilted plane. `tests/test_gap4_cone_torus.py` checks the forms with
      the reader in one test per map and relies on OCP elsewhere. A vectorized
      projection (or the edges' pcurves) would let every case use it.
      Fixed 2026-12-18 (run `agent/2026-12-18-step-pcurves`): the reader checks
      each edge against its pcurves and projects only where the surface on the
      pcurve isn't within the bound already; the elliptic torus alone 3.8 s ->
      1.1 s, cut by the tilted plane 128 s -> 3.1 s, the elliptic cone cut by a
      plane 20 s -> 0.5 s. `test_gap4_cone_torus.py` still runs the reader in
      one test per map; it could now run it in every case.

## From the gap-4 ellipsoid run (2026-12-18)

From `agent/2026-12-18-gap4-ellipsoid` (`notes/unsupervised-2026-12-18-gap4-ellipsoid.md`).

- [x] **STEP edges on the B-spline surface carry no pcurve.** Fixed
      2026-12-18 (run `agent/2026-12-18-step-pcurves`): every edge on it carries
      a pcurve fitted in the rational form's (s, t); the measured case below
      reads back 3.5e-11 off (`test_step_pcurves.py::test_a_part_on_the_bspline_surface`).
      Was: a reader
      projects each edge onto the rational B-spline form itself. Near a pole
      (a degenerate row of control points) that projection is badly
      conditioned: with the poles off the ellipsoid's principal axes OCP's
      pcurves strayed 8e-3 and its volume 5e-5 relative. The `sphere`
      primitive is now built in its principal frame, which avoids it; a
      revolve's sphere face (`rv-arc-on`) can't be, so a revolved ellipsoid
      under a rotation then a scale keeps its poles where the revolve's axis
      goes. Measured 2026-12-18: a revolved semicircle mapped by the rotation
      then scale of `test_gap4_ellipsoid`, cut by the prism, reads back 5e-5 to
      9e-5 off the same solid built from `sphere` (the box cut 9e-7; the axis
      scale exact; the shear 3e-6). The grid scales along the axes only, so no
      cell sees it. Writing `SURFACE_CURVE`s with a `PCURVE` in the B-spline's
      (s, t) would fix it for every reader.
- [ ] **A ruled wall with a curved side, meshed as a strip**: fixed in
      `try_mesh_ruled` (a side with samples between its ends is not a ruling);
      `try_mesh_strip` takes such sides as chains already. No other case found.

## From the gap-2 torus-plane run (2026-12-17)

From `agent/2026-12-17-gap2-torus-plane` (`notes/unsupervised-2026-12-17-gap2-torus-plane.md`).

- [x] **The grid doesn't mesh its cells.** Closed 2026-12-18 (run
      `agent/2026-12-18-grid-mesh-check`): every non-empty cell is meshed,
      in every class; a failure is pinned on G-8. The full grid takes 506 s
      with it (447 s without). Was: it read each STEP file back through OCP
      and checked the volume, but never called `mesh()`; meshing the 88 gap-2
      cells found 4 that failed.
- [ ] **A face meshed by the patch grid, a ruled wall or a strip can't avoid
      a chord another face took first.** Only ear clipping looks at
      `used_diagonals`; the order of faces decides. Every face's edges are
      recorded since this run, so a strip meshed *before* an ear-clipped face
      is safe; one meshed after isn't. No case found.
- [ ] **A spiric section's STEP edges are `INTERSECTION_CURVE`s, not the
      exact quartic.** STEP has no spiric entity; the Villarceau circles
      (bitangent plane) are circles but are marched like any other section.
      Exact circles there would be a special case with its own tests.

## From the gap-1 extrusion run (2026-12-17)

From `agent/2026-12-17-gap1-extrusion`
(`notes/unsupervised-2026-12-17-gap1-extrusion.md`).

- [x] **Two-face slivers don't mesh.** Closed 2026-12-18 (run `agent/2026-12-18-mesher-causes`, `notes/unsupervised-2026-12-18-mesher-causes.md`): the sliver case passed at the run's base (an earlier run's mesher fixes), at three scales and y from 0.08 to 0.12; `sphere:ex-cubic:a-b:cross:rotate` failed only at a 1e3 scale, at a pole, where the mesher's same-point test compared a 3D distance with a uv-sized tolerance (now the face's 3D size). Was: A wavy (cubic) extrusion minus a
      half-size stadium crossing it 0.008 below the wavy wall's bump (tool
      centred at y = 0.1 in `test_gap1_extrusion.py`'s `crossing`) leaves a
      sliver solid of two faces, an arc-wall piece and a wavy-wall piece,
      bounded by one closed section loop. The b-rep is valid (OCP, 2
      solids); the mesher triangulates both faces from the same boundary
      samples with the same diagonal, so a mesh edge has 4 triangles and the
      watertight check fails. Likewise `sphere:ex-cubic:a-b:cross:rotate`
      passes the grid (which doesn't mesh) but `mesh()` fails with "mesh
      edge has more than two incident faces" near a 0.004 piece of section
      between the sphere's split edge and the cap. Fix: split an interior
      diagonal that another face's triangulation also uses.
- [ ] **A crossing tool whose edge touches a wall's apex** (the pillow tool
      at y = 0.1: its corner line at y = 0.5 against the pillow wall's apex
      at y = 0.5) works at scale 1 and fails at 1e-3 and 1e3 ("mesh edge is
      on an open boundary", "loop is self-intersecting"). A tangent contact
      of an edge with a curved wall (R3 handled surfaces) hasn't been
      looked at.
- [x] **The 48 + 18 gap-1 re-pins on G-6.** Closed 2026-12-19 (run
      `agent/2026-12-19-g6-flush-faces`): all pass, by G-6's causes 1 and 2
      (`notes/g6-causes.md`). Was: the flush or stacked cells of
      curved walls against cones, and of an arc, quadratic or cubic
      extrusion stacked on or flush with `rv-angled`, now reach the boolean
      and fail as G-6 does ("cut pcurve leaves its face uv domain", "open
      result"): the flush caps' curved-outline pass misses short arc and rim
      pieces inside a cone's base. They are G-6's, not gap 1's.

## From the R3 tangency run (2026-12-17)

From `agent/2026-12-17-r3-tangency` (`notes/unsupervised-2026-12-17-r3-tangency.md`).

- [x] **`test_boolean_errors`' two operand-context tests skip.** Closed
      2026-12-17 (gap-1 run, `notes/gap1-extrusion-base.md`): they stay
      skipped. jef allowed an extrusion × torus or Bézier-revolve input, but
      those fail with a `ValueError` ("unsupported surface pair"), and the
      file's `failure()` catches `RuntimeError` only; changing that changes
      the acceptance test. Inputs that fail by bug with a `RuntimeError`
      would go stale like the last one. Was:
      `test_classification_failure_names_operation_and_operands` and
      `test_uv_domain_failure_has_operand_context` used the bore through a
      cone's apex as an input known to fail; it works since R3, so by the
      file's design they skip ("pick a new failing example"), and the
      operand-span format is untested in Python. A new input changes an
      acceptance test's input and expected spans: jef's call. Candidates are
      inputs unsupported by design, failing inside the boolean (not at a
      transform): the grid's out-of-matrix cells, e.g. a curved extrusion
      wall against a cylinder (gap 1) or a torus against a tilted plane
      (gap 2), which last only until those gaps close.
- [x] **`spec/boolean-ops.md` §3.2 still calls a section tangent to a
      sphere's equator or seam meridian unsupported,** fixed 2026-12-17
      (gap-1 run, step 0): the sentence now says what is tested. Was: but
      `test_curved_curved[ball-hole-x-tangent-to-equator]` and
      `[ball-hole-z-tangent-to-seam]` pass at 3 scales (since 2026-12-16).
      Whether every such contact works hasn't been checked; the sentence
      should say what is tested.

## From the R2 split run (2026-12-16)

From `agent/2026-12-16-r2-split` (`notes/unsupervised-2026-12-16-r2-split.md`).

- [x] **R2 kind 4: a face whose loops touch at a point doesn't mesh.**
      Closed 2026-12-17 (run `agent/2026-12-17-r3-tangency`, the second way
      below): the walls are split along their line of tangency, the cap is
      kind 2's figure eight and meshes; no mesh weld. Was:
      `difference(cyl(r 2, z 0..2), cyl(r 1, z -0.5..2.5, centre (0, 1)))`
      and the union (`test_coincident[cylinder-in-cylinder-{difference,union}]`
      × 3 scales, xfail). Since the R2 split each cap's two loops get a
      vertex each at the touch (0, 2) and the b-rep is valid: OCP reads one
      solid of volume 6π (9π for the union), and
      `test_r2_split::test_kind4_*` checks that. `mesh()` fails ("mesh edge
      … is on an open boundary", or "loops 0 and 1 intersect" where the
      touch isn't a sample): the cap's crescent passes the touch twice,
      through two distinct vertices, so its boundary has a zero-length edge
      and a triangulation needs a zero-area triangle, which the mesher
      drops. Two ways forward: weld coincident vertices in the mesh (a
      single mesh vertex there has a manifold link: wall, cusp, wall, cusp),
      a mesher change the run's goal didn't allow; or split the two walls
      along their line of tangency (tangent surface intersection, R3), which
      turns it into kind 2, whose figure-eight loop meshes.

## From the grid-kernel-bugs run (2026-12-16)

Both made `pytest` fail on the run's branch; jef decided both on 2026-12-16
(brief `brief-2026-12-16-r2-policy.md`).

- [x] **`test_curved_curved[cone-apex-clip]` expects 1 solid; the right
      answer is 2.** `difference(cone(radius=1, height=2), cylinder(radius=0.15)
      along x at z = 1.8)` cuts the tip off: for z between about 1.73 and 1.95
      the cone's radius is less than the bore's half-width, so the tip above
      z = 1.95 is a separate solid. Since `b1fab76` (boundary crossings) the
      kernel returns it: OCP reads a body up to z = 1.732 (volume 2.0851) and
      a tip from z = 1.948 to 2 (volume 3.38e-5; the analytic cone above z =
      1.95 is 3.27e-5). Before, the tip was lost, which the test's 1% volume
      check can't see. Fails at all three scales. Fix: `solids=2` for this
      case, which changes `tests/` (a contract change). Fixed 2026-12-16
      (r2-policy brief, decision 1): the case expects `solids=2`.
- [x] **`test_refined_die_is_above_the_floor[d12-oblique-small]` falls
      below the target π/9** (0.138 rad, the floor π/180 holds) since
      `e6cf67e`. The b-rep is the same to 5e-16 (vertices identical, curves
      within 5e-16), yet `print_mesh` leaves a fan of three bad triangles on a
      glyph wall near (0.03, 0.066, -1.279). Before, the die met the target by
      8e-5 rad (0.34917 against 0.34907). This looks like the documented limit
      (`notes/dice-2026-12-print-ready.md`, "Where the target stops": the walk
      to a circumcenter on a curved glyph wall cycles), now on a d12. Fix:
      the developed-chart walk that note proposes, or add the case to
      `BELOW_TARGET` (a test change). Closed 2026-12-16 (r2-policy brief,
      decision 2): in `BELOW_TARGET`. The fix is the developed-chart walk
      under "From the print-ready run".

## From the geometry-grid run (2026-12-15)

Found by the geometry grid (R5): `tests/test_grid.py`, the pinned cells in
`tests/grid_xfail.toml`, the report in `notes/grid-2026-12.md`. Each entry
cites its cells by the reason's tag (`backlog G-n`); counts are of cells in
the full grid. Reproduce one group with
`python tests/grid_runner.py run --groups <A:B:placement:transform> --out /tmp/g.json`
from `tests/`. Fixing these is not in the grid run's scope (decision 1 of
its goal). G-5 is above, with the OCP entries it extends. G-1 to G-4 were
fixed on 2026-12-16 (run `agent/2026-12-16-grid-kernel-bugs`,
`notes/unsupervised-2026-12-16-grid-kernel-bugs.md`): eight commits, each with
a regression test in `tests/test_grid_kernel_causes.py`.

- [x] **G-1. "open result" on a clear overlap** — fixed 2026-12-16, all
      265 cells pass. Was (265 cells, every one a
      named `RuntimeError`, mostly "edge has 1 coedges"). Most only under
      the oblique rotation, in pairs that pass without it: box × sphere,
      box × cone, sphere × cylinder, cone × cone, cylinder × cone
      (`box:sphere:intersection:overlap:rotate`). Without a transform:
      quadratic or cubic extrusions against a plane or a cylinder across
      their walls (`box:ex-quad:*:cross:none`, `cylinder:ex-quad:*:overlap:none`,
      `ex-quad:ex-quad:*:overlap:none`), cone × tube or puck
      (`cone:rv-par:*:overlap:none`), puck × puck crossing
      (`rv-perp:rv-perp:*:cross:none`). Three cells whose only successful op
      can't be cross-checked are pinned here too ("unverified").
- [x] **G-2. "edge endpoints do not match its vertices"** on a clear
      overlap — fixed 2026-12-16, all 99 cells pass. Was (99 cells): numeric curved × curved sections (sphere ×
      cylinder, sphere × cone, cylinder × cone, frustum × frustum,
      `sphere:cylinder:intersection:overlap:none`) and a plane across a cone
      or a puck's rim (`box:cone:*:cross:none`, `ex-line:rv-par:*:cross:none`).
- [x] **G-3. "cut pcurve leaves its face uv domain"** on a clear overlap
      — fixed 2026-12-16, all 136 cells pass. Was (136 cells): a cylinder or tube crossing a tube or frustum
      (`cylinder:rv-par:a-b:cross:none`), quadratic or cubic extrusions
      against each other or a tube (`ex-cubic:ex-cubic:*:overlap:none`). The
      same message as "Sphere minus a long crossing cylinder" above.
- [x] **G-4. A cone × cone numeric curve fails STEP export** — fixed
      2026-12-16 by the boundary crossings and the apex gap (`b1fab76`). Was
      (`cone:rv-angled:intersection:cross:none|rotate`, 2 cells): "it
      doesn't lie between faces on two distinct surfaces". The boolean
      compiles; the export can't name the curve's two surfaces.
- [ ] **G-6. Flush or stacked faces with curved outlines: 5 cells left** (2026-12-19,
      run `agent/2026-12-19-g6-flush-faces`, `notes/g6-causes.md`; 668 of 673 pass).
      Fixed, by cause: coplanar rims weren't split where they cross (284 alone), a
      flush Bézier rim was rebuilt as a sampled cut (162 alone, 637 with the first), a
      stacked ring's equal outer rim wasn't welded (18), two rims sharing corners kept
      two vertices each (9), a plane face's own elliptic rim was clipped as a section on a
      mapped wall (4). Left, all `equal-radii:scale` (mapped revolves moved 0.3 up their
      axis, walls on one elliptic surface):
      - `rv-angled:rv-angled:*:equal-radii:scale` (4), and the minimal case below: the
        stepped revolve (0.15, -0.5), (0.5, -0.5), (0.5, 0), (0.3, 0), (0.3, 0.5),
        (0.15, 0.5) scaled (1, 1.3, 0.7), with itself moved up 0.3 before the scale,
        "open result: edge has 1 coedges" on the inner rim (radius 0.15). Evidence: B's
        mapped wall halves report a uv range of a whole turn (`face_uv_range` 0 to 2π
        for a half), so in `plane_ellipse_clipped_cuts`' rim branch the other half's
        rim tests on their boundary and is attached to both halves (edges of three
        coedges). Two attempts (stall rule): taking the plane face's own rim as the
        section (fixed the tubes, not these), then requiring the rim's middle strictly
        inside the wall half (no change, reverted). Next: why a mapped half's uv loop
        reaches both ends of the turn (its pcurves at the seam), before the rim test.
      - `rv-arc-off:rv-arc-off:union:equal-radii:scale` (1): the tube wall meets the
        half torus with no cap; one wall half isn't split by B's junction circle (one
        candidate, the whole face), likely the same wrapped uv. Intersection and both
        differences pass.

      History: 673 cells
      since 2026-12-18, 454 since 2026-12-16; 458 when found. The counts by message are of the 458), in
      the coincident and touch placements): "cut pcurve leaves its face uv
      domain" (356), "open result: edge has 1 coedges" (90), and a few
      "classification sample lies on the other solid's boundary",
      "Difference had no effect", "coedge pcurve is inconsistent". Bottoms
      flush (`box:ex-cubic:a-b:coincident:none`,
      `cylinder:cylinder:*:coincident:none`) or one shape stacked on the other
      (`cylinder:ex-arc:union:touch:none`, `ex-line:ex-quad:*:touch:none`).
      R4's cases (boxes, the peg in a hole) pass; these are coplanar faces
      whose outlines are curves, offset (X-COPL-C).
      Since 2026-12-16 (run `agent/2026-12-16-r2-split`) it also holds the
      7 X-COPL-C cells that were pinned on R2, 461 cells in all:
      `cylinder:ex-arc:intersection:coincident:*`,
      `ex-arc:rv-par:a-b:coincident:*`,
      `ex-arc:rv-perp:intersection:coincident:*`, "open result: edge has 3
      coedges". They are a flush patch with a curved outline (dimension 2),
      not a non-manifold contact (`notes/r2-non-manifold-options.md`).
      Since 2026-12-18 (run `agent/2026-12-18-gap4-ellipsoid`) it also holds
      68 cells that were pinned on gap 4 (595 in all): scaled tubes and pucks
      (`rv-par`, `rv-perp`, now elliptic extrusions of an annulus or disc)
      coincident with or stacked on a cylinder, a curved extrusion or each
      other, failing as their unscaled twins do (61 by `propose`). 7 were
      re-pinned by hand from the R2/R3 reasons `propose` gave: 3
      `coincident` cells whose twins are G-6, and
      `rv-par:rv-par:*:equal-radii:scale`, two tubes stacked with their annulus
      caps flush. Minimal case, unscaled: `extrude` of an annulus (radii 0.25,
      0.5) united with itself moved up 0.3 fails "open result: edge has 1
      coedges" (an unscaled revolved tube passes: its walls are cylinders).
      Since 2026-12-18 (run `agent/2026-12-18-gap4-cone-torus`) it also holds
      78 cells that were pinned on gap 4 run 2 (673 in all): 73 `coincident`
      and `touch` cells with an elliptic cone (`cone`, `rv-angled`) whose
      unscaled and rotated twins are G-6 too, and 5 `equal-radii:scale`
      cells (`rv-angled:rv-angled:*`, `rv-arc-off:rv-arc-off:union`) whose
      mapped revolves' cylinder walls coincide. Minimal case for those: a
      revolve of the stepped profile (0.15, -0.5), (0.5, -0.5), (0.5, 0),
      (0.3, 0), (0.3, 0.5), (0.15, 0.5) scaled (1, 1.3, 0.7), united with
      itself moved up 0.3 before the scale: "open result: edge has 1 coedges"
      (unscaled it passes). The plane cuts across those walls come out as
      sampled SSI pieces rather than one ellipse.
- [x] **G-7. Coincident quadratic or cubic walls** — closed 2026-12-19 (run
      `agent/2026-12-19-g6-flush-faces`): walls swept along parallel directions from the
      same Bézier are one surface (`same_bezier_wall`, spec §7.6), and Bézier rims have
      exact traces; all 42 cells pass. A reversed copy, a sub-range or a partial overlap
      of two Bézier walls is still the named error (no grid cell). Was (42 cells): a quadratic
      or cubic extrusion against itself (`ex-quad:ex-quad:union:same:none`)
      or stacked on itself, whose walls lie on one surface, gives the named
      error "coincident walls with curved profiles are not implemented". Arc
      walls work.
- [x] **G-8. Doesn't mesh** — closed 2026-12-18 (run `agent/2026-12-18-mesher-causes`, `notes/unsupervised-2026-12-18-mesher-causes.md`): all four causes fixed, no cell is pinned on it (37 cells at step 1 of
      `goal-2026-12-18-grid-mesh-check`, 2026-12-18: 6 clear, 31 other, 0 out;
      2 clear left). The grid's mesh check (`notes/grid-2026-12.md`, "How a
      cell is judged"): the result exports, OCP reads it back with the right
      volume, but `mesh()` with the defaults fails or isn't watertight,
      manifold and outward. Causes, by the mesher's message at step 1:
      1. **Fixed — "face loop # is self-intersecting", a pinch** (22 other).
         A planar face's loop touches itself inside two of its edges, which
         weren't split there. Minimal case: a cylinder of radius 0.5 stood on a
         unit box (`box:cylinder:union:touch:none`); its bottom circle is
         inscribed in the box's top square. Both edges are now split through
         one vertex (a figure eight), and the ear clipper drops the spike that
         leaves (`test_grid_mesh_check::test_a_circle_inscribed_in_a_coplanar_square`).
         Cells: `box` with `cylinder`, `cone`, `rv-par`, `rv-perp`, `rv-angled`
         at `touch`.
      2. **Fixed — "face loop # is self-intersecting", an S-shaped cubic
         sampled as its chord** (4 clear:
         `ex-cubic:rv-arc-on:{union,a-b}:cross:{none,rotate}`). The sampler
         judged flatness by the midpoint alone, which an inflected cubic has on
         its chord; a section circle inside the true outline crossed the chord
         (`test_an_s_shaped_cubic_side_is_sampled`).
      3. **Fixed — "face loop has fewer than three samples", a slit** (9
         other: `cylinder:ex-arc:a-b:touch`, `ex-arc` with `rv-par`, `rv-perp`,
         `rv-angled` at `b-a:touch`). A stadium prism stood on a cap: the
         sections along its flat walls' bottom edges ended inside the cap and
         became inner loops running along one edge and back. They are dropped
         at reassembly (`test_a_prism_stood_on_a_cap_leaves_no_slit`).
      4. **Fixed 2026-12-18 — "mesh edge has more than two incident faces"**: a bridge along a segment another face owns now goes through a Steiner vertex at its uv midpoint (the neck split by a vertex), and other faces' boundary segments are never diagonals (`test_mesher_causes.py`). Was: (2 clear:
         `ex-line:rv-arc-on:b-a:cross:{none,rotate}`, and since gap 4 run 1
         the scaled one too, 3 in all; a sphere or ellipsoid minus the
         pentagon prism). The prism's corner line (wall ∩ cap) pierces the
         sphere at two points; the straight b-rep edge between them is one mesh
         segment, of the cap and the wall. The sphere face has one piercing
         point on its outer loop and the other on a hole, and bridges the hole
         along that same segment (the nearest visible outer vertex). Tried in
         the run (stall rule, three attempts, reverted): recording every
         boundary segment as used before any face is meshed (no effect: the
         bridge, not ear clipping, takes it); also banning boundary segments
         from ear-clip diagonals and splitting a curved edge that shares both
         ends with another (no effect); banning them from bridges too (the
         bridge moves, then ear clipping stalls in the narrow neck between the
         hole and the outer loop). A fix likely needs the neck split by a
         vertex, or the hole bridged across the neck at a third point.

## Test gaps

- [x] **The transform test's oracle swallows panics** (state 1d). Fixed
      2026-12-14 (`9cc79ca`, jef's decision): it skips only the 12 by-design
      errors, by message. Was:
      `_oracle` in `tests/test_boolean_transform.py` catches `BaseException`,
      so the panic above showed up as a skip. Changing it changes an
      acceptance test: jef's call.
- [x] **`test_boolean_errors` has no failing input** (state 1d). Closed
      2026-12-14 (`8b90518`): no input fails with "open result" by design (the
      ones found are non-manifold results), so the message is tested in Rust
      and the Python case stays skipped with that reason. Was: Its example
      (a sphere minus a cylinder tangent to the equator) now succeeds, so the
      "open result" message format is untested. Pick an input that is
      unsupported by design rather than by bug, or it will go stale again.

## From the pre-release cleanup (2026-12-24)

Found while comparing `spec/python-api.md` with the module. Neither was changed.

- [ ] **A glyph without `target_size` keeps the font's winding.** The spec (§3) says
      `font_glyph` normalizes it (outer contours counterclockwise). It does only when
      `target_size` is given (`PathData::prepare_glyph`, `src/path.rs`), and `font_text` is
      the same, so `extrude(font_glyph(DejaVuSans, "I"), 1)` raises "contour 0 winding does
      not match nesting". With `target_size=1` it works. The dice always give a size.
- [ ] **A sphere minus a box with corners exactly on it fails:**
      `difference(sphere(1), cuboid(1, 1, 1))` raises `RuntimeError` ("open result: edge 2
      has 1 coedges"). `cuboid(2, 2, 2)`, whose corners are off the sphere, works.
- [ ] **`export_step` of an empty result writes a file with no solid** and raises nothing;
      `mesh()` raises "mesh is empty". Decide whether it should raise too.
- [ ] **File errors don't name the file,** except `export_step`'s: `export_stl`,
      `export_obj`, `read_stl`, `read_obj` and the font functions give only the system's
      message, such as "No such file or directory (os error 2)".
- [ ] **`spec/geometry.md` §5, "What still has no exact form",** still lists a cone, sphere
      or torus under a map that isn't a similarity; the table above it says those are exact.

## Wanted

- [ ] **LICENSE, DEVELOPMENT.md.** v1 had both; the merged tree has neither
      (they are at `archive/v1`). LICENSE is beta requirement R8a
      (`notes/remaining-work.md`, "Beta release"); DEVELOPMENT.md is not.
      README.md landed with R7 (2026-12-20, branch `agent/r7-docs`).
- [ ] **Rust `///` docstrings, for `help()`** (jef, 2026-12-19). The
      docstrings live in `python/jef_scad/_jef_scad.pyi`, which editors read;
      `help()` reads the module's `__doc__`, which PyO3 takes from `///`
      comments, and 67 of the 77 public names have none. Deferred until a
      Rust crate is released on crates.io, with a way to keep the two
      consistent (one source, or a test comparing them), rather than
      maintaining the text twice by hand (`spec/python-api.md` §9).
- [ ] **Path arguments take `str` only** (found writing the stubs, R7). The
      exporters, `read_stl`/`read_obj` and the font functions take a Rust
      `String`, so `node.export_step(tmp_path / "a.step")` raises
      `TypeError`; Python's convention is `str | os.PathLike` (PyO3: a
      `PathBuf` argument). An API change: the stub's `path: str` would widen
      with it.
- [ ] **`read_stl_py` and `read_obj_py`** (found writing the stubs, R7). The
      extension exports them with a `_py` suffix, and only `jef_scad/__init__.py`
      renames them to `read_stl` and `read_obj`, so `jef_scad._jef_scad` (and its
      stub) carries the suffixed names. Rename them in Rust
      (`#[pyo3(name = "read_stl")]`) and drop the alias: an API change for the
      private module only.
- [ ] **`spec/python-api.md` drift** (found writing the stubs, R7). §3 names a
      `line_to_close()` alias for `close()` that doesn't exist; §1's module
      surface leaves out `pyramid`, `convex_hull`, `font_text` and
      `Node.faces()`, which exist and are in the stub. Fix the spec, or add
      the alias.
- [x] **Runtime dependencies the package doesn't use.** Done 2026-12-22 (run
      `agent/2026-12-22-r8a-local`): no required dependencies, a `viewer` extra
      (`anywidget`, `msgpack`), what `tests/` and `examples/` need in the `dev`
      group, and `click`, `ipykernel`, `jupyter`, `matplotlib` and `plotly` dropped
      (`tests/test_packaging.py`).
- [ ] **The sdist carries the whole repo** (R8b, before the first upload): `notes/`,
      `.devcontainer/`, `agentkit.toml`, `backlog.md` and the rest, 1.9 MB. It builds
      and the repo is public, so nothing is broken; `[tool.maturin] exclude` would
      trim it. jef's call.
- [ ] **`THIRD-PARTY-LICENSES` is made by hand** for `Cargo.lock` and Rust 1.100.1
      (`notes/third-party-licenses.md`); nothing fails when either changes. Check it
      at each release.
- [ ] **Text shaping** (kerning, ligatures) for multi-glyph dice labels,
      e.g. `rustybuzz`. Layout uses horizontal advances only
      (`src/font.rs:27, 62`). Low priority: dice labels are one or two glyphs
      (state 5). From `archive/v1:architecture/index.md`.

## Deferred

- [ ] **STEP import** would need general NURBS (`b_spline_surface` of
      unknown origin), unlike the engine-only fallback
      (`notes/design-decisions.md`, "NURBS fallback: scope"). Behind the NURBS
      fallback, which is not started (state 4, 5).
