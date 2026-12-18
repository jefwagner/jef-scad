# Unsupervised run 2026-12-18: STEP pcurves (G-5, order item 10a)

Goal: `notes/goal-2026-12-18-step-pcurves.md` (approved by jef 2026-12-18).
Branch `agent/2026-12-18-step-pcurves`, from `dev` at 82f5b56. Agent: Claude
Code (Opus 5.5), no spend tracking. First commit 21:49 UTC, closed about 22:45:
well inside the 10 hours, 7 of the 30 commits.

**Status: done.** Every STEP edge now carries a pcurve on each of its faces, and
OCP uses them. All 24 G-5 cells pass and no line of `tests/grid_xfail.toml` names
G-5. Run 1's revolved ellipsoid under rotate-then-scale, cut by the prism, reads
back 3.5e-11 off its closed form (bar 1e-5). Both suites are green with no
regression against the base, by script, and each runs under 15 minutes.

## Results

| | base (82f5b56) | after |
|---|---|---|
| `cargo test --release` | 273 passed, 2 ignored | 277 passed, 2 ignored |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean | clean |
| `pytest` | 3478 passed, 23 skipped, 12 xfailed; 10 min 50 s | 3532 passed, 23 skipped, 12 xfailed, 0 lost; 11 min 26 s |
| `pytest -m grid` (mesh check) | 7646 passed, 742 xfailed; 12 min 2 s | 7670 passed, 718 xfailed, 0 lost; 12 min 42 s |
| grid, clear overlaps in the matrix | 1929 of 1956 (98.6%) | 1953 of 1956 (99.8%; the 3 left are G-8's) |
| grid, other placements | 2783 of 3498 (79.6%) | 2783 of 3498 (79.6%) |
| grid, all cells | 7646 of 8388 (91.2%) | 7670 of 8388 (91.4%) |
| G-5's lens through OCP | 2.8e-5 off (1.14e-5 of the operands) | 1e-10 off |
| revolved ellipsoid, rotate-scale, cut by the prism | 5e-5 to 9e-5 off | 3.5e-11 off |

The 54 new tests are in `tests/test_step_pcurves.py`; every test and cell that
passed at the base still passes (`compare.py` over the JUnit files and per-cell
results, kept outside the tree in `worktree/pcurves-run/`).

## What was done

- **Step 0** (d3b07b6): the base, `notes/step-pcurves-base.md`, with G-5's 24
  cells (all 1.14e-5 of the operands off).
- **Step 1** (7be61a9): the probe, `notes/pcurves-probe.md` and
  `notes/probes-2026-12/pcurve_*.py`. G-5's lens with no pcurves: OCP's volume
  −2.8e-5 off. With pcurves fitted from 200 samples: −1.0e-9, and all 32 of
  OCP's pcurves were the written ones. With coarse ones (9 to 40 samples) OCP
  rebuilt some by projection and stayed 2.8e-5 off. So OCP uses accurate written
  pcurves: the stop rule did not hold.
- **Steps 2–4** (aef9d7c, one commit). The writer's analytic and B-spline
  pcurves are one code path (`src/step_pcurve.rs`). Without the reader's change,
  the B-spline tests alone took 12 min 43 s, so no intermediate state met the
  suite's 15-minute bar; the per-commit gate ran once on the combined change.
  - **Writer** (`src/step.rs`, `src/step_pcurve.rs`): every edge used by two
    coedges is a `SURFACE_CURVE(.CURVE_3D.)` with one `PCURVE` per face, a
    `SEAM_CURVE` (forward use first), or an `INTERSECTION_CURVE` whose
    associated geometry is the two `PCURVE`s. Degenerate edges stay unwritten
    (OCP needed nothing else there). Exact pcurves come from the 3D curve on a
    plane, else from the kernel's pcurve under the affine map to the STEP
    surface's parameters; everything else is a cubic B-spline interpolated at
    the file's parameters (9 points, then midpoint refinement checked at 16
    sub-intervals per span, at most 1000 points, else a named error).
  - **Reader** (`tests/step_reader.py`, decision 5): it reads every `PCURVE`.
    For every edge on every face, each pcurve on that face's surface must be
    within U/2 of the 3D curve at the same parameter. That is stronger than the
    old point-on-surface bound wherever U/2 is smaller, and never replaces it.
    Where the surface on the pcurve is already within the old bound, the reader
    takes it as the proof; elsewhere it projects as before.
  - **Spec**: `spec/meshing-export.md` §6.4 gains "Pcurves", and its table
    changes for the `ELLIPSE` order and the numeric edge's associated geometry.
    The decision is in `notes/spec-decisions.md`, the new constants in
    `notes/tolerance-audit.md`.
