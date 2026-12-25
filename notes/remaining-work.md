# Remaining work

Status: active roadmap  
Last updated: 2026-12-18, after the run `agent/2026-12-18-mesher-causes`
(order item 10b, done: G-8's last cause and five mesher and boolean causes fixed;
the grid's clear overlaps pass 1956 of 1956, 100%:
`notes/unsupervised-2026-12-18-mesher-causes.md`); before that the same day,
after the run `agent/2026-12-18-step-pcurves`
(order item 10a, G-5 done: every STEP edge carries its pcurves, OCP uses them,
and all 24 G-5 cells pass; the grid's clear overlaps 1953 of 1956:
`notes/unsupervised-2026-12-18-step-pcurves.md`); before that the same day,
after the run `agent/2026-12-18-grid-mesh-check`
(order item 8a, partial: the grid meshes every cell; 35 of the 37 cells that
didn't mesh fixed, 2 clear cells left on backlog G-8:
`notes/unsupervised-2026-12-18-grid-mesh-check.md`); before that, 2026-12-17,
after the run `agent/2026-12-17-gap2-torus-plane`
(order item 8, gap 2 done: a plane neither perpendicular to a torus's axis nor
containing it is marched; all 88 gap-2 grid cells pass, decision 4's special
planes pass at three scales:
`notes/unsupervised-2026-12-17-gap2-torus-plane.md`); before that the same day,
after the run `agent/2026-12-17-gap1-extrusion`
(order item 7, gap 1 done: curved extrusion walls against cylinders, cones,
spheres and each other are marched; all 348 gap-1 clear cells pass, 66 others
re-pinned on G-6: `notes/unsupervised-2026-12-17-gap1-extrusion.md`); before
that the same day, after the run `agent/2026-12-17-r3-tangency`
(order item 6, R3 done: tangent contacts are section edges, R2's kind 4
split along the tangent line, a section ends at a cone's apex, the two
extreme-scale failures fixed; the 8 R3 grid cells pass:
`notes/unsupervised-2026-12-17-r3-tangency.md`); before that, 2026-12-16, after
the run `agent/2026-12-16-r2-split`
(order item 5, R2: non-manifold results split per §7.5; kinds 1–3 pass, all
23 R2 grid cells pass; kind 4, loops touching at a point, is valid b-rep but
doesn't mesh yet: `notes/unsupervised-2026-12-16-r2-split.md`); before that the
same day, R2's policy decided (brief `brief-2026-12-16-r2-policy`); before that,
after the run `agent/2026-12-16-grid-kernel-bugs`
(order item 4: the grid's kernel bugs G-1 to G-4 fixed in eight commits, 576 more
cells pass; the order renumbered:
`notes/unsupervised-2026-12-16-grid-kernel-bugs.md`); before that, 2026-12-15, after
the run `agent/2026-12-15-geometry-grid`
(R4, R5, order item 3: the geometry grid measured, R4's coincident cases pinned, and
the declared STEP uncertainty set to the kernel's vertex snap: `notes/grid-2026-12.md`,
`notes/unsupervised-2026-12-15-geometry-grid.md`); before that the same day, after the
run `agent/2026-12-15-intersection-curve-export`
(gap 5, order item 2: numeric edges export as `INTERSECTION_CURVE`s and OCP reads the
whole STEP corpus: `notes/unsupervised-2026-12-15-intersection-curve-export.md`); before
that the same day, R6 decided, the beta order set and OCP brought into
the container (brief `brief-2026-12-15-ocp-and-matrix`); before that, 2026-12-14, the Beta release
milestone added (brief
`brief-2026-12-14-beta-milestone`); before that, after the run
`agent/2026-12-14-coincident-unions`
(coincident unions in a rotated or mirrored frame landed:
`notes/unsupervised-2026-12-14-coincident-unions.md`); before that the same day,
after `agent/2026-12-14-print-ready-dice` (mesh quality for printing and a real d4 landed:
`notes/unsupervised-2026-12-14-print-ready-dice.md`,
`notes/dice-2026-12-print-ready.md`); before that, 2026-12-13, after
`agent/2026-12-13-multi-digit-labels` (`notes/dice-2026-12-multi-digit.md`). Rewritten that morning from the evaluation
`notes/state-2026-12.md` (brief `brief-2026-12-12-rename-and-evaluate`). Each
status below cites the report item that holds its evidence, as "(state N)".  
Baseline (2026-12-18, after the run `agent/2026-12-18-step-pcurves`): `cargo test`
277 passed / 2 ignored; `pytest` 3532 passed, 23 skipped, 12 xfailed, 0 failed
(11 min 26 s); `pytest -m grid` 7670 passed, 718 xfailed (12 min 42 s, with the
mesh check). Both bars are 15 minutes (jef, 2026-12-18).

See `notes/coverage/` for the coverage matrices (what exists, what is tested,
what is missing) and `backlog.md` for the bugs found by the evaluation, each
with a minimal case. The per-track checklists this file carried until
2026-12-12 are in git history (`git show 73c6f62:notes/remaining-work.md`) and
in the dated run notes.

This file is the single running inventory of work not yet finished. Update it
when an item lands: move it to the completed section with its evidence, and
record any decision that changes later work. An item is done only on evidence
from the code: a named test that passes, or a probe.

Definitions:

- **Done** — implemented, tested, and reflected in the public API/docs.
- **Partial** — some cases work, but the stated scope is not complete.
- **Deferred** — understood, not scheduled; the reason is recorded.
- **Open decision** — needs a product/design choice before implementation.


## Beta release

Goal (jef, 2026-12-14): publish a beta of `jef-scad` to PyPI. The release gates
on R1–R8 below: deferring one moves the release. Plan in control's roadmap,
"jefscad beta: publish to PyPI"; brought here by
`brief-2026-12-14-beta-milestone`.

Decided in control (recorded, not reopened):

1. **PyPI only;** crates.io later, if a Rust user asks. A plain 0.x version
   with `Development Status :: 4 - Beta`, no `b1` suffix.
2. **Wheels:** maturin-action, abi3: Linux x86_64 and aarch64, macOS Intel and
   ARM, Windows; plus an sdist. Trusted publishing from a tag on `main`. A CI
   smoke test on each wheel's own runner: clean env, install, export one STEP.
3. **A supported matrix, not "everything works":** clear overlaps inside it
   pass 100%; pairs outside it give a named error and are listed in the docs.
4. **Other placements:** a pinned `xfail(strict=True)` list; ≥95% is reported
   from it, and gates the release (control, jef, 2026-12-18), not a
   percentage alone.
5. **STEP check in CI with OCP** (`cadquery-ocp-novtk`, decision 9): read
   back, volume within tolerance. FreeCAD stays jef's manual check on the host.
6. **Volume oracle:** inclusion–exclusion (vol A∪B + vol A∩B = vol A + vol B;
   A−B = A − A∩B).
7. **The coincident-face rules stand:** a kissing union joins the solids and
   removes the shared face; A−B with kissing faces keeps A's face whole and
   discards B's; a kissing intersection is a clean empty result; a flush cut
   leaves no zero-thickness skin; no bare faces or zero-thickness solids in
   the CSG AST.
8. **R6 is decided** (control, 2026-12-15, `brief-2026-12-15-ocp-and-matrix`):
   the supported matrix below. Extrusion × quadric is in (gap 1); the general
   `Revolution` surface is out (gap 3).
9. **OCP in tests:** `cadquery-ocp-novtk`, the same OCP (8.0.1.1.0) without
   VTK (382 MB against 1.3 GB), in the `dev` dependency group, pinned by
   `uv.lock`; the user-facing package doesn't depend on it. It needs the system
   packages `libgl1` and `libx11-6` (`.devcontainer/Dockerfile.local`; CI
   installs the same, R8a). Tests that use OCP begin with
   `pytest.importorskip("OCP")`, so a checkout without it still passes.

Requirements:

- **R1. Done** — coincident unions in a rotated or mirrored frame (Completed,
  run `agent/2026-12-14-coincident-unions`).
- **R2. Done, 2026-12-17** (kinds 1–3 in the run `agent/2026-12-16-r2-split`, kind 4 in `agent/2026-12-17-r3-tangency`;
  `spec/boolean-ops.md` §7.5, "Contact made by the operation";
  `notes/r2-non-manifold-options.md`): results that touch along a curve are
  split into manifold solids that share geometry, not topology, with a named
  "non-manifold result" error where the faces can't be paired (none found).
  Kinds 1–3 pass, with every grid cell R2 pinned. Kind 4, a face whose loops
  touch at a point (`test_coincident[cylinder-in-cylinder-*]`), was moved to
  R3 and passes since 2026-12-17: the walls are split along their tangent
  line, so each cap is kind 2's figure eight, which meshes.
- **R3. Done, 2026-12-17** (run `agent/2026-12-17-r3-tangency`; Completed;
  `spec/boolean-ops.md` §3.2, "Tangent sections") — tangency and degeneracy
  (order item 6): every case named R3 passes (tangent contact, kind 4, the
  cone apex, the 8 grid cells, and the two extreme-scale cases). The
  "≥95% of other placements" figure is reported, not gated on (decision 8
  of its goal): 53.3%, 78.7% without the gap cells, and what's left waits on
  the gaps and G-6/G-7. After gap 1 (2026-12-17): 57.5%, and 78.0% without the
  gap cells (66 gap-1 cells now wait on G-6, so they count). After gap 2
  (2026-12-17): 58.2%, and 78.2% without the gap cells.
- **R4. Done** (run `agent/2026-12-15-geometry-grid`; Completed) — required coincident cases, union and A−B, 100%, each also
  under an oblique rotation and a mirror: planar (same size, contained,
  offset, flush); cylindrical (equal-radius peg in hole, partial coaxial
  overlap). A pinned test.
- **R5. Done, measured** (run `agent/2026-12-15-geometry-grid`; Completed,
  `notes/grid-2026-12.md`) — the geometry grid: one generated, parametrized test.
  Today (2026-12-24, after the shared-edges run): clear overlaps in the
  matrix 1956 of 1956 pass (100%, the beta's bar), other placements 3497 of 3498
  (past the beta's 95% gate), all cells 8387 of 8388; the one
  failure is pinned with what it waits on (G-6). The other bars
  below are the beta's, not yet met.
  - Solids: box, sphere, cylinder, cone, torus.
  - Extrude: a closed profile per `Path2D` segment type (line, arc, quad,
    cubic).
  - Revolve: lines parallel, perpendicular and angled to the axis; an arc on
    the axis and off it; quad; cubic.
  - Ops: union, difference and intersection on every pair, including self.
  - Placements, per shape class (not a full cross product): overlap, touching
    or tangent, coincident faces, equal radii, contained.
  - Transforms: an off-axis rotation, a non-uniform scale.
  - Pass: compiles; a valid closed solid or a clean empty result; STEP read
    back through OCP with the volume within tolerance; and (since 2026-12-18,
    order item 8a) `mesh()` with the defaults gives a watertight, manifold,
    outward mesh of a non-empty result. The mesh's volume against the oracle
    is recorded, not judged.
  - Bar: 100% of clear overlaps inside the supported matrix; decision 4 for
    other placements; every failure a readable error, never a crash or a
    broken STEP.
- **R6. Done** — the supported matrix, decided 2026-12-15 (decision 8;
  Supported matrix, below).
- **R7. Done, 2026-12-20** (branch `agent/r7-docs`; brief
  `brief-2026-12-19-r7-docs.md`) — docs (order item 11): a README whose quickstart
  runs in the suite (`tests/test_readme.py`), and hand-written `.pyi` stubs with
  docstrings and `py.typed`, checked against the module by `mypy.stubtest`
  (`tests/test_stubs.py`). Sphinx and rustdoc are not required for the beta. LICENSE
  moved to R8a.
- **R8a. Done, 2026-12-23** (order item 12) — CI wheel builds on all five platforms and
  the smoke test, no publishing (decision 2); LICENSE. The local half, licenses,
  dependencies, metadata, the fast test set, the `abi3` wheel and
  `scripts/smoke_wheel.py`: run `agent/2026-12-22-r8a-local` (PR #35;
  `notes/unsupervised-2026-12-22-r8a-local.md`). The CI half,
  `.github/workflows/wheels.yml`: PR #36, green on five platforms, the sdist and the
  fast set. The full suites, run by manual dispatch, haven't been run in CI yet.
- **R8b. New** — the release: sdist, trusted publishing from a tag on `main`
  (decision 2). The name `jef-scad` was free on PyPI on 2026-12-23 (jef checked). Settled
  2026-12-24 (run `agent/2026-12-24-pre-release-cleanup`): what the sdist holds
  (`tests/test_sdist.py`), and that the license notices match the wheel
  (`tests/test_third_party_licenses.py`). The first-use fixes (run
  `agent/2026-12-24-first-use-fixes`) closed the cleanup's six findings, among them text
  without a size and a unit sphere minus a unit box. Their survey of first-try models had
  489 of 588 right. The shared edges (run `agent/2026-12-24-shared-edges`) fixed the other 99 at
  their causes: round-ended rods, STEP files of touching cavities, and shapes that line up at
  round numbers. What that run found and left is in `backlog.md` and the README's limits.
  **The site is published when `dev` is merged into `main`** (run `agent/2026-12-24-docs-site`) by
  `.github/workflows/docs.yml`, which jef has installed; Pages' source must be
  "GitHub Actions". The package's `Documentation` link already points there, and a PyPI page
  can't be edited, so publish the site before the upload. The two ordinary models the site's
  examples found failing, a rib in a corner and the letter "a", work since the run
  `agent/2026-12-24-flush-unions` (`notes/flush-unions.md`). What is left is
  rare, and in `backlog.md`.

R2–R5, R7, R8a, R8b and the gap work each get their own goal or brief from
control, in the Suggested order below.

### Supported matrix (R6)

Decided in control, 2026-12-15 (decision 8). The gaps are control's numbering;
each names the order item that does it.

- **Gap 1, done** (order item 7, Completed below): curved extrusion walls (arc,
  elliptical, quadratic, cubic) against cylinders, cones and spheres, and
  extrusions whose directions cross. Extrusion × torus stays a named error.
- **Gap 2, done** (order item 8, Completed below): a torus against a tilted
  plane. A torus against a non-coaxial cylinder, cone, sphere or torus stays a
  named error.
- **Gap 3, out** (after the beta): quadratic and cubic revolves (the general
  `Revolution` surface) stay a documented named error.
- **Gap 4, in, by a limited NURBS goal over two runs** (order items 9, 10):
  non-uniform scale of a sphere, cone, torus or line/arc revolve. A rational
  NURBS surface kind, exact for these: evaluation, derivatives, point
  inversion, control-point bounds, meshing, STEP export as a rational B-spline
  surface; no knot manipulation (faces split in uv). It keeps the source
  surface's implicit equation. Run 1 (done 2026-12-18): the surface kind and the
  ellipsoid, with scaled tubes and pucks as elliptic extrusions and the ellipsoid
  against every curved surface but the cone and torus. Run 2 (done 2026-12-18):
  the elliptic cone and its curved × curved pairs, the affinely coaxial rule for
  every revolved pair, and the elliptic torus (against a plane, and against an
  affinely coaxial partner; any other curved partner is a named error). STEP import
  isn't in the beta. Deferred only on a real blocker: per-pair special cases
  that keep multiplying, no exact STEP form, or run 1 stalling before the
  ellipsoid works end to end.
- **Gap 5, done** (order item 2, Completed below): intersection edges with no
  closed form are exported as `INTERSECTION_CURVE` (`.CURVE_3D.`), naming their
  two surfaces, with a cubic B-spline fitted within half the declared
  uncertainty. The fit exists only in the file; the kernel never stores an
  approximate curve.


## Suggested order

Set in control, 2026-12-15 (`brief-2026-12-15-ocp-and-matrix`, control's
roadmap "jefscad beta"), replacing the order agreed with jef on 2026-12-13,
whose first items (the three small exact bugs, multi-digit dice labels, mesh
quality with a real d4, coincident unions in a rotated or mirrored frame)
landed by 2026-12-14 (Completed, below). The beta gates on R1–R8b (Beta
release, above); items marked **[beta]** are needed for it.

1. **Done** — OCP in the container, R6 decided (2026-12-15, Completed).
2. **Done** — **STEP `INTERSECTION_CURVE` export,** and an OCP read-back of
   the STEP corpus (2026-12-15, Completed).
3. **Done** — **the geometry grid,** and the pinned coincident cases
   (2026-12-15, Completed).
4. **Done** — **the grid's kernel bugs G-1 to G-3, on the clear
   overlaps** (run `agent/2026-12-16-grid-kernel-bugs`,
   2026-12-16; Completed). G-1, G-2, G-3 and G-4 reach 0 cells; G-5 (OCP's
   sphere volumes, 24 cells) is placed later, with the gap goals or the
   STEP pcurve work.
5. **Done** (kind 4 closed by R3, 2026-12-17) — **[beta: R2]** **split non-manifold results** (run
   `agent/2026-12-16-r2-split`, 2026-12-16; Completed). Kinds 1–3 of
   `notes/r2-non-manifold-options.md` pass: the 16 X-COCY and 7 X-KISS grid
   cells, the two sweep wedges, and regression tests per kind
   (`tests/test_r2_split.py`). The 7 X-COPL-C cells are re-tagged G-6. No
   input found reaches the fallback; its message is tested in Rust, and
   `test_boolean_errors`' "open result" case stays skipped with that reason.
   Kind 4, `test_coincident[cylinder-in-cylinder-{difference,union}]` × 3,
   passes since 2026-12-17, mesh included: the walls are split along their
   tangent line (R3, item 6), no mesh weld.
6. **Done, 2026-12-17** (run `agent/2026-12-17-r3-tangency`; Completed) —
   **[beta: R3]** **Tangency and degeneracy:** the tool through a cone's apex
   (3 scales), the tangent-ellipse and torus-equator xfails, kind 4 and the
   two extreme-scale xfails (state 1c) pass; so do the 8 grid cells pinned
   on R3, whose lines are deleted.
7. **Done, 2026-12-17** (run `agent/2026-12-17-gap1-extrusion`; Completed) —
   **[beta: gap 1]** **Extrusion × cylinder / cone / sphere** for curved walls
   (arc, elliptical, quadratic, cubic), and extrusions whose directions cross.
   Grid: of the 564 cells pinned on gap 1, all 348 clear overlaps pass and 150
   of the 216 others; 66 are re-pinned on G-6.
8. **Done, 2026-12-17** (run `agent/2026-12-17-gap2-torus-plane`; Completed) —
   **[beta: gap 2]** **A torus against a tilted plane.** Grid: all 88 cells
   pinned on gap 2 pass (64 clear overlaps, 24 touch), none re-pinned; decision
   4's special planes (bitangent, tangent along a parallel, tangent at an
   outer- or inner-equator point, tangent at a tilted point) pass at 3 scales.
8a. **Partial, 2026-12-18** (run `agent/2026-12-18-grid-mesh-check`; Completed)
   — **the grid meshes its cells.** Of the 37 cells that exported but didn't
   mesh (6 clear, 31 other), 35 pass after three root-cause fixes (a planar
   loop touching itself, slits, S-shaped cubic edges); 2 clear cells,
   `ex-line:rv-arc-on:b-a:cross:{none,rotate}`, stay on backlog G-8.
9. **Done, 2026-12-18** (run `agent/2026-12-18-gap4-ellipsoid`; Completed) —
   **[beta: gap 4, run 1]** **The rational NURBS surface kind and the
   ellipsoid.** Grid: of the 1380 cells pinned on gap 4, 603 pass, 68 are
   re-pinned on G-6 and 1 on G-8 (`ex-line:rv-arc-on:b-a:cross:scale`, as its
   unscaled twin: the only clear cell of the required set that fails); 708 wait
   on run 2.
10. **Done, 2026-12-18** (run `agent/2026-12-18-gap4-cone-torus`; Completed) —
    **[beta: gap 4, run 2]** **The elliptic cone, curved × curved pairs, then
    the torus.** Grid: of the 708 cells pinned "gap 4 run 2", 630 pass (all 216
    clear overlaps); 78 are re-pinned on G-6 (73 whose unscaled twins are G-6,
    5 coincident walls of two mapped revolves). Grid 7016 → 7646, no
    regression.
10a. **Done, 2026-12-18** (run `agent/2026-12-18-step-pcurves`; Completed) —
    **[beta: G-5]** **STEP pcurves.** Every edge is written with a pcurve on
    each of its faces (`spec/meshing-export.md` §6.4, "Pcurves"), exact where
    the image is a line or conic, else fitted for the file; OCP uses them. All
    24 G-5 cells pass and left `tests/grid_xfail.toml`; run 1's revolved
    ellipsoid under rotate-then-scale reads back 3.5e-11 off; grid 7646 → 7670,
    no regression. The in-repo reader checks every pcurve and uses them in place
    of projecting (a torus section 128 s → 3 s).

Order after 10a, set in control (2026-12-18):

10b. **Done, 2026-12-18** (run `agent/2026-12-18-mesher-causes`; Completed) —
    **[beta: G-8]** **G-8's mesher causes.** One cause behind G-8's last cells
    and the crossing cylinders: a face's triangulation used a straight mesh
    segment that a b-rep edge of two other faces owns (a hole's bridge now goes
    through a Steiner vertex; those segments are never diagonals; no CDT
    needed). Also: a pole's pcurve point judged in 3D units, the marcher through
    a near-tangent plane's narrow neck, a boolean's one-segment closed path built
    as half turns, `Node.faces()` of a wall swept from one closed segment. Grid
    7670 → 7673, clear overlaps 1956 of 1956 (100%), no regression; 54 tests
    at 3 scales (`tests/test_mesher_causes.py`).
10c. **Done, 2026-12-19** (run `agent/2026-12-19-g6-flush-faces`; Completed) —
    **[beta: G-6]** **G-6, to the ≥95% gate on other placements** (decision 4).
    Flush and stacked faces with curved outlines resolve from the operands'
    exact curves: coplanar rims split where they cross, a flush Bézier rim as
    its own cut, a stacked ring's equal rim welded, shared corners shared, a
    plane face's own elliptic rim as its section (`notes/g6-causes.md`). G-7 too:
    walls swept from one Bézier are one surface. Other placements 2783 → 3493 of
    3498 (79.6% → 99.9%), grid 7673 → 8383, no regression; 87 tests at 3 scales
    (`tests/test_g6_flush_faces.py`). Left: 5 `equal-radii:scale` cells on G-6
    (mapped wall halves whose uv spans a whole turn; `backlog.md`).
11. **Done, 2026-12-20** (branch `agent/r7-docs`) — **[beta: R7]**
    **Documentation:** `README.md` (install, a quickstart run by
    `tests/test_readme.py`, the supported matrix, the beta's named errors) and PyPI's
    long description; `python/jef_scad/_jef_scad.pyi` and `py.typed`, every export typed
    with a docstring, checked by `mypy.stubtest` (mypy in the dev group only). Docstrings
    live in the stub; Rust `///` for `help()` is deferred to a crates.io release
    (`backlog.md`).
12. **Done, 2026-12-23** (PRs #35 and #36) — **[beta: R8a]** **CI wheel builds** on all
    five platforms and the smoke test, no publishing; LICENSE; the dependency cleanup;
    a fast/full split of the tests. `.github/workflows/wheels.yml` runs on pull
    requests into `dev`.
13. **[beta: R8b]** **The release.**

Order set with jef on 2026-12-16 (the goal of item 4, decision 7): the
grid's kernel bugs first, then R2, R3, the gaps, docs, CI wheels and the
release. G-6 (454 other-placement cells, 520 with gap 1's 66) and G-7 (42)
are placed once the gap goals land. The grid (`notes/grid-2026-12.md`,
regenerated 2026-12-19 after the G-6 flush-faces run): clear overlaps in the
matrix pass 1956 of 1956, the beta's 100% bar (10b); other placements 3493 of
3498 (99.9%), past the ≥95% gate (10c). Docs (R7, 11) and CI wheels (R8a, 12) done.
Next: R8b.

After the beta, not ordered:

- **The general `Revolution` surface** (gap 3: quadratic and cubic revolves
  stay a named error in the beta) (state 4).
- **The rest of the NURBS fallback:** horn and spindle tori, knot
  manipulation, STEP import (state 4).
- **STEP beyond the beta:** the Tier 3 surfaces and `Mesh` export (state 4).
  jef's manual FreeCAD read on the host stays possible any time (decision 5).
- **Documentation beyond R7:** rustdoc, Sphinx / ReadTheDocs (state 4).
- **The small-text d100 target** (Dice MVP, below).


## Open work

### Dice MVP

- **Done — single- and multi-digit labels engrave** (Completed, below). All
  seven dice (d4–d20, d100), regular and oblique, auto and small size, engrave
  into closed, manifold single solids with the expected volume
  (`notes/dice-2026-12-multi-digit.md`, 28 of 28 `one` runs OK, against 20 in
  the evaluation;
  `tests/test_dice_standard_set.py`, no xfails left).
- **Done — mesh quality for printing** (Completed, below). `dice.print_mesh`
  refines every die of the probe, and the 4 real d4s, above the floor π/180 rad;
  all but two reach the target π/9 rad (`notes/dice-2026-12-print-ready.md`;
  `tests/test_dice_refined.py`).
- **Partial — the target on the small-text d100s:** regular and oblique d100 at
  0.4 × the auto size stop at 0.198 and 0.034 rad (above the floor, below π/9
  and π/10): 1 and 8 circumcenters on curved glyph walls cannot be located by
  the walk through tangent charts (`notes/dice-2026-12-print-ready.md`, "Where
  the target stops"). Not scheduled.
- **Done — a real d4** (Completed, below): `dice.engrave_vertex_labels`.
- The earlier claim that multi-island engraving is sensitive to the order of
  the cuts is not reproduced: success depends on the glyph pairs in a label,
  not the order (state 2).

### Kernel bugs found by the evaluation

Found by the geometry grid (2026-12-15): backlog G-1 to G-7, 1026 cells, with
reproducers (`backlog.md`, "From the geometry-grid run";
`notes/grid-2026-12.md`). Before that none were open. Fixed 2026-12-14 (Completed): unions of mirrored primitives and
coincident unions in a rotated frame; the transform test's oracle no longer
swallows bugs; the "open result" message is tested in Rust (state 1d). Fixed
2026-12-13: cubic Bézier signed area, "11" nesting, the mesher panic.

### Booleans: surface–surface intersections (track 4)

- **Done — extrusion × cylinder / cone / sphere** (gap 1, 2026-12-17,
  Completed): curved walls of every profile kind are marched. Extrusion ×
  torus stays a named error (`test_gap1_extrusion.py`,
  `test_ellipse_pairs::test_unsupported_pair_is_a_clear_error`).
- **Done — extrusion × extrusion (non-planar):** parallel walls of any profile
  work, and walls whose directions cross are marched (gap 1, 2026-12-17).
- **Partial — curved × curved (numeric):** everyday positions pass at three
  scales; a section tangent to a sphere's seam and a tool beside the apex
  pass since 2026-12-16, a tool through the apex since 2026-12-17; the
  elliptic cone and ellipsoid against every curved surface since gap 4
  (2026-12-18). Left: an elliptic torus against a curved surface that isn't
  affinely coaxial with it (a named error).
- **Done — non-manifold results: split (§7.5; order item 5):** sweep
  wedges touching along the axis and every R2 grid cell pass (2026-12-16);
  internally tangent cylinders (kind 4) pass, mesh included, since
  2026-12-17.
- **Done for the beta — degeneracy coverage (R3):** every tangent / apex /
  extreme-scale xfail of state 1c passes since 2026-12-17. The spec's
  "unsupported" note on a section tangent to a sphere's equator or seam is
  stale for the tested cases (backlog, "From the R3 tangency run").
- **Partial — torus / revolution pairs:** coaxial revolved pairs and every plane
  work (a tilted plane since gap 2, 2026-12-17, convex and concave torus faces,
  the special planes included); a cone meridian through a torus profile vertex
  is an xfail; non-coaxial pairs stay named errors through the beta (state 3, 4).

### Surfaces (track 5)

- **Open — general `Revolution` surface** for Bézier / elliptical profiles
  (named errors today) (state 4). Out of the beta (gap 3).
- **Done for the beta — constrained rational NURBS fallback** (2026-12-18, gap 4
  runs 1 and 2: `Surface::Nurbs` for the ellipsoid, the elliptic cone and the
  elliptic torus, `src/nurbs.rs`); horn/spindle tori after the beta (named errors
  today) (state 4). In the beta, limited:
  the surface kind for non-uniform scale of a sphere, cone, torus or line/arc
  revolve (gap 4, order items 9, 10); the rest after it.
- **Decided** (R6, 2026-12-15): the NURBS fallback, limited to gap 4, comes
  before narrower analytic surfaces; the general `Revolution` surface is out of
  the beta (gap 3).

### STEP (track 6)

Landed in the run `agent/2026-12-18-mesher-causes` (2026-12-18), with evidence
(`notes/unsupervised-2026-12-18-mesher-causes.md`, `tests/test_mesher_causes.py`):

- **G-8 closed (order item 10b):** the 3 clear cells mesh, so all 1956 clear
  overlaps pass. The mesher knows every edge's sample segments before meshing
  any face; a face never takes one as an ear-clip diagonal, and a hole's bridge
  along one goes through a Steiner vertex at its uv midpoint
  (`spec/meshing-export.md` §4.1). Five more causes: the mesher's pole test in
  3D units (a sphere at 1e3); the marcher steps through a positive minimum of
  the normals' cross product (a torus cut near a tangent plane, circular and
  elliptic); a boolean's operand builds a full-turn segment as two half turns
  (`spec/boolean-ops.md` §2; a primitive alone keeps its seamed face);
  `Node.faces()` describes a wall swept from one closed segment. Grid 7670 →
  7673; no regression.

Landed in the run `agent/2026-12-18-step-pcurves` (2026-12-18), with evidence
(`notes/unsupervised-2026-12-18-step-pcurves.md`, `tests/test_step_pcurves.py`):

- **Pcurves (order item 10a, G-5):** every edge is a `SURFACE_CURVE` with one
  `PCURVE` per face, a `SEAM_CURVE`, or an `INTERSECTION_CURVE` naming the two
  faces' `PCURVE`s; exact lines and conics where the image is one, cubic
  B-splines fitted for the file elsewhere (every pcurve on the B-spline
  surface). OCP keeps the written pcurves (except on planes and at poles, where
  it builds its own), and G-5's lens reads 1e-10 off.

Landed in the run `agent/2026-12-18-gap4-cone-torus` (2026-12-18), with evidence
(`notes/unsupervised-2026-12-18-gap4-cone-torus.md`, `tests/test_gap4_cone_torus.py`):

- **Gap 4 run 2, the elliptic cone and the elliptic torus (order item 10):**
  two more sources of `Surface::Nurbs`, each in its source's uv with its
  implicit equation and a fixed rational B-spline form (the cone's 9 × 2,
  degree 1 along a ruling; the torus's 9 × 9). Elliptic cone × plane is an exact
  ellipse or a pair of rulings where the conic allows, else marched; × curved is
  marched. The affinely coaxial rule makes every pair of one map's images of
  coaxial revolved surfaces exact, contacts included. Elliptic torus × plane is
  marched. Grid 7016 → 7646, no regression; every clear overlap of the run
  passes.

- **Open — `INTERSECTION_CURVE` export** for intersection edges with no
  closed form, and an OCP read-back of the STEP corpus (gap 5, order item 2).
- **Done — OCP reads jef-scad STEP** (`tests/test_step_ocp.py`, cuboid and
  cylinder; Completed); the corpus read-back is gap 5. FreeCAD stays jef's
  manual check on the host (decision 5).
- **Open — Tier 3 surfaces, `Mesh` export.** **Deferred — STEP import**, behind
  the NURBS fallback (`backlog.md`) (state 4).

### Documentation (track 7)

- **The site exists** (run `agent/2026-12-24-docs-site`): Sphinx, furo and MyST in `docs/`, tutorials, guides and
  an API reference made from the stub by sphinx-autoapi; every example runs as a test. Decided
  by jef 2026-12-24: GitHub Pages, not ReadTheDocs, and `spec/` is linked, not republished.
- **Open:** rustdoc (658 `missing_docs` warnings, no lint), Rust `///` docstrings for `help()`
  and `DEVELOPMENT.md` (`backlog.md`).


## Completed

Landed in the run `agent/2026-12-19-g6-flush-faces` (2026-12-19), with evidence
(`notes/unsupervised-2026-12-19-g6-flush-faces.md`, `notes/g6-causes.md`,
`tests/test_g6_flush_faces.py`):

- **G-6 and G-7, order item 10c:** other placements 2783 → 3493 of 3498 (99.9%), past
  the beta's 95% gate; G-7's 42 cells and 668 of G-6's 673 pass; 5 cells left on G-6.
  Phase 1 splits coplanar rims where they cross (§3.3's edge-edge points), flush and
  stacked rims are attached as their own edges with exact pcurves (Bézier ones too),
  a stacked ring's equal rim and two outlines' shared corners are welded, and walls
  swept from the same Bézier are one surface (§7.6).

Landed in the run `agent/2026-12-18-gap4-ellipsoid` (2026-12-18), with evidence
(`notes/unsupervised-2026-12-18-gap4-ellipsoid.md`, `tests/test_gap4_ellipsoid.py`):

- **Gap 4 run 1, the rational NURBS surface kind and the ellipsoid (order
  item 9):** `Surface::Nurbs`, the affine image of a sphere in the sphere's uv,
  with its implicit equation, a fixed rational B-spline form (STEP's
  `B_SPLINE_SURFACE_WITH_KNOTS` + `RATIONAL_B_SPLINE_SURFACE`) and control-point
  bounds. A sphere under any affine map is an ellipsoid, built in its principal
  frame; ellipsoid × plane is an exact ellipse, ellipsoid × curved is marched;
  scaled tubes and pucks are elliptic extrusions. Grid 6413 → 7016, no
  regression; the required set's clear overlaps pass 151 of 152 (the last is
  G-8's open cause).

Landed in the run `agent/2026-12-18-grid-mesh-check` (2026-12-18), with evidence
(`notes/unsupervised-2026-12-18-grid-mesh-check.md`, `tests/test_grid_mesh_check.py`):

- **The grid meshes its cells (order item 8a, partial):** every non-empty
  result must also mesh watertight, manifold and outward; a failure is the
  kind `mesh`, pinned on backlog G-8; the mesh's volume against the oracle is
  recorded and summarized by `report`. 37 cells newly failed; 35 pass again
  after three fixes: a planar face's loop that touches itself is split into a
  figure eight (and the ear clipper drops the spike it leaves), slit loops are
  dropped at reassembly, and edge sampling measures an S-shaped cubic at its
  quarter points. 2 clear cells stay on G-8. Grid 6415 → 6378 (pinned) → 6413;
  no regression; 15 regression tests at 3 scales.

Landed in the run `agent/2026-12-17-gap2-torus-plane` (2026-12-17), with evidence
(`notes/unsupervised-2026-12-17-gap2-torus-plane.md`, `tests/test_gap2_torus_plane.py`):

- **Gap 2, a torus against a tilted plane (order item 8):** the spiric section
  is traced by the marcher, seeded from the torus face, and exported as an
  `INTERSECTION_CURVE`; a torus face's culling box holds its bulge; a closed
  section of no extent is contact. The mesher legalizes a trimmed torus face in
  a scale-free chart, unwraps `v`, takes the uv midpoint across the tube, drops
  stale edge-map entries, avoids other faces' diagonals in ear clipping and hole
  bridges, records every face's mesh edges, and gives numeric edges four segments
  at least. All 88 gap-2 cells pass (6327 → 6415) and mesh, none regress; 201
  regression and special-case tests
  (convex and concave torus faces, 3 scales, OCP read-back, mesh, a volume
  oracle).

Landed in the run `agent/2026-12-17-gap1-extrusion` (2026-12-17), with evidence
(`notes/unsupervised-2026-12-17-gap1-extrusion.md`, `tests/test_gap1_extrusion.py`):

- **Gap 1, curved extrusion walls (order item 7):** arc, elliptical, quadratic
  and cubic walls against cylinders, cones and spheres, and any two curved walls
  whose directions cross, are traced by the marcher, which measures a wall by the
  closest point on its profile's unbounded curve. With it: rulings ending on a
  curved boundary are refined onto it; a marched branch's end moves to the exact
  boundary crossing; short pieces of section are seeded; a closed loop isn't
  traced twice; and the mesher doesn't wrap a wall's `u`. All 348 gap-1 clear
  cells pass, 150 of the 216 others, and 66 are re-pinned on G-6 (5825 → 6327,
  with 4 gap-4 cells that pass too); none regress; 58 regression cases.

Landed in the run `agent/2026-12-17-r3-tangency` (2026-12-17), with evidence
(`notes/unsupervised-2026-12-17-r3-tangency.md`, `tests/test_r3_tangency.py`):

- **R3, tangency and degeneracy (order item 6):** a plane or wall tangent to
  a cylinder or an elliptical wall along a ruling, and two cylinders tangent
  along a line, cut each other along it; a coaxial section along an existing
  edge attaches that edge to the other face; cuts are split at other cuts'
  end vertices; tied rays in the DCEL are ordered by bend; one STEP vertex
  per position within a solid; a numeric section ends at a cone's apex; the
  plane-parallel test is dimensionless; the mesher's loop check rejects
  disjoint boxes exactly. The 14 remaining xfails of state 1c pass (73 →
  59 xfailed) and so do the 8 R3 grid cells (5817 → 5825); none regress;
  16 tests in `tests/test_r3_tangency.py`.

Landed in the run `agent/2026-12-16-r2-split` (2026-12-16), with evidence
(`notes/unsupervised-2026-12-16-r2-split.md`, `tests/test_r2_split.py`):

- **R2's split, kinds 1–3 (order item 5, partial):** an edge used by 2k faces
  is split into k edges at reassembly, paired by the faces' radial order (a
  second-order step into each face where they're tangent), with vertices
  split per fan; loops that touch get distinct vertices, and the mesher
  accepts segments meeting at coincident vertices. 23 grid cells pass (5794 →
  5817), none regress; the two sweep wedges pass; 9 new tests.

Landed in the run `agent/2026-12-16-grid-kernel-bugs` (2026-12-16), with
evidence (`notes/unsupervised-2026-12-16-grid-kernel-bugs.md`,
`notes/grid-2026-12.md`, `tests/test_grid_kernel_causes.py`):

- **The grid's kernel bugs G-1 to G-4 (order item 4):** 265, 99, 136 and 2
  cells, all passing now, fixed in eight commits, each with its own
  regression test: a plane's section square to an oblique axis; a
  ruled wall's rulings against a flat face; a flat face's cut across an
  extrusion refined onto the exact boundary; a flat wall's pcurve in its own
  uv; section pieces from boundary crossings with the cone-apex gap closed;
  an edge's plane crossing bisected on the raw distance; a flat face's short
  pieces against a curved wall; a numeric section scaled by the faces' shared
  box. 576 more grid cells pass (5218 → 5794), none regress; R3 73 → 8,
  R2 35 → 30 and G-6 458 → 454 on the way. The backlog's "Sphere minus a
  long crossing cylinder" is fixed too.

Landed in the run `agent/2026-12-15-geometry-grid` (2026-12-15), with evidence
(`notes/unsupervised-2026-12-15-geometry-grid.md`, `notes/grid-2026-12.md`):

- **The declared STEP uncertainty is the kernel's vertex snap:** 1e-6 of the
  model's reference length (the boolean scene's diagonal, carried through
  imports and transforms), never less than twice the fit tolerance; the
  B-spline fit stays at half of 1e-9 of the diagonal. `spec/meshing-export.md`
  §6.4, `notes/spec-decisions.md`; `tests/test_step_uncertainty.py`; the corpus
  and intersection-curve files read back with unchanged volumes.
- **R4, the pinned coincident cases:** `tests/test_coincident_r4.py`, 66 tests:
  planar (same size, contained, offset, flush) and cylindrical (an equal-radius
  peg in a hole, a partial coaxial overlap), union and A − B, in no frame, an
  oblique rotation and a mirror, closed-form volumes from OCP's read-back and
  the coincident-face rules probed by OCP's classifier. Three kernel fixes:
  the peg's flush rim is welded; a section sample on a plane face's boundary
  is accepted; a rim lying in a plane doesn't cross it.
- **R5, the geometry grid** (order item 3): `tests/test_grid.py` with
  `grid_cells.py`, `grid_runner.py` and the pinned failures in
  `grid_xfail.toml`. 16 shapes, 4 ops, 7 placements, 3 transforms: 8388 cells,
  each built in a worker subprocess, exported, read back by OCP and judged by
  closed forms and inclusion–exclusion. `pytest` runs a 165-cell sample;
  `pytest -m grid` runs all. No panic or crash; out-of-matrix cells all give
  a named error or the right answer; 3170 failing cells pinned by what they
  wait on (`notes/grid-2026-12.md`).

Landed in the run `agent/2026-12-15-intersection-curve-export` (2026-12-15),
with evidence (`notes/unsupervised-2026-12-15-intersection-curve-export.md`):

- **OCP reads the whole STEP corpus** (order item 2, first half): all 32 parts
  of `tests/test_step_export.py` at scales 1, 1e-3, 1e3 are valid in OCP with
  the expected solid count and the volume within 1e-6 of a closed form (worst
  3.4e-15); `tests/test_step_ocp_corpus.py`. OCP found nothing to fix: the
  predicted rejections (radius-0 cone apex, `VERTEX_LOOP` pole caps, void
  shells) don't occur, OCP's load and transfer checks are empty and its face
  counts equal the kernel's.
- **Numeric intersection edges export** (gap 5, order item 2): an
  `INTERSECTION_CURVE(.CURVE_3D.)` of the two faces' surfaces with a cubic
  B-spline fitted within half the declared uncertainty, checked at export time
  (`src/curvefit.rs`; spec `meshing-export.md` §6.4). Crossing cylinders
  (union, difference), sphere and cone minus a crossing cylinder, Steinmetz and
  truncated Steinmetz, at three scales: valid in `step_reader.py` (which checks
  the B-spline against both surfaces within the uncertainty) and in OCP, volume
  within 1e-5 of the OCP-built oracle (worst 4.0e-6) and within 1e-8 of the
  closed form where there is one; `tests/test_step_intersection_curves.py`,
  Rust `curvefit::tests`.

Landed with `brief-2026-12-15-ocp-and-matrix` (2026-12-15, `pair`), with
evidence:

- **OCP in the container, R6 decided** (order item 1) — `libgl1` and
  `libx11-6` from `.devcontainer/Dockerfile.local`; `cadquery-ocp-novtk`
  8.0.1.1.0 in the `dev` dependency group (decision 9). A cuboid and a cylinder
  exported by jef-scad are read back by OCP as valid shapes with the exact
  volume (`tests/test_step_ocp.py`). The supported matrix and the beta order
  are above (decision 8, Supported matrix, Suggested order).

Landed in the run `agent/2026-12-14-coincident-unions` (2026-12-14), with
evidence:

- **Coincident unions in a rotated frame** — two causes, both rounding: the
  mesher kept a loop's closing vertex twice when a corner at a plane chart's
  origin came back as 1e-17 (`dedupe_loop` now uses the loop's own tolerances);
  a second union snapped a merged wall to a vertex an earlier union had welded
  away (`patch::snap_vertex` prefers a vertex in use). `lshape` under
  `rotate-oblique` and `three-boxes` under `rotate-translate` pass against their
  in-place oracle; `tests/test_coincident_unions_transformed.py`, Rust
  `an_obliquely_rotated_box_unioned_with_itself_meshes`,
  `a_rotated_stack_unioned_onto_a_merged_wall_reuses_its_vertices`,
  `dedupe_closes_a_loop_whose_start_carries_rounding_noise`,
  `snapping_prefers_a_vertex_in_use_over_a_nearer_orphan`.
- **Coincident unions of mirrored primitives** — merged coplanar faces were
  emitted with every loop as a hole when the face is anti-aligned with its
  surface (every face after a reflection); each piece from the outline algebra
  is now oriented by its own face. `lshape` and `three-boxes` under `mirror-x`
  and `mirror-rotate` pass; `tests/test_coincident_unions_transformed.py`
  (anti-aligned shared face, mirrored with unmirrored twin, mirror + oblique
  rotation, difference and intersection), Rust
  `a_union_of_mirrored_boxes_keeps_its_merged_faces`.
- **The transform test's oracle** skips only the 12 by-design cases, by message;
  any other error fails (`tests/test_boolean_transform.py::_oracle`).
- **The "open result" message** — tested in Rust
  (`an_open_result_names_the_edge_its_location_and_its_faces`); the Python case
  stays skipped with a narrowed reason (no input fails that way by design).
- Dice probe, 32 refined runs: unchanged (closed, manifold, one solid, same
  volume error, refined angle and target).
- `spec/python-api.md` §6 matches `Mesh.refine` / `Mesh.quality` (radians,
  `split_brep_edges`, `sharp_corner`).

Landed in the run `agent/2026-12-14-print-ready-dice` (2026-12-14), with
evidence:

- **Angles in radians at every public boundary** — `Mesh.refine(min_angle=...)`
  and `Mesh.quality()`'s `min_angle` / `max_angle` (were degrees);
  `tests/test_angle_units.py` (3-4-5 prism), `tests/test_refine.py` (renamed
  keys); every other public angle input was already radians (the audit is in
  `notes/unsupervised-2026-12-14-print-ready-dice.md`).
- **Mesh quality for printing** — `Mesh.refine(split_brep_edges=True)`: Ruppert
  refinement that splits b-rep edges on both faces at once (spec
  `meshing-export.md` §4.4, `notes/spec-decisions.md`); `dice.print_mesh`
  (opt-in; `mesh()` unchanged). All 32 probe runs above π/180 rad, closed,
  manifold, one solid, volume error no worse than before; 30 reach π/9
  (`notes/dice-2026-12-print-ready.md`). `tests/test_dice_refined.py` (the
  floor on all 28 standard runs, π/9 pinned on 26), Rust
  `splitting_brep_edges_*`, `a_sharp_input_corner_is_exempt_and_refinement_terminates`.
- **A real d4** — `dice.polytope_vertices`, `vertex_label_layout`,
  `engrave_vertex_labels`: a number per vertex, three glyphs per face, each top
  towards its vertex. `tests/test_dice_d4.py` (regular and oblique, auto and
  small: engraves, layout, orientation, refined to π/9); probe rows `d4v`.

Landed in the run `agent/2026-12-13-multi-digit-labels` (2026-12-13), with
evidence:

- **Cubic Bézier signed area** — `cubic_power` returned its coefficients in the
  wrong order; `tests/test_path_area.py` (marks removed), Rust
  `cubic_signed_area_matches_the_closed_form`.
- **A repeated glyph nested as a hole ("11")** — the nesting ray ran level with
  the twin glyph's vertex through a 1-ulp gap in the sampled outline; the
  outline is now closed by construction. `test_repeated_glyph_splits_into_two_components`
  (mark removed), `tests/test_repeated_glyphs.py` ("11", "111", "1111" at
  0.05–1.0), Rust `repeated_glyphs_are_separate_outers_at_every_size`.
- **The mesher panic** on a sphere minus a box built in a rotated frame — an
  unchecked index in the structured-patch path;
  `tests/test_rotated_sphere_minus_box.py` (3 angles); the four `sphere-minus-box`
  oracle skips in `test_boolean_transform` now run and pass (skips 42 → 38).
- **Booleans between parallel ruled walls** (S-EX-EX-RULED, S-PL-EXP for
  quad/cubic profiles) — rulings through the 2D crossings of the cross-sections
  (`src/section2d.rs`, `parallel_ruled_cuts`; spec `boolean-ops.md` §3.2
  "Parallel ruled walls"; `notes/spec-decisions.md`). With it, three fixes on
  the paths the rulings meet: clipped plane–extrusion endpoints at the middle of
  the tolerance band, `refine_to_boundary` onto Bézier edges, and refinement of
  trimmed Bézier walls in the mesher. `tests/test_parallel_ruled_walls.py`
  (5 wall pairs × 3 ops × 3 scales, 4 two-glyph tool unions × 3 scales).
- **Multi-digit dice labels** — `test_d12_oblique_engraves`,
  `test_d100_regular_engraves`, `test_d20_regular_engraves`,
  `test_union_of_the_glyph_tools_of_a_two_digit_label` (marks removed); the dice
  probe, all 28 `one` runs OK (`notes/dice-2026-12-multi-digit.md`).

Found done by the evaluation (2026-12-13), with evidence:

- **Plane–plane, plane–extrusion (line, quad, cubic, arc), plane–cylinder /
  cone / sphere** — at three scales, no xfails (state 3).
- **Plane–cone parabola / hyperbola** — numeric SSI;
  `test_plane_curved[cone-parallel-hyperbola]` at 1, 1e-3, 1e3 (state 3).
- **Coincident curved faces** — identical and coaxial quadrics, stacked
  cylinders, partial overlap of curved coplanar outlines; spec
  `boolean-ops.md` §7.6; `test_coincident`, `test_coincident_partial` (state 1a,
  3). Pinched results stay open (non-manifold policy).
- **Torus, `js.revolve` of lines and arcs** — `test_revolve` at 1e-6..1e6
  (state 4).
- **Non-uniform scale of cylinders and extrusions** — `test_non_uniform_scale`;
  spheres, cones and oblique maps are named errors (state 4).
- **STEP export (AP242)** — `tests/test_step_export.py`, 118 tests, a 32-part
  corpus at three scales; numeric curves a named error (state 4).
- **Single-glyph polytope dice** — `tests/test_dice_standard_set.py` (state 2);
  multi-digit since the run above.
- **Transform of a boolean or select result** — partial: mapping a result works
  (`test_boolean_transform`); building in a rotated or mirrored frame has the
  bugs above (state 1d, 6).

Earlier (not re-evaluated; their tests pass in the baseline):

- Scale-robust booleans (2026-11-24, branch `scale-robust-booleans`) — fixed the
  uv units bug behind the unit-scale d8 failures; relative tolerances on the
  planar/extrusion path (`tolerance::MIN_SCALE`, no more `.max(1.0)` floors
  there); bbox-connected group partitioning in `boolean()`; boolean errors that
  name the operation, group, operand extents and open-edge location;
  shape-aware auto text size and `EngravingWarning`; scale suite
  `tests/test_scale_robust.py` (1e-6..1e4), `tests/test_unit_scale_d8.py`,
  `tests/test_dice_fit.py`, `tests/test_boolean_errors.py`;
  `notes/tolerance-audit.md`.
- MeshViewer camera and lighting QOL (2026-11-01) — orbit elevation camera,
  projected-bounds fit, per-widget camera trait/get_camera, camera-relative
  lighting, and `examples/mesh-viewer-camera.py`.
- Per-face color through b-rep, mesh, and viewers (2026-11-01) — opaque
  `Color` API, node-entry color metadata, boolean/coincident propagation,
  `Mesh.face_colors`, viewer v3 colors; `tests/test_color.py`.
- `Node`/`Path2D` diagnostics (2026-11-01) — `repr` expressions, Unicode tree
  `str`, transform-command AST storage, `ryu` floats; `tests/test_node_debug.py`.
- `mesh-dcel-plan.md` — internal half-edge mesh plus b-rep `EdgeClass`.
- `viewer-plan.md` — WebGL-primary mesh viewer with canvas fallback.
- `mesh-triangulation-slivers.md` — shading and planar cap-sliver cleanup.
  Superseded in part: slivers remain on every die's caps (state 2, 4).
