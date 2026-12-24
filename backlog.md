# backlog

Raw ideas and mid-session discoveries, triaged in planning (`tdd-plan`). The
roadmap is `notes/remaining-work.md`; this file holds what isn't on it yet,
and the bugs it schedules. Triaged 2026-12-13 against `notes/state-2026-12.md`.

Open entries only. A closed one moves, whole, to `notes/backlog-closed-2026-12.md`, under
the same heading: look there for an entry cited elsewhere (G-1 to G-5, G-7, G-8 and the
rest) that isn't here.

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
- [ ] **This OCP build can't turn shape healing off on read**
      (`STEPControl_Reader.GetShapeProcessFlags` returns an unbound
      `std::bitset`). So "OCP accepts the file" is checked as no load or
      transfer messages, face counts equal the kernel's, and tolerances at
      OCP's floor, not as a read without healing.

## From the STEP pcurves run (2026-12-18)

From `agent/2026-12-18-step-pcurves` (`notes/unsupervised-2026-12-18-step-pcurves.md`).
Found while building `tests/test_step_pcurves.py`'s parts; each was replaced
there by a part that works, so none is pinned.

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
- [ ] **Slow meshes of a cone cut off its axis** (found 2026-12-18, gap 4
      run 2). A cone whose face is trimmed by a curve that is not a row of
      constant `v` (a tilted plane, an elliptic cone cut by a plane that the
      map tilts in its frame) is meshed by Delaunay and refined; refinement
      near the apex reaches its pass cap. A circular cone cut by a tilted
      plane: 16,564 triangles in 0.66 s; the elliptic cone under the shear map
      minus a box: 25,946 in 2.2 s (126 triangles, 0.01 s, when the cut is a
      row). Valid, watertight meshes; only the cost.

## From the gap-4 ellipsoid run (2026-12-18)

From `agent/2026-12-18-gap4-ellipsoid` (`notes/unsupervised-2026-12-18-gap4-ellipsoid.md`).

- [ ] **A ruled wall with a curved side, meshed as a strip**: fixed in
      `try_mesh_ruled` (a side with samples between its ends is not a ruling);
      `try_mesh_strip` takes such sides as chains already. No other case found.

## From the gap-2 torus-plane run (2026-12-17)

From `agent/2026-12-17-gap2-torus-plane` (`notes/unsupervised-2026-12-17-gap2-torus-plane.md`).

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

- [ ] **A crossing tool whose edge touches a wall's apex** (the pillow tool
      at y = 0.1: its corner line at y = 0.5 against the pillow wall's apex
      at y = 0.5) works at scale 1 and fails at 1e-3 and 1e3 ("mesh edge is
      on an open boundary", "loop is self-intersecting"). A tangent contact
      of an edge with a curved wall (R3 handled surfaces) hasn't been
      looked at.

## From the geometry-grid run (2026-12-15)

Found by the geometry grid (R5): `tests/test_grid.py`, the pinned cells in
`tests/grid_xfail.toml`, the report in `notes/grid-2026-12.md`. Each entry
cites its cells by the reason's tag (`backlog G-n`); counts are of cells in
the full grid. Reproduce one group with
`python tests/grid_runner.py run --groups <A:B:placement:transform> --out /tmp/g.json`
from `tests/`. Fixing these is not in the grid run's scope (decision 1 of
its goal). G-5 was with the OCP entries it extends. G-1 to G-4 were
fixed on 2026-12-16 (run `agent/2026-12-16-grid-kernel-bugs`,
`notes/unsupervised-2026-12-16-grid-kernel-bugs.md`): eight commits, each with
a regression test in `tests/test_grid_kernel_causes.py`.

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

## From the first-use fixes (2026-12-24)

What the survey of first-try models still finds: 99 of 588 results, by likely cause. The
table and method are in `notes/first-try-survey-2026-12.md`; `python
tests/first_try_survey.py` reruns it. In every kind some change of 0.01 to one shape's place or
size works. Causes named "likely" were not traced.