- **Step 5** (7998a3b): the docs. `notes/remaining-work.md` covers:
  - 10a done;
  - the order after it: 10b G-8, 10c G-6 to ≥95%, R7, R8a with a fast/full test split, R8b;
  - decision 4's new wording.

  Also updated: the grid note's tables (from `report`), the coverage, state and
  step-validation notes, the backlog, and `AGENTS.md` (the `gh` extra and the
  PR rule).

## What was learned (the fixes the probe didn't predict)

- **OCP keeps a pcurve only if it is accurate and in range.** Three kinds were
  rebuilt by OCP until fixed:
  - **sphere meridians:** written at `v + 2π`. The 3D check passed, by periodicity. Now a line moves back by the closed curve's shift, and pcurves are checked to lie in the surface's parameter range.
  - **ellipses written minor-first:** OCP turns an `ELLIPSE` whose first semi-axis is the minor one by a quarter turn, frame and parameter. Its pcurves on an elliptic wall then disagreed. Now every ellipse, 3D and 2D, is written major-first, and the extrusion wall's u shifts with it.
  - **conic pcurves on a shifted range:** they now turn their semi-diameters by the shift.
- **OCP always builds its own pcurves on planes** (an exact projection) and at
  edges ending at a pole, where it adds its degenerate edge. The tests leave
  those out of the "OCP holds the written pcurves" comparison.
- **A numeric edge's pcurve can't be held to its 3D curve at F.** The fitted
  3D B-spline is itself up to F off the surface between its samples. On the
  overlap cells the sphere's pcurves still deviated 1.3e-9 to 4.3e-9 at 1000
  points in 28 cells. So the fit targets the surface at the B-spline's
  projection, at F, and then checks the gap to the 3D curve against U/2.
- **The fit's cost was its projections.** An elliptic wall's crossing tube took
  26 s to export, against 1.4 s at the base. Memoizing the reference per sample
  brought it to 4 s, and the grid group from 20 s to 27 s.
- **The reader found one more convention:** a closed curve starting a rounding
  below 2π. The writer now starts it at 0, and the reader also tries the sample
  parameters one period over.

## For the catalog

- **Pcurve form per surface** (`spec/meshing-export.md` §6.4, "Pcurves"):
  - `PLANE` (plane, line wall): the placement frame's coordinates. Exact `LINE`, `CIRCLE`, `ELLIPSE` and one-span B-spline, from the 3D curve.
  - Cylinder, cone, sphere, torus: the kernel's uv. Exact lines (rulings, rims, meridians, seams); plane sections that aren't iso-lines are fitted.
  - Arc wall as a cylinder: `(±u, |dir| v)`.
  - `SURFACE_OF_LINEAR_EXTRUSION`: `(u + o, |dir| v)`, with `o` a quarter turn for a minor-first ellipse profile.
  - Rational B-spline (ellipsoid, elliptic cone, elliptic torus): the form's `(s, t)`, continuous across the seam. Every pcurve is fitted.
  - Every numeric edge's pcurve is fitted.
- **Counts:** over the 15 test parts at scale 1 (9 analytic, 4 B-spline, the
  seamed torus, the lens), 188 exact and 124 fitted pcurves:
  - exact: plane 108, cylinder 12, cone 4, sphere 26, torus 16, extrusion 22;
  - fitted: plane 20 (numeric edges only), cylinder 4, cone 2, sphere 20, torus 8, extrusion 2, B-spline 68;
  - largest fit: 383 control points (the elliptic torus cut by a tilted plane).
