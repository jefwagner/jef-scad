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

- [ ] **G-6. Flush or stacked faces with curved outlines: 1 cell left** (2026-12-19,
      run `agent/2026-12-19-g6-flush-faces`, `notes/g6-causes.md`; 668 of 673 pass).
      Fixed, by cause: coplanar rims weren't split where they cross (284 alone), a
      flush Bézier rim was rebuilt as a sampled cut (162 alone, 637 with the first), a
      stacked ring's equal outer rim wasn't welded (18), two rims sharing corners kept
      two vertices each (9), a plane face's own elliptic rim was clipped as a section on a
      mapped wall (4). Left, all `equal-radii:scale` (mapped revolves moved 0.3 up their
      axis, walls on one elliptic surface):
      - `rv-angled:rv-angled:*:equal-radii:scale` (4) **pass since 2026-12-24** (run
        `agent/2026-12-24-shared-edges`, which wasn't after them; which change did it wasn't
        traced). The minimal case they gave **still fails**, checked on that kernel: the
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

## From the shared edges (2026-12-24)

From `agent/2026-12-24-shared-edges` (`notes/unsupervised-2026-12-24-shared-edges.md`). The survey of first-try
models has no failure left. These are what random models and probes still find.

- [ ] **OCP adds the volume of one lens-shaped cavity instead of removing it.**
      `difference(cuboid(6, 6, 4), lens)` with the lens of two unit balls exactly 1 apart, each
      through the other's centre, anywhere inside the box: the file reads as invalid with volume
      144 + 1.309. The solid and its mesh are right. At 0.9998 or 1.0002 apart, or with the balls
      turned so that their seams miss the lens's middle, it reads right. It touches nothing
      and is as old as the exporter. Not traced inside OCP; what was tried is in
      `notes/shared-edges-diagnosis.md`. Decision 3's error doesn't cover it, so it is the one
      known STEP file that is misread without a word.
- [ ] **Slivers thinner than the vertex snap** raise an error: a ball on a rod's end turned 0.003
      rad off the rod's axis (sweep `rod` 526: "classification sample lies on the other solid's
      boundary"), 0.006 rad (`rod` 93), and a box corner on a cone whose cut leaves the box's edge
      by 5e-7. Traced: two curves are within 1e-6 of the model of each other for longer than
      the piece between them.
- [ ] **The default mesh can't fit between a rim and an edge nearer than its chords.** Sweep
      `corner-on-wall` 100, a box corner 0.002 inside a cylinder's rim of radius 1.6: `mesh()`
      raises "loop 0 is self-intersecting". `linear_deflection=0.005` works. Traced: the rim is
      sampled without looking at what is near it.

## From the flush unions (2026-12-24)

Found by the run `agent/2026-12-24-flush-unions` (`notes/flush-unions.md`). Each raises an error; none gives a
wrong solid. The first three come from the sweep: `F` is `tests/flush_union_sweep.py`, and `F.run(base, seed)`
repeats a model.

- [ ] **Two tools, one of which just reaches the box's outside from within.** `cuboid(6, 4, 1)` minus the
      hulls of (1.5, -1, -0.5), (1.5, 1.5, 3), (1.5, 2.5, 3), the same at x = 2.5, and (1.5, 5, 0),
      (2, 0, 0.5), (3.5, 1.5, 4), (5.5, 0, -0.5), (6, 2, -1): "failed to triangulate face with holes" when
      turned. The second one's corner (2, 0, 0.5) is on the box's front. One tool that does this works. Also
      `box corner` 255 and `floor and wall` 178 (an edge, not a corner) and `not flush` 0 ("two Forward
      coedges").
- [ ] **An edge that rests on a wall, half covered by another part.** `box corner` 275, base first and base
      last: a hull's edge from (1, 3, 3) to (3, 3, 3) is on the wall's front, a second hull covers it from
      x = 1.85. The union touches itself along the rest: "more than two incident faces".
- [ ] **Two sloped tools whose edges pass 1.4e-5 apart**, on a model 9 across: `not flush` 10, only turned:
      "endpoints do not match its vertices". The gap is near the vertex snap, 1e-6 of the model.
- [ ] **Uniting 2D outlines.** A letter that a font draws as overlapping outlines (15 of the test font's 525
      characters up to U+024F: ÇçęŞşŲƠơƯưǪǫǬǭȩ) can't be extruded: a `ValueError` that says so. A union of
      `Path2D`s would allow it, and text with touching letters as one outline. Extruding the outlines apart
      and uniting the solids is the way round, once a path can be taken apart by contour.
- [ ] **A path drawn with a repeated point can't be meshed.** `line_to(4, 0).line_to(4, 0)`: `finish()` takes it,
      `mesh()` says "failed to triangulate face with holes". Refuse it in `finish()`, or drop it, as the font
      reader does since this run.
- [ ] **Letters of other fonts.** "Ư" in DejaVu Serif Italic: its outlines overlap by less than the check can
      tell, so `mesh()` says "loops 0 and 1 intersect". "N" in cmsy10: an edge very near a curve,
      "self-intersecting" at the default deflection. 8 characters in 6 DejaVu fonts (Ɩ, Ƨ, Ɔ, ƹ, ƺ) can't be
      read: "degenerate contour segment", a first curve whose control point is its start.
      `LastResortHE-Regular`, a font of placeholders, can't be meshed at all.

## From the docs site (2026-12-24)

Found by writing the site's examples (run `agent/2026-12-24-docs-site`), on the kernel of `09e2d88`. None was
traced. The two ordinary models, a rib in a corner and the letter "a", are closed.

- [ ] **A torus against a cylinder, cone, sphere or torus off its axis is unsupported,** a
      `ValueError` that names the pair. So a round hole or a drilled grip can't cut a rounded edge
      that a revolved arc made: the usual way to make one, since there are no fillets. The README
      didn't say so until now. `difference(torus, cylinder(0.5, 4).translate(3, 0, -2))`.
- [ ] **`faces()` gives a curved face a `center` off the surface and an arbitrary `normal`.**
      `cylinder(2, 5).faces()[0]`: center (0, 0, 2.5), on the axis. A drilled hole's two half
      walls get the same normal. `center` is the centroid of the outline's points (`face_center` in
      `src/py.rs`), right for flat faces only; `face_center_uv`, beside it, does it right. The
      docstring now says flat faces only.
- [ ] **`dice.print_mesh` leaves thin triangles on curved faces.** `print_mesh(cylinder(4, 9))` keeps
      an angle of 2.5° (128 triangles in `remaining_bad`), a ball 5.6°, a cone 2.9°; flat faces
      reach the 20°. The docstring promised every face, and now says flat ones. Dice are fine.

What the site still lacks: pictures you can turn, a version of the site per release, and a page on
the viewers' look (they need a browser to draw, so that page has no picture).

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
