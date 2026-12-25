# changelog

Milestones, newest first: coarser than `git log`. v1's history is at
`archive/v1:CHANGELOG.md`.

## 2026-12-25 — 0.1.0, the first release

jef-scad is on PyPI: `pip install jef-scad`, for Python 3.12 or later, on Linux (x86_64 and ARM),
macOS (Intel and ARM) and Windows. It is a beta: the API may still change before 1.0.

- **What it does:** exact solid modelling in Python. Primitives, 2D profiles, extrusions, revolves
  and booleans keep their exact surfaces until export, to STEP for CAD and CNC, or to a mesh at the
  resolution you choose for 3D printing. Engraved dice are its first application.
- **What it can't do yet** normally raises a named error. The README and the docs' limits page list
  the cases, and the few known results that are wrong without one.
- **The docs are online:** <https://jefwagner.github.io/jef-scad/>.
- **How it is released:** a tag on `main` builds, tests and checks the files, and uploads them once
  jef approves, with no stored token. A rehearsal on TestPyPI came first. `notes/releasing.md` is
  the guide for later releases.
- **Checked after the upload:** the six files on PyPI are the ones CI built and tested, byte for
  byte, and the README's examples run on a clean install from PyPI.
- This completes the beta's gates, R1–R8b. Next: plan 0.1.1, starting with `backlog.md`.

## 2026-12-24 — Sloped parts on flush unions, and every letter of a font

Goal: `goal-2026-12-24-flush-unions.md`, an unsupervised run on `agent/2026-12-24-flush-unions`
(`notes/unsupervised-2026-12-24-flush-unions.md`). It fixed the two ordinary models that the docs
site's examples found failing.

- **A rib in the corner of two united boxes works,** in any order, and so do sloped parts on, through
  or cut from boxes that line up flush. A ray that asks whether a point is inside a solid stopped at
  the size of one box's wall, not at the edge of the merged face. Seven smaller causes are fixed too
  (`notes/flush-unions.md`).
- **It was sometimes silently wrong:** in 2 of 3000 random models a union lost a part's volume without
  an error. Now none does, and 17,993 of 18,000 results are right (10,400 before).
- **Every letter of DejaVu Sans up to U+024F is a solid,** "a" and "u" among them, but for 15, like "Ç",
  whose mark overlaps the letter in the font. Those are a `ValueError` that says so; until now
  `export_step` wrote them as wrong STEP files.
- Next: the release (R8b).

## 2026-12-24 — The docs site: tutorials, guides and an API reference

Goal: `goal-2026-12-24-docs-site.md`, an unsupervised run on `agent/2026-12-24-docs-site`
(`notes/unsupervised-2026-12-24-docs-site.md`). The first release needs documentation online, and
a PyPI page can't be edited after the upload.

- **A site in `docs/`,** for someone who knows Python and has never seen jef-scad: four tutorials (a
  bracket, a knob, a nameplate, a die), seven guides, the limits with what the errors mean, and
  every public name, grouped by purpose.
- **Every example runs as a test,** and the build draws every picture from the code beside it.
- **The reference comes from the stub and the docstrings,** and the quickstart and the limits
  from the README, so nothing is written twice.
- **Not online yet:** jef installs `notes/ci/docs.yml`, and merging `dev` into `main` publishes it.
- Writing it found five kernel bugs or gaps, now in `backlog.md`. Two are ordinary models: a rib in
  the corner of two united boxes, and text with an "a" in the test font. The README says how to get
  round both.
- No kernel change, and no function's behaviour or signature changed.
- Next: the release (R8b).

## 2026-12-24 — Shared edges: round-ended rods, touching cavities, and shapes that line up

Goal: `goal-2026-12-24-shared-edges.md`, an unsupervised run on `agent/2026-12-24-shared-edges`
(`notes/unsupervised-2026-12-24-shared-edges.md`). It went after the causes of the 99 failures the
first-use survey left, not the cases.

- **Round-ended rods work:** a ball on a cylinder's end, at either or both ends, any way round.
- **STEP files of cavities that touch the outside read back right:** a ball cut from the box it
  just fits in, a cone from its ball.
- **So does everything else in the survey:** 588 of 588 (489 before), and 764 of 764 (483) in a new
  set with the round shapes turned. No case is handled by name: the causes are in
  `notes/shared-edges-diagnosis.md`.
- **1600 random models of eight kinds of contact** found over a dozen more causes, most of them older
  than this run. One had dropped a cavity without an error. 6397 of 6400 results are now right; the
  other three raise an error.
- **Some models are much faster:** a cone's tip on a cylinder's rim takes 0.2 s, not 27, and a
  cone cut at an angle meshes with far fewer triangles.
- Both full suites match the base result by result, except four grid cells that now pass.
- Left, in `backlog.md`: one lens-shaped cavity that OCP misreads from its STEP file, slivers thinner
  than the vertex snap, and rims nearer to an edge than the default mesh can follow.
- Next: the release (R8b).

## 2026-12-24 — First-use fixes: unsized text, export errors, a unit sphere minus a unit box

Goal: `goal-2026-12-24-first-use-fixes.md`, an unsupervised run on
`agent/2026-12-24-first-use-fixes`
(`notes/unsupervised-2026-12-24-first-use-fixes.md`). It closes the pre-release cleanup's six
findings: things a new user meets in the first few minutes.

- **A unit sphere minus a unit box works,** with the other three operations, at any scale and
  rotation. It took four fixes to the boolean kernel. One is wider than this pair: a small curved
  solid away from the origin could vanish from a result without an error.
- **Text made without a size can be extruded.**
- **File errors name the file,** and exporting an empty result to STEP raises instead of
  writing an empty file.