- [ ] **A box edge along a cylinder's side, with both ends flush** (16 results). All four
      operations of `cylinder(1, 1)` and `cuboid(1, 1, 1)`: "open result". A box of height 2
      works, and so does one 2 x 2 x 1. Likely the flush caps, whose rims are tangent at the
      shared corners.
- [ ] **A cylinder standing on a sphere's equator, same radius** (16). All four of `sphere(1)` and
      `cylinder(1, 1)`: "open result: edge 0", the shared rim. Radius 0.5 works, and so does a
      radius-1 cylinder that runs right through.
- [ ] **Two round solids on the same base circle** (10). Union and intersection of `cylinder(1, 1)`
      and `cylinder(1, 2)`; intersection and difference of `cylinder(1, 1)` and `cone(1, 1)`.
      Different base radii work.
- [ ] **A cylinder or cone whose flat base lies in the plane of a sphere's equator, off centre** (24).
      All four of `sphere(1)` and `cylinder(1, 2).translate(1, 0, 0)`, and at 0.7 too. With the base
      0.3 lower it works.
- [ ] **A box corner on a cone's apex** (9). `difference(cuboid(1, 1, 1), cone(1, 1))`: "cannot project
      onto face". The apex has no angle; `pcurve_for_edge_on_face` needs a fallback there.
- [ ] **A round solid that just fits inside a box** (6). `cuboid(2, 2, 2)` with, at (1, 1, 1),
      `cylinder(1, 1)` (union doesn't mesh; intersection and difference "open result"),
      `cylinder(1, 2)` (union: "mesh vertex 72 is isolated"), and `sphere(1)` or `cone(1, 1)`
      (OCP reads the difference's STEP file as 2 solids). Radius 0.9 works.
- [ ] **A cylinder or cone and a sphere at (1, 1, 1)** (16). `cylinder(1, 1)` with `sphere(1)` or
      `sphere(2)`: "open result". `cylinder(1, 2)` or `cone(1, 1)` with `sphere(2)`: "edge
      endpoints do not match", 2e-9 apart, just over the tolerance.
- [ ] **A sphere minus a cone inscribed in it exports inside out** (2). The solid and its mesh are right,
      but OCP reads the STEP file of `difference(sphere(1), cone(1, 1))` with volume -pi.
      The two parts of the result meet along the whole base circle. A cone of radius 0.99 works;
      the same cone lowered by 0.01, whose rim then sticks out by 5e-5, raises "open result".
- [ ] **A cylinder and a cone crossing at a rim take half a minute**, `cylinder(1, 1)` with
      `cone(1, 1).translate(1, 0, 0)`, about 27 s per operation; at 0.9 it is under 3 s. The
      results are right.

## Wanted

- [ ] **DEVELOPMENT.md.** v1 had one (`archive/v1`); the merged tree has none. The beta
      doesn't need it.
- [ ] **Rust `///` docstrings, for `help()`** (jef, 2026-12-19). The
      docstrings live in `python/jef_scad/_jef_scad.pyi`, which editors read;
      `help()` reads the module's `__doc__`, which PyO3 takes from `///`
      comments, and 67 of the 77 public names have none. Deferred until a
      Rust crate is released on crates.io, with a way to keep the two
      consistent (one source, or a test comparing them), rather than
      maintaining the text twice by hand (`spec/python-api.md` §9).
- [ ] **Text shaping** (kerning, ligatures) for multi-glyph dice labels,
      e.g. `rustybuzz`. Layout uses horizontal advances only
      (`src/font.rs:27, 62`). Low priority: dice labels are one or two glyphs
      (state 5). From `archive/v1:architecture/index.md`.

## Deferred

- [ ] **STEP import** would need general NURBS (`b_spline_surface` of
      unknown origin), unlike the engine-only fallback
      (`notes/design-decisions.md`, "NURBS fallback: scope"). Behind the NURBS
      fallback, which is not started (state 4, 5).