- **Probe:** OCP uses written pcurves when they are accurate (G-5's lens:
  −2.8e-5 → −1.0e-9; 32 of 32 pcurves the written ones). It matches the two
  pcurves of an edge by geometry, not by their order.
- **G-5's cells:** `sphere:sphere`, `sphere:rv-arc-on` and `rv-arc-on:rv-arc-on`,
  × union, intersection, a-b, b-a, × overlap none and rotate (24). All were
  1.14e-5 of the operands off, and all now pass.
- **Before → after:**
  - clear overlaps 1929 → 1953 of 1956 (98.6% → 99.8%);
  - other placements 79.6%, unchanged;
  - all cells 7646 → 7670 of 8388 (91.2% → 91.4%);
  - pytest 3478 → 3532 passed.
- **Run times:**
  - pytest 10 min 50 s → 11 min 26 s;
  - `pytest -m grid` 12 min 2 s → 12 min 42 s;
  - grid runner 847 s at the base. After, one run took 1298 s while other tests shared the CPU; it is not a clean measurement.
- **Reader times**, before (projection only) → after (pcurves):

  | part | before | after |
  |---|---|---|
  | elliptic torus alone | 3.8 s | 1.1 s |
  | elliptic torus cut by the tilted plane (the backlog's 137 s case) | 128 s | 3.1 s |
  | elliptic cone cut (hyperbola) | 20 s | 0.5 s |
  | ellipsoid cut by the prism | 3.4 s | 0.9 s |

- **STEP writer changes:**
  - `SURFACE_CURVE` / `SEAM_CURVE` with `PCURVE`s, and `INTERSECTION_CURVE` naming `PCURVE`s.
  - one 2D `PARAMETRIC_REPRESENTATION_CONTEXT` per file.
  - 2D `LINE`, `CIRCLE`, `ELLIPSE` on `AXIS2_PLACEMENT_2D`, and `B_SPLINE_CURVE_WITH_KNOTS`.
  - every `ELLIPSE` major-first, including an elliptic wall's profile.
  - a closed curve's parameter starts in [0, 2π), snapped to 0 within rounding of 2π.
  - new named error: "…: its pcurve on the …: a pcurve of 1000 control points still deviates …", or "…is … off the 3D curve, over half the uncertainty".
- **Reader changes** (`tests/step_reader.py`):
  - parses `PCURVE`s and evaluates every STEP surface at (u, v);
  - `sample_edge_t` returns each sample's parameter, with closed conics starting in [0, 2π);
  - new checks: a pcurve within U/2 of its curve, per face and on numeric edges;
  - skips the projection where the pcurve already proves the bound.
- **`gh pr create`:** worked, through the wrapper, on the first try: https://github.com/jefwagner/jefscad/pull/30 (into `dev`; never merged by the run).
- **Kernel findings, in `backlog.md` ("From the STEP pcurves run"):**
  - a closed path of one full-turn segment, cut through its centre, fails the boolean (a one-arc torus: "open result"; a one-segment ellipse extrusion: "cut pcurve leaves its face uv domain");
  - `Node.faces()` fails on an extruded full circle;
  - fitted pcurves add export time on elliptic walls.
- **Not done:** the three-way vertex placement (the stretch goal) wasn't attempted.

## Next steps

10b (G-8's mesher causes), then 10c (G-6 to the ≥95% gate), R7, R8a, R8b
(`notes/remaining-work.md`). `test_gap4_cone_torus.py` could now run the reader
in every case, since the reader is fast.

## Scratch

`worktree/pcurves-run/` (the base and after JUnit files, the per-cell results,
`compare.py`, the probe's files) and `worktree/pcurves-base/` (a detached
checkout of the base, for the base's cargo count) were deleted at the close.
The run's own worktree, `worktree/agent-2026-12-18-step-pcurves`, stays for
review.