- **A survey of first-try models:** plain shapes at default positions and simple offsets, 588 results.
  418 were right before the fix, 489 after. The other 99 are in `backlog.md` by likely cause,
  and in the README's limits with a way around.
- Both full suites match the base result by result.
- Next: the release (R8b); whether any of the survey's failures must be fixed first is jef's call.

## 2026-12-24 — Pre-release cleanup: path arguments, the sdist and the license check

Goal: `goal-2026-12-24-pre-release-cleanup.md`, an unsupervised run on
`agent/2026-12-24-pre-release-cleanup`
(`notes/unsupervised-2026-12-24-pre-release-cleanup.md`). Small things that are cheaper to
change before the first PyPI upload. No geometry changed.

- **`pathlib.Path` works wherever a file path is taken:** the STEP, STL and OBJ exporters
  and readers, the font functions, the dice helpers and `MeshViewer`.
- **The source package is about half the size,** 1.0 MB. It holds the source, the tests and
  what building needs, not the notes or the project's own tooling. A test checks it.
- **Outdated license notices now fail a test:** when a linked crate or CI's Rust version
  changes, it says what changed.
- **`spec/python-api.md` matches the module again.** Comparing them turned up two bugs and
  three smaller gaps, now in `backlog.md`; the main one is that a glyph made without a size
  can't be extruded.
- **`backlog.md` holds open entries only;** closed ones are in
  `notes/backlog-closed-2026-12.md`. The compiled module's private `read_stl_py` and
  `read_obj_py` are now `read_stl` and `read_obj`.
- Next: the release (R8b).

## 2026-12-24 — Renamed: jefscad is now jef-scad

Brief: `brief-2026-12-23-rename.md` (Part 2). Names only: no change to behaviour, the API,
the version or any dependency.

- **The name now matches jef's other packages** (`jef-cut`), and changes before anything is
  on PyPI. The package and the repo are `jef-scad`, the import is `jef_scad`, and the
  compiled module is `_jef_scad`. There is no alias: `import jefscad` fails.
- **Exported files say jef-scad:** the STEP header and default product name, and the STL
  headers.
- **Every test gives the same result as before the rename,** compared one by one against a
  base recorded first (`notes/rename-base.md`): `cargo test` 281 passed, 2 ignored; `pytest`
  3700 passed, 23 skipped; the grid 8383 passed, 5 xfailed. Tests changed names only.
- **An older checkout needs a clean-up:** delete `python/jefscad/` and uninstall `jefscad`
  (`AGENTS.md`, "Build and test"). Entries below, and dated notes, keep the old name.
- CI needs jef's edit to `.github/workflows/wheels.yml`, which looks for the old wheel name.
  Next: the release (R8b).

## 2026-12-23 — R8a done: CI builds the wheels on five platforms

Roadmap order item 12, the CI half (PR #36); R8a is closed.

- **Every pull request into `dev` now builds and smoke-tests the wheels** for Linux
  x86_64 and aarch64, macOS Intel and ARM, and Windows, plus the sdist, and runs the fast
  test set, `cargo test`, clippy and fmt (`.github/workflows/wheels.yml`). The first
  complete run was green, in 2 min 26 s. It publishes nothing.
- **The first run hung** on the sdist: maturin 1.17.0 packs its own temporary file when
  the output directory is in the repo and not ignored (PyO3/maturin#3439). `dist/` is now
  in `.gitignore`.
- The draft in `notes/ci/` is deleted. The full suites, run by hand from the Actions tab,
  haven't been run in CI yet. Next: the release (R8b).

## 2026-12-22 — R8a, the local half: license, metadata, a fast test set and the wheel

Goal: `goal-2026-12-22-r8a-local.md` ("jefscad's R8a, the local half: license, metadata,
a fast test set and a wheel smoke test (order item 12)"), an unsupervised run on
`agent/2026-12-22-r8a-local` (`notes/unsupervised-2026-12-22-r8a-local.md`).

- **Licensed:** MIT. The wheel and the sdist also ship `THIRD-PARTY-LICENSES`, the
  notices of the Rust crates and standard library compiled in; none is copyleft
  (`notes/third-party-licenses.md`).
- **`pip install jefscad` installs jefscad alone,** where it used to pull in Jupyter,
  marimo, pytest and more. The notebook viewers are the `viewer` extra, and importing
  them without it says so. The PyPI metadata is final except the version.
- **One wheel per platform for Python 3.12 and later** (`abi3`), checked on 3.12 to 3.15
  by `scripts/smoke_wheel.py`, which installs a wheel in a clean environment, cuts a hole
  through a box and exports STEP.
- **A fast test set,** `pytest -m "not slow and not grid"`: a test from every file in
  about a minute and a half, for CI. The full suites are unchanged.
- **A draft CI workflow** for five platforms (`notes/ci/`). jef installs it, because
  agents can't push workflows; R8a stays open until it runs green.

## 2026-12-20 — R7, the beta's docs: a README and type stubs

Brief: `brief-2026-12-19-r7-docs.md` (from control, approved by jef 2026-12-19), a
supervised `tdd` session on `agent/r7-docs`. Roadmap order item 11 (R7). The brief is
done, every item met, and `notes/from-control/` is deleted.

- **A README** (`README.md`, also PyPI's long description): what jefscad is, install
  (`pip install jefscad` from the beta release on, or from source), a quickstart, the
  supported matrix with the grid's result, and the named errors left in the beta. The
  quickstart builds a plate with a boss, a hole and a slot, exports STEP and STL, and
  checks the volume. `tests/test_readme.py` runs every Python block in it and checks its
  links into the repo, so the examples can't go stale.
- **Type stubs:** `python/jefscad/_jefscad.pyi` and `py.typed`, in the wheel and the
  sdist. Every class, method and function the extension exports has a typed signature
  and a docstring, so editors and type checkers know the API. `tests/test_stubs.py`
  checks the names and docstrings, and runs `mypy.stubtest` against the built module
  (mypy is in the dev group only; the allowlist is empty). stubtest found the
  module's `__all__` and the classes' finality missing, both fixed in the stub.
- Docstrings live in the stub; `help()` still shows the Rust ones, mostly absent,
  deferred until a crates.io release (jef). The stubs turned up three API and spec
  warts, recorded in `backlog.md`; the API didn't change.
- `pytest` 3695 passed (12 min 42 s), 10 new tests; `pytest -m grid` 8383 passed, 5
  xfailed (13 min 19 s); `cargo test` 281 passed.

## 2026-12-19 — G-6, flush and stacked faces, past the ≥95% gate

Goal: `goal-2026-12-19-g6-flush-faces.md` ("jefscad's G-6, flush and stacked faces, to
the ≥95% gate (order item 10c)"), an unsupervised run on
`agent/2026-12-19-g6-flush-faces` (`notes/unsupervised-2026-12-19-g6-flush-faces.md`).
Roadmap order item 10c.

- **Other placements in the grid pass 3493 of 3498 (99.9%), past the beta's 95% gate**
  (79.6% before); clear overlaps stay 1956 of 1956. Shapes whose flat faces lie flush
  or are stacked on each other, with curved outlines, now combine correctly, built from
  the shapes' own exact curves.
- Five causes, each fixed and tested at three scales (`notes/g6-causes.md`): rims of
  two faces in one plane weren't split where they cross; a flush quadratic or cubic
  rim was rebuilt as an approximate cut; a ring stacked on a disc of its radius didn't
  share the rim; outlines sharing corners kept two vertices; a mapped tube's own rim
  was clipped as a section.
- **G-7 is closed too:** a quadratic or cubic extrusion against itself, or stacked on
  itself, works (was a named error).
- **Grid 7673 → 8383 of 8388**, no regression in either suite. 5 cells are left on
  G-6 (mapped revolves whose walls coincide), recorded in `backlog.md`. `pytest` 3685
  passed (12 min 21 s), 87 new tests in `tests/test_g6_flush_faces.py`;
  `pytest -m grid` 13 min 14 s.

## 2026-12-18 — G-8 and the mesher's causes

Goal: `goal-2026-12-18-mesher-causes.md` ("jefscad's G-8 and the mesher's causes
(order item 10b)"), an unsupervised run on `agent/2026-12-18-mesher-causes`
(`notes/unsupervised-2026-12-18-mesher-causes.md`). Roadmap order item 10b.

- **G-8 is closed: every clear overlap in the grid passes, 1956 of 1956** (the
  beta's 100% bar). Its last cells and the crossing cylinders of different radii
  had one cause: a face's mesh took a segment that belongs to two other faces' edge.
  The mesher now knows every edge's segments first and routes a hole's bridge
  around them through a new vertex; no constrained triangulation was needed.
- Four more fixes: a sphere's pole meshes at large scales (a units mix-up in a
  check); a torus cut by a plane just past a tangent plane marches through the
  section's narrow neck; a shape made from one full-circle or full-ellipse path
  segment can be cut by a boolean; `Node.faces()` describes such a shape's wall.
- **Grid 7670 → 7673 of 8388**, no regression in either suite; other placements
  79.6%. `pytest` 3586 passed (12 min 15 s), 54 new tests in
  `tests/test_mesher_causes.py`; `pytest -m grid` 12 min 37 s.

## 2026-12-18 — STEP pcurves (G-5)

Goal: `goal-2026-12-18-step-pcurves.md` ("jefscad's STEP pcurves (G-5)"), an
unsupervised run on `agent/2026-12-18-step-pcurves`
(`notes/unsupervised-2026-12-18-step-pcurves.md`). Roadmap order item 10a.

- **Every STEP edge carries its curve in each face's parameters** (a pcurve),
  so readers no longer rebuild them by projection: exact lines and conics where
  the image is one, B-splines fitted for the file elsewhere (every pcurve on the
  NURBS surface). OpenCascade uses the written pcurves.
- **G-5 is gone:** the 24 grid cells where OpenCascade read two overlapping
  spheres' volumes 2.8e-5 off now pass (1e-10 off); a revolved ellipsoid under
  rotate-then-scale reads 3.5e-11 off (was 5e-5 to 9e-5).
- **Grid 7646 → 7670 of 8388**, no regression: clear overlaps 99.8% (the 3
  left are G-8's), other placements 79.6%.
- The in-repo STEP reader checks every pcurve against its 3D curve and uses
  them in place of projecting: a torus section 128 s → 3 s.
- `pytest` 3532 passed (11 min 26 s), 54 tests in `tests/test_step_pcurves.py`;
  `pytest -m grid` 12 min 42 s. The run opens its own PR with `gh` (the new
  `gh` extra).

## 2026-12-18 — Gap 4 run 2: the elliptic cone and the elliptic torus

Goal: `goal-2026-12-18-gap4-cone-torus.md` ("jefscad's gap 4, run 2: the
elliptic cone and the elliptic torus"), an unsupervised run on
`agent/2026-12-18-gap4-cone-torus`
(`notes/unsupervised-2026-12-18-gap4-cone-torus.md`). Roadmap order item 10.

- **A cone or ring torus under any affine map is now exact:** an elliptic cone
  or elliptic torus, two more sources of the constrained NURBS surface kind,
  through booleans, meshing and STEP (OpenCascade reads them back with the
  exact volume). So are a revolve's cone and torus faces.
- **One rule for affinely coaxial pairs:** surfaces that are one map's images
  of coaxial cylinders, cones, spheres or tori meet in exact ellipses,
  contacts included. An elliptic torus against any other curved surface is a
  named error.
- **Grid 7016 → 7646 of 8388**, no regression: clear overlaps 98.6% (the 27
  left are G-5 and G-8), other placements 79.6%; no cell waits on a gap. Of the
  708 run-2 cells, 630 pass and 78 are re-pinned on backlog G-6.
- `pytest` 3478 passed (10 min 58 s), 149 tests in
  `tests/test_gap4_cone_torus.py`; `pytest -m grid` 12 min 12 s.

## 2026-12-18 — Gap 4 run 1: the NURBS surface kind and the ellipsoid (partial)

Goal: `goal-2026-12-18-gap4-ellipsoid.md` ("jefscad's gap 4, run 1: the NURBS
surface kind and the ellipsoid"), an unsupervised run on
`agent/2026-12-18-gap4-ellipsoid`
(`notes/unsupervised-2026-12-18-gap4-ellipsoid.md`). Roadmap order item 9.

- **A sphere under any affine map is now an exact ellipsoid:** the kernel's
  first NURBS surface kind, a constrained rational B-spline that only the
  engine makes, evaluated in the sphere's angles and written to STEP as a
  rational B-spline surface that OpenCascade reads back with the exact volume.
- **Booleans with ellipsoids:** against a plane the section is an exact
  ellipse; against cylinders, spheres, ellipsoids and extrusion walls it is
  traced through the ellipsoid's implicit equation. Scaled tubes and pucks
  are elliptic extrusions.
- **Grid 6413 → 7016 of 8388**, no regression: clear overlaps 87.6% (98.4%
  without the gap), other placements 67.7%. Of the 1380 gap-4 cells, 603
  pass, 69 wait on backlog G-6/G-8, and 708 on run 2 (the elliptic cone and
  torus). Partial by one cell: one clear cell of the required set fails as its
  unscaled twin does (G-8's open cause, out of scope).
- `pytest` 3312 passed; 84 tests in `tests/test_gap4_ellipsoid.py`.

## 2026-12-18 — The grid meshes its cells (partial)

Goal: `goal-2026-12-18-grid-mesh-check.md` ("jefscad's grid meshes its
cells"), an unsupervised run on `agent/2026-12-18-grid-mesh-check`
(`notes/unsupervised-2026-12-18-grid-mesh-check.md`). Roadmap order item 8a.

- **The geometry grid now checks what users print:** every non-empty result
  must also mesh watertight, manifold and outward, not only export to STEP
  with the right volume. The mesh's volume against the oracle is recorded
  (median 8e-4 of the operand on clear cells). The full grid takes 506 s.
- **37 cells exported but didn't mesh; 35 are fixed** by three root causes: a
  planar face pinched at a point (a disc inscribed in the square it stands on)
  is split into a figure eight; slit loops left by a prism standing on a cap
  it overhangs are dropped; S-shaped cubic edges are no longer sampled as
  their chords.
- **Two clear cells don't mesh yet** (a sphere minus a prism whose corner line
  pierces it), pinned on backlog G-8 with three failed attempts recorded.
- Grid 6415 → 6413 of 8388 with the stricter criterion (clear overlaps 73.7%,
  98.2% without gap 4; other placements 58.2%). `pytest` 3199 passed; 15
  regression tests in `tests/test_grid_mesh_check.py`. The test-time bars are
  now 15 minutes.

## 2026-12-17 — Gap 2: a torus against a tilted plane (done)

Goal: `goal-2026-12-17-gap2-torus-plane.md` ("jefscad's gap 2, a torus against
a tilted plane"), an unsupervised run on `agent/2026-12-17-gap2-torus-plane`
(`notes/unsupervised-2026-12-17-gap2-torus-plane.md`). Roadmap order item 8.

- **Any plane cuts a torus:** a plane neither perpendicular to the axis nor
  containing it was "unsupported"; the spiric section is now traced by the
  numeric marcher and exported to STEP as an `INTERSECTION_CURVE`. A torus
  against a non-coaxial cylinder, cone, sphere or torus stays a named error.
- **The special planes work at three scales:** the bitangent plane (two
  Villarceau circles), a plane tangent along the top parallel, planes tangent
  at the outer and inner equator (a figure eight), and a tilted tangent plane.
- **Meshing trimmed torus faces** is scale-free and correct: the uv chart is
  (u·R/r, v), chords across the tube split at their uv midpoint, and a chord
  one face takes is never taken by another (the mesh-edge bookkeeping now
  covers every face).
- All 88 grid cells pinned on gap 2 pass (64 clear, 24 touch), none re-pinned,
  none regress: grid 6327 → 6415 of 8388 (clear overlaps in the matrix 73.8%,
  98.4% without gap 4; other placements 58.2%). `pytest` 3184 passed; 201 tests
  in `tests/test_gap2_torus_plane.py`. `test_boolean_errors`' two skipped tests
  run again on an extrusion × torus input.

## 2026-12-17 — Gap 1: curved extrusion walls (done)

Goal: `goal-2026-12-17-gap1-extrusion.md` ("jefscad's gap 1, curved extrusion
walls"), an unsupervised run on `agent/2026-12-17-gap1-extrusion`
(`notes/unsupervised-2026-12-17-gap1-extrusion.md`). Roadmap order item 7.

- **Curved extrusion walls meet quadrics:** arc, elliptical, quadratic and
  cubic walls against a cylinder whose axis crosses them, a cone or a sphere
  are traced by the numeric marcher, which measures a wall by the closest
  point on its profile's unbounded curve. Before, they were "unsupported
  surface pair"; extrusion × torus stays that named error.
- **Extrusions whose directions cross** work too, for any two curved walls.
- **Exact ends on curved outlines:** section ends found by bisecting
  point-in-face (which treats curved outlines as polygons) are moved onto
  the exact boundary crossing, for rulings and for marched branches; the
  mesher no longer treats a wall's profile parameter as periodic.
- All 348 clear-overlap grid cells pinned on gap 1 pass, and 150 of its 216
  other placements; 66 flush or stacked cells are re-pinned on G-6. Grid
  5825 → 6327 of 8388 (clear overlaps in the matrix 70.6%, other placements
  57.5%), none regress; 58 tests in `tests/test_gap1_extrusion.py`.
  `test_boolean_errors`' two skips stay (the allowed inputs raise ValueError).

## 2026-12-17 — R3: tangency and degeneracy (done); R2's kind 4 closed

Goal: `goal-2026-12-17-r3-tangency.md` ("jefscad's R3, tangency and
degeneracy"), an unsupervised run on `agent/2026-12-17-r3-tangency`
(`notes/unsupervised-2026-12-17-r3-tangency.md`). Roadmap order item 6.

- **Tangent contacts are section edges:** a plane or wall tangent to a
  cylinder or an elliptical wall along a ruling, and two cylinders tangent
  along a line, now cut each other along that line. A coaxial section that
  runs along an existing edge attaches that edge to the other face (spec
  `boolean-ops.md` §3.2).
- **Internally tangent cylinders work, mesh included** (R2's kind 4,
  closed): the walls are split along their tangent line, so each cap is a
  figure eight that meshes. This needed cuts split at other cuts' ends, a
  second-order tie-break in the planar arrangement, and one STEP vertex
  per position within a solid (OCP read the cap otherwise as invalid).
- **A bore through a cone's apex works:** the numeric section ends at the
  apex.
- **Two extreme-scale failures fixed at their causes:** a dimensioned
  parallel test (any plane ∥ cylinder below a radius of 1e-4) and roundoff
  in the mesher's loop check.
- 14 xfails and the 8 grid cells pinned on R3 pass (5817 → 5825 of 8388;
  other placements 53.3%), none regress; 16 tests in
  `tests/test_r3_tangency.py`. Two `test_boolean_errors` cases now skip
  because their known-failing input works: they need a new one (backlog).

## 2026-12-16 — R2: non-manifold results split (partial)

Goal: `goal-2026-12-16-r2-split.md` ("jefscad's R2, split non-manifold
results"), an unsupervised run on `agent/2026-12-16-r2-split`
(`notes/unsupervised-2026-12-16-r2-split.md`). Roadmap order item 5.

- **Results that touch along a curve are now split into manifold solids**
  that share geometry but not topology (spec `boolean-ops.md` §7.5). At
  reassembly, an edge used by 2k faces becomes k edges, paired by the faces'
  order around it (a second-order step into each where they're tangent), and
  vertices are split per fan of faces. Where faces can't be paired, the named
  error "non-manifold result" gives the edge's location; no input found
  reaches it.
- **Every grid cell pinned on R2 passes:** 23 cells (pieces left touching
  along a circle, a half torus standing on a box), 5794 → 5817 of 8388, none
  regress. The 7 flush curved-outline cells that were pinned on R2 move to
  G-6. The two sweep wedges touching along an axis pass; 9 new tests.
- **Left: a face whose loops touch at a point** (a cylinder internally
  tangent to a larger one). It is now valid b-rep that OCP reads back
  exactly, but the mesher can't triangulate it without a zero-area triangle.
  It needs a mesh weld or R3's tangent intersection (backlog).

## 2026-12-16 — `dev` green; R2's non-manifold policy decided

Brief: `brief-2026-12-16-r2-policy.md` (a pair session on `agent/r2-policy`).
Roadmap order item 5, its policy half.

- **`dev` is green again.** jef's decisions on the kernel-bugs run's
  failures:
  - `cone-apex-clip` expects the 2 solids the kernel now correctly returns;
  - `d12-oblique-small` joins `BELOW_TARGET`, its fix being the backlog's
    developed-chart walk;
  - the six now-passing xfail marks are removed.

  `pytest` 0 failed. The 1 xpass left is the roundoff-lucky
  `ell-tangent-top-0.001`, kept on purpose. The grid is still at 5794 passed.
- **R2's policy: split, with a named fallback**
  (`notes/r2-non-manifold-options.md`, `spec/boolean-ops.md` §7.5). The
  probes showed that contact between operands already works as §7.5 says.
  What fails is contact the operation's own cuts create.

  jef chose to return manifold solids that share geometry, not topology:
  edges are paired by radial order, and pinched loops get distinct vertices.
  Where pairing is ambiguous, there's a named "non-manifold result" error.
  Spec text only; the implementing goal (23 grid cells, 8 xfails) comes next
  from control.

The brief is done: `notes/from-control/` is deleted with this entry.

## 2026-12-16 — The grid's kernel bugs G-1 to G-4 fixed

Goal: `goal-2026-12-16-grid-kernel-bugs.md` ("jefscad's grid kernel bugs G-1
to G-3, on the clear overlaps"), an unsupervised run on
`agent/2026-12-16-grid-kernel-bugs`
(`notes/unsupervised-2026-12-16-grid-kernel-bugs.md`). Roadmap order item 4.

- **The kernel bugs the grid found on clear overlaps are fixed at their
  causes:** G-1 ("open result", 265 cells), G-2 (edge endpoints, 99) and G-3
  (cut pcurves off their domain, 136) reach 0, and G-4 (2) falls out. Eight
  commits, one per cause, each with a regression test
  (`tests/test_grid_kernel_causes.py`). The biggest cause: short pieces of a
  section, in corners of a face pair, were missed by fixed-step sampling.
  They are now found from where a face's boundary edge crosses the other
  surface.
- **576 more grid cells pass (5218 → 5794 of 8388), none regress.** Clear
  overlaps in the supported matrix pass 1028 of 1052 outside the gaps; the
  other 24 are OCP's sphere volumes (G-5). An oblique rotation no longer
  breaks any pair. R3 drops from 73 cells to 8.
- **The backlog's "Sphere minus a long crossing cylinder" is fixed:** a
  section's scale is the box its two faces share.
- **The beta order is renumbered** (`notes/remaining-work.md`): R2, R3, gaps
  1, 2 and 4, R7, then CI wheels (R8a) and the release.
- **Two tests now fail and wait on jef** (`backlog.md`): `cone-apex-clip`
  expects 1 solid where the kernel now correctly returns the cut-off tip as
  a second, and the small oblique d12's print mesh falls below the π/9
  target on a glyph wall (the known circumcenter-walk limit).

## 2026-12-15 — The geometry grid (R5), R4's coincident cases, the STEP uncertainty

Goal: `goal-2026-12-15-geometry-grid.md` (control
`dispatch/jefscad/goal-2026-12-15-geometry-grid.md`), an unsupervised run on
`agent/2026-12-15-geometry-grid`
(`notes/unsupervised-2026-12-15-geometry-grid.md`). Roadmap order item 3,
beta requirements R4 and R5.

- **The kernel is measured, not sampled.** One generated test enumerates
  shape × shape × op × placement × transform (8388 cells), builds each in a
  worker subprocess, reads its STEP back through OCP and checks the volume by
  closed forms and inclusion–exclusion (`tests/test_grid.py`,
  `notes/grid-2026-12.md`). No crash, panic or broken file; every
  out-of-matrix cell gives a named error or the right answer. Clear overlaps
  in the supported matrix pass 526 of 1956; the rest wait on gaps 1, 2 and 4
  (904) or are kernel bugs with backlog entries G-1 to G-5 (526), several of
  them in pairs the coverage tables marked done. The 3170 failing cells are
  strict xfails in `tests/grid_xfail.toml`, one line each; `pytest` runs a
  165-cell sample, `pytest -m grid` everything.
- **R4's coincident cases pass:** planar and cylindrical, union and A − B,
  plain, rotated and mirrored (`tests/test_coincident_r4.py`), after three
  kernel fixes for a peg flush in its hole.
- **STEP files declare the uncertainty the kernel delivers:** its vertex
  snap, 1e-6 of the model's reference length, instead of 1e-9 of the result's
  diagonal; the B-spline fit keeps its tolerance.
- Checks: `cargo test` 248 passed / 2 ignored; clippy and fmt clean; `pytest`
  2845 passed, 32 skipped, 93 xfailed, 1 xpassed (5:46); `pytest -m grid`
  5218 passed, 3170 xfailed (5:01).

## 2026-12-15 — STEP `INTERSECTION_CURVE` export; OCP reads the whole corpus

Goal: `goal-2026-12-15-intersection-curve-export.md` (control
`dispatch/jefscad/goal-2026-12-15-intersection-curve-export.md`), an unsupervised
run on `agent/2026-12-15-intersection-curve-export`
(`notes/unsupervised-2026-12-15-intersection-curve-export.md`). Roadmap order
item 2, gap 5 of the beta matrix.

- **OCP reads every STEP corpus part:** 32 parts at three scales, valid, with
  the expected solid count, and volumes within 3.4e-15 of closed forms
  (`tests/test_step_ocp_corpus.py`). OCP found nothing to fix; the predicted
  apex, pole-cap and void-shell rejections don't happen.
- **Curved × curved edges export.** A numeric intersection edge is written as an
  `INTERSECTION_CURVE` naming its two surfaces, with a cubic B-spline fitted at
  export time within half the declared uncertainty and checked densely
  (`src/curvefit.rs`, spec `meshing-export.md` §6.4). Crossing cylinders, a
  sphere and a cone minus a crossing cylinder, and both Steinmetz solids read
  back valid in OCP and in `step_reader.py` at three scales. Their volumes are
  within 4e-6 of the OCP-built CSG, and within 6e-11 of closed forms where
  they exist. STEP export no longer refuses any edge the kernel makes.
- Checks: `cargo test` 247 passed / 2 ignored; clippy and fmt clean; `pytest`
  2677 passed, 32 skipped, 22 xfailed, 1 xpassed. The run ended with 33
  skipped; the extra skip was the now-empty named-error test, which jef
  chose to delete (55a48e4).

## 2026-12-15 — OCP in the container; R6 decided

Brief: `brief-2026-12-15-ocp-and-matrix.md` (control
`dispatch/jefscad/brief-2026-12-15-ocp-and-matrix.md`), done in `pair` on
`agent/ocp-and-matrix` around a container rebuild. Roadmap order item 1.

- **A CAD kernel reads jefscad's STEP files.** OCP (the OpenCascade kernel
  behind FreeCAD) is in the container: `libgl1` and `libx11-6` from
  `.devcontainer/Dockerfile.local`, and `cadquery-ocp-novtk` 8.0.1.1.0 in a new
  `dev` dependency group (`uv.lock` also pins its own small dependency,
  `cadquery-ocp-proxy`). The user-facing package doesn't depend on it.
- **`tests/test_step_ocp.py`:** a cuboid and a cylinder exported by jefscad are
  read back by OCP's `STEPControl_Reader` as valid shapes (`BRepCheck_Analyzer`)
  with the exact volume (relative error 0 at 12 digits). The reference is the
  closed form, because jefscad's `volume()` measures a mesh. The test skips
  without OCP. No OCP findings for `backlog.md`.
- **R6 is decided** (control, 2026-12-15): `notes/remaining-work.md` has the
  supported matrix, gaps 1–5 (in: curved extrusion × quadric and crossing
  extrusions, torus × tilted plane, non-uniform scale via a limited rational
  NURBS surface, `INTERSECTION_CURVE` export; out: the general `Revolution`
  surface). R8 is split into R8a (CI wheels) and R8b (the release), and
  "Suggested order" is control's handoff order. Next: gap 5.
- Checks: `cargo test` 242 passed / 2 ignored, clippy and fmt clean; `pytest`
  2556 passed, 32 skipped, 22 xfailed, 1 xpassed (the xfail list is unchanged).

## 2026-12-14 — beta milestone on the roadmap

Brief: control `dispatch/jefscad/brief-2026-12-14-beta-milestone.md`, done in
`pair` on `agent/beta-milestone`. Docs only.

- **The roadmap has a release goal:** publish a beta to PyPI.
  `notes/remaining-work.md` has a "Beta release" milestone: control's
  decisions 1–8 and requirements R1–R8, each mapped to an order item or marked
  new. R1 (coincident unions in a rotated or mirrored frame) is done; R6, the
  supported matrix, is jef's open decision. "Suggested order" marks the items
  the beta needs.
- The Project summary's "Next" and the `backlog.md` LICENSE/README entry point
  to the milestone.

## 2026-12-14 — coincident unions in a rotated or mirrored frame

Goal: control `dispatch/jefscad/goal-2026-12-14-coincident-unions.md`
(copied to `notes/goal-2026-12-14-coincident-unions.md`), run on
`agent/2026-12-14-coincident-unions`; summary in
`notes/unsupervised-2026-12-14-coincident-unions.md`. Roadmap order item 1.

- **Unions of boxes that share faces now work when the boxes are rotated or
  mirrored before the union.** Three kernel causes, none a tolerance change: the
  mesher kept a loop's closing vertex twice when rotation rounding left it at
  1e-17 instead of 0; a second union snapped to a vertex an earlier union had
  welded away; merged coplanar faces of a mirrored solid came out with every
  loop a hole. Dice are unchanged (32 refined probe runs identical).
- **The transform test no longer hides kernel errors:** its in-place oracle
  skips only the 12 by-design named errors; anything else fails.
- **"open result" message:** no input fails that way by design (only
  non-manifold results do), so it is tested in Rust; the Python case is skipped
  with that reason. `spec/python-api.md` §6 matches `Mesh.refine` /
  `Mesh.quality`. Next: a non-manifold-edge policy.

## 2026-12-14 — print-ready dice: sliver-free meshes and a real d4

Goal: control `dispatch/jefscad/goal-2026-12-14-print-ready-dice.md`
(copied to `notes/goal-2026-12-14-print-ready-dice.md`), run on
`agent/2026-12-14-print-ready-dice`; summary in
`notes/unsupervised-2026-12-14-print-ready-dice.md`. Roadmap order item 1
(mesh quality for printing) plus a real d4.

- **Radians everywhere:** `Mesh.quality()` and `Mesh.refine` took and reported
  degrees; now `min_angle` / `max_angle` in radians (the metric itself was
  checked on a 3-4-5 triangle).
- **Quality refinement that splits b-rep edges:** `Mesh.refine(split_brep_edges=
  True)` is Ruppert refinement over the whole mesh; a segment split splits both
  faces sharing a b-rep edge in one DCEL operation, the vertex on the curve, so
  the mesh stays watertight (spec `meshing-export.md` §4.4). The older
  refiner kept those edges locked and could insert nothing on a die.
- **Dice:** `dice.print_mesh` (opt-in) refines every die above π/180 rad and
  30 of 32 probe runs to π/9; the two small-text d100s stop at the floor
  (`notes/dice-2026-12-print-ready.md`). A real d4, a number per vertex,
  three per face (`dice.engrave_vertex_labels`). Next: coincident unions in a
  rotated or mirrored frame.

## 2026-12-13 — multi-digit dice labels engrave; three exact bugs fixed

Goal: control `dispatch/jefscad/goal-2026-12-13-multi-digit-labels.md`
(copied to `notes/goal-2026-12-13-multi-digit-labels.md`), run on
`agent/2026-12-13-multi-digit-labels`; summary in
`notes/unsupervised-2026-12-13-multi-digit-labels.md`. Roadmap items 1–2.

- **Three small exact bugs:** the cubic Bézier signed area (coefficient
  order); "11" nested as a hole (the nesting ray ran level with the twin's
  vertex through an ulp gap in the sampled outline); a mesher panic on a
  sphere minus a box in a rotated frame (an unchecked index).
- **Booleans between parallel ruled walls:** extrusions of any profile,
  cylinders and planes sharing a direction meet in rulings through the 2D
  crossings of their cross-sections (`src/section2d.rs`; spec §3.2). With it,
  exact endpoints where such cuts meet curved outlines, and refinement of
  trimmed Bézier walls in the mesher.
- **Dice:** all seven standard dice, regular and sheared, two sizes,
  multi-digit labels included, engrave into correct solids (28 of 28 probe
  runs, `notes/dice-2026-12-multi-digit.md`). 7 strict xfails unmarked.
  Next: mesh quality (sliver caps), then print-ready dice.

## 2026-12-13 — renamed to jefscad; state evaluated, roadmap refreshed

Brief: control `dispatch/jefscad/brief-2026-12-12-rename-and-evaluate.md`
(Parts 1–3 here; Part 0 was jef's, on the host).

- **The rename** (PR #10): Cargo package `jefscad2` → `jefscad`, Python
  project `workspace` → `jefscad`; `_jefscad` and `import jefscad` unchanged.
  Checks matched the baseline.
- **Part 0:** all 15 branches left on jefscad2's remote are in `d33618a`; the
  4 deleted ones landed as linear commits on its `main`.
- **The evaluation** (`notes/state-2026-12.md`, probes in
  `notes/probes-2026-12/`): every xfail, skip and ignored test; the dice MVP on
  a standard set (d4–d100, regular and sheared, two sizes, four orders);
  track 4; tracks 5–7; the backlog; the coverage matrices. The roadmap
  understated the kernel far more than it overstated it. Found: multi-digit
  dice labels fail (two causes), caps mesh with slivers, and five bugs (cubic
  signed area, "11" nesting, a mesher panic, mirrored unions, rotated
  coincident unions). Order sensitivity of engraving was not reproduced.
- **Tests:** `test_dice_standard_set.py` and `test_path_area.py` pin what
  holds and the confirmed gaps (strict xfails); 7 stale xfail marks removed.
- **Docs:** `remaining-work.md` rewritten with a new Suggested order;
  `backlog.md`, the coverage matrices and spec §7.6 corrected; superseded
  notes marked.
- `notes/from-control/` is deleted: the brief is done here.

## 2026-12-12 — container migrated to agent-kit

Brief: control `dispatch/jefscad/brief-2026-12-12-absorb-jefscad2.md`, done in
this repo (Parts 2 and 3; Part 4, retiring jefscad2, is jef's).

- **The container is generated now.** v1's hand-written `.devcontainer/` is
  replaced by one rendered from `agentkit.toml` (kind `project`; agents pi and
  Claude Code; unsupervised; extras `rust` and `python-notebook`), merged in
  PR #8. It starts with `agentkit up` and is entered with `agentkit shell`.
- **No mail credential in the container.** `~/.msmtprc` is gone; notifications
  go through `notify-jef` and agentd's outbox. The repo-scoped PAT and the
  Claude login volume are unchanged; pi now uses the bot's spend-capped key.
- **`python-notebook` kept** because its setup script leaves `pyproject.toml`
  and `uv.lock` untouched. No `Dockerfile.local` was needed.
- **Checks in the new container pass,** and the tests match the baseline
  (`notes/checks-2026-12-12-agentkit.md`).
- Both PRs (#7 the absorption, #8 the migration) landed on `dev` as merge
  commits; their branches are deleted. `notes/from-control/` is deleted: the
  brief is done here.

## 2026-12-12 — jefscad2 absorbed as jefscad's primary line

Brief: control `dispatch/jefscad/brief-2026-12-12-absorb-jefscad2.md`.

- **The merge.** `jefwagner-bot/jefscad2` `main` at `d33618a` (2026-11-27) is
  merged with its full history (`4c39d98`). The tree is jefscad2's, except
  `.devcontainer/`, kept from v1 until the agent-kit migration. Nothing was
  rewritten.
- **Where v1 lives:** the tag `archive/v1` (`7ec648e`, `dev` before the
  merge), including `architecture/`, `ROADMAP.md`, `CHANGELOG.md`,
  `README.md`, `DEVELOPMENT.md` and `LICENSE`. No v1 file stays in the tree.
- **jefscad2's branches** (12 merged `agent/*`, plus `compile-cache`,
  `dice-polytope`, `mesh-quality`, `mesh-triangulation-perf`,
  `remaining-work`, `scale-robust-booleans`) stay readable in the archived
  bot repo. None were brought across.
- **From `architecture/`:** `spec/` was written from it and already holds
  most of it. `notes/design-decisions.md`, "From v1", adds what `spec/`
  lacked: why jefscad, the reasons behind the tolerance model, and the NURBS
  fallback's scope.
- **v1 decisions this code contradicts** (not folded in):
  - classification: v1's topological flood-fill workhorse → PIS per
    candidate (`spec/boolean-ops.md` §8.4);
  - ray retry: a random new direction → eight fixed directions, no PRNG
    (§10.2, §11);
  - coincident faces: per-face keep/drop, aligned union "degenerate" →
    coplanar-group outline algebra with aligned union and intersection
    defined (§7.3);
  - selection: "contains point" only, on-boundary open → `Largest`,
    `ClosestTo`, `Contains` (on-boundary counts as inside, outside all →
    empty);
  - interior sample: scanline midpoint → the point of maximum contour
    clearance.
- **Project files:** `AGENTS.md` rewritten for the merged project (Modes
  slimmed to the skills; Git from v1 plus the host-clone paragraph);
  `notes/remaining-work.md` brought up to date with polytope dice as the
  MVP; `notes/run-status.md` marked historical; `backlog.md` and `todo.md`
  started.
- **Findings closed** (control `~/wiki/findings.md`, 2026-11-28):
  1. jefscad2's summary dated 11-24 described 11-26 → the new summary.
  2. `remaining-work.md` and `run-status.md` lagged the runs → updated;
     marked historical.
  3. Stale jefscad2 branches → stay in the archived bot repo (decision 5).
  4. v1 `todo.md` named Phase 0-c as next → gone with v1; `todo.md`
     reflects this brief.
  5. v1 `AGENTS.md` cited `Flint.md` for interval arithmetic → gone with
     v1. No Flint or interval-arithmetic dependency in the code, spec or
     notes; the one mention left is the comment in v1's
     `.devcontainer/devcontainer.json`, replaced in the migration.
  6. v1's stale `notes/goal-2026-11-27.md` → gone with v1; no root
     `goal.md`.
  7. `architecture/` not snapshotted → moot; it is at `archive/v1`.
  8. Old-style `AGENTS.md` → rewritten.
