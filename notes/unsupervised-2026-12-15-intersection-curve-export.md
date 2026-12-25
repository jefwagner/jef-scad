# Unsupervised run 2026-12-15 — STEP `INTERSECTION_CURVE` export and the OCP corpus read-back

Branch `agent/2026-12-15-intersection-curve-export`, from `dev` at `1aaa72c` (after
`43e04bd`, PR #16). Goal: `notes/goal-2026-12-15-intersection-curve-export.md` (approved by
jef, 2026-12-15). Agent: Claude Code; no spend tracking (the goal's countable limits apply).
Status: **done**: all four steps, with one deviation from the definition of done (one extra
skip, below).

## What was done

1. **The OCP read-back of the corpus** (`tests/test_step_ocp_corpus.py`). All 32 parts of
   `tests/test_step_export.py`, at scales 1, 1e-3 and 1e3, read by OCP's
   `STEPControl_Reader`: valid (`BRepCheck_Analyzer`), the expected solid count, and the
   volume within 1e-6 relative of a closed form for every part. Glyph and Bézier parts use
   height × outline area, with the area by Green's theorem over the outline's own segments
   in the test (exact Gauss quadrature), not `Path2D.area`.
2. **Fixes for what OCP found:** none were needed (below).
3. **Numeric intersection edges export** as `INTERSECTION_CURVE(.CURVE_3D.)` with a cubic
   B-spline fitted at export time and the two faces' surfaces (`src/curvefit.rs`,
   `src/step.rs`; spec `meshing-export.md` §6.4 "Numeric intersection edges";
   `notes/spec-decisions.md`). `tests/step_reader.py` learned `INTERSECTION_CURVE`, with
   checks stricter than for other curves. `tests/test_step_intersection_curves.py` covers six
   parts at three scales.
4. **Docs:** `notes/remaining-work.md` (gap 5 and order item 2 completed; next is order
   item 3), `notes/coverage/` (a STEP table in `04-edges-pcurves.md`, a pointer in `03`),
   `backlog.md`, `AGENTS.md` Status, `changelog.md`.

Commits: `9497f79` (step 1), `1ec0084` (step 3, with spec), `cc3adf4` (step 4), then this
summary and the close-out. 4 commits of the 30 allowed. Wall clock: about 40 minutes from
the first commit (02:27 UTC) of the 10 hours.

## Step 1: what OCP found

**Nothing to fix.** All 96 reads (32 parts × 3 scales) are valid, with the expected solid
count (1, or 2 for `two-solids`). The worst volume error against the closed forms is
3.4e-15 relative (sphere-minus-box). OCP's default `VolumeProperties` is exact here,
because those faces are bounded by iso-lines. The run's three predicted rejections don't
occur in OCP 8.0.1: the radius-0 `CONICAL_SURFACE` at a cone's apex, the `VERTEX_LOOP`
pole caps, and the void-shell orientation (`solid-with-a-void` reads as 63 exactly).

`STEPControl_Reader` heals shapes on transfer, and this OCP build can't turn that off:
`GetShapeProcessFlags` returns an unbound `std::bitset`. So I looked for traces of
healing at scale 1 instead. The load and transfer check lists have no fails or
warnings, OCP's face count equals the kernel's for every part, and the largest shape
tolerance is OCP's own floor, 1e-7. Nothing points to a repair.

**Step 2 therefore has no commit:** no xfail was added in step 1, and there was nothing
to remove.

## Step 3: numeric edges

**The form** is decisions 3–5 as written: `INTERSECTION_CURVE('',#bspline,(#s1,#s2),.CURVE_3D.)`.
The two surfaces are those of the faces on either side of the edge, with no pcurves.
OCP and `step_reader.py` read the files without them. `EDGE_CURVE` runs from the edge's
start vertex to its end vertex with `same_sense .T.`.

**The fit** (`src/curvefit.rs`) is a cubic B-spline interpolating points of the exact
curve. Chord-length parameters, knots by averaging, solved as a banded system.
- It starts from 9 points. Every span that misses gets the exact point at its middle
  parameter, and the system is solved again.
- Check rule: at 15 samples inside every span, within U/2 of both surfaces and of the
  exact curve. U is the declared uncertainty, 1e-9 of the diagonal. The distance to the
  curve is how far the marcher's Newton correction moves the sample.
- Named errors: more than 1000 control points, a sample that can't be projected, and a
  vertex farther than 1e-6 of the diagonal from the curve.
- Control points needed per edge: 36 to 153 (crossing cylinders 147 and 153, cone 152,
  Steinmetz 100, sphere 36 and 68). The same at every scale, as it should be: everything
  is relative.
- Rejected: Hermite cubics with the tangent `n_a × n_b`, because it vanishes at the
  Steinmetz singular points.

**One choice not spelled out in the goal: where the B-spline ends.** Kernel vertices are
placed to the kernel's snap tolerance, not the file's. In sphere-minus-crossing-cylinder
the vertex where the cut meets the sphere's seam is exactly on the sphere and the seam
plane, but 3.2e-9 off the cylinder. The file's U there is 2.9e-9, so half of it is
1.5e-9. Pinning the B-spline to that vertex would put the curve 3.2e-9 off the cylinder.
So the B-spline ends at the vertex's projection onto the exact curve. The vertex may be up
to 1e-6 of the diagonal away (the kernel's snap) before the export is a named error. The
fitted curve itself always meets U/2; the vertex error is the kernel's and affects exact
edges just the same. See `backlog.md`.

**Results** (`tests/test_step_intersection_curves.py`, 3 scales each, identical per scale):

| Part | vs OCP-built (bar 1e-5) | vs closed form |
|---|---|---|
| crossing-cylinders-union | 2.8e-6 | 4.8e-11 (elliptic integral) |
| crossing-cylinders-difference | 4.0e-6 | 5.8e-11 |
| sphere-minus-crossing-cylinder | 1.2e-7 | — |
| cone-minus-crossing-cylinder | 2.4e-7 | — |
| steinmetz | 1.0e-9 | 2.4e-11 (16/3) |
| steinmetz-truncated | ≈1e-10 | — (3e-10 vs the 10-digit value in `test_scale_curved`) |

Volumes are OCP's, integrated adaptively (`VolumeProperties` with eps 1e-10). OCP's
default integration adds up to about 2e-7.
- **The errors are far below 1e-5 where there is a closed form.** The 2.8e-6 and 4.0e-6
  against the OCP-built oracle come from OCP's *own* boolean: it is 2.8e-6 and 4.2e-6
  off the closed form, while jefscad's file read back is 5e-11 off.
- **The sphere and cone parts** sit at 1e-7. The sphere–sphere lens, all exact geometry,
  shows 5.7e-7 against 5π/12. So this is OCP projecting pcurves on sphere faces whose
  boundaries aren't iso-lines (control saw the same effect), not the fit.
- **The sphere–sphere lens** has an exact circle, so nothing is numeric. A test pins that
  it has no `INTERSECTION_CURVE` and reads back valid.
- **The truncated Steinmetz** (decision 5's example) exports fine. Its curves end at the
  singular points, which the interpolating fit follows without tangents.

**Reader** (`tests/step_reader.py`, additions only). An `INTERSECTION_CURVE` evaluates as its
`curve_3d`. Each one needs:
- master representation `.CURVE_3D.`;
- two distinct associated surfaces, the very ones of the two faces using the edge;
- a well-formed knot vector;
- the B-spline within U of both surfaces at 16 points per knot span. That is stricter
  than the generic 1e-6 relative edge checks.

Three tests show it rejects a control point moved by 1e-6, a wrong surface, and a
`.PCURVE_S1.` master.

## Deviation from the definition of done: 33 skipped, not ≤ 32

Decision 7 moves the Steinmetz case out of `test_unrepresentable_entities_give_named_errors`.
The truncated Steinmetz, the only other candidate, exports now. So `ERRORS` is empty, and
pytest reports the empty parameter set as one skip.

I found no other real case to put there. Every near-tangent probe failed inside the kernel
before export: cylinders r=1 against r=1−1e-3…1e-6, offset Steinmetz, and a sphere with a
nearly tangent cylinder. No model the kernel can build was found that the fit can't
follow. I didn't invent a case. The fit's named errors (too many points, vertex off the
curve) are tested in Rust instead.

**For jef:** either accept the 33rd skip, delete the now-empty test, or add a named-error
case if one turns up.

**Resolved after the run:** jef chose to delete the empty test (55a48e4); the suite is
back to 32 skipped.

## Test results (final tree)

- `cargo test`: 247 passed / 2 ignored (242 + 5 new in `curvefit::tests`).
- `cargo clippy --all-targets -- -D warnings`: clean. `cargo fmt --check`: clean.
- `pytest`: 2677 passed, 33 skipped, 22 xfailed, 1 xpassed in 5:50 (baseline 2556 / 32 / 22 / 1). The xfail list is unchanged.
  New: 98 corpus reads plus 2 oracle tests in `test_step_ocp_corpus.py`, and 24 in
  `test_step_intersection_curves.py`. Removed: 1 (the Steinmetz named-error case).
- `git diff 43e04bd -- tests/`: `step_reader.py` additions only; `test_step_export.py`
  only the `ERRORS` entry removed (decision 7); two new files.

## What was learned

- OCP 8.0.1 accepts jefscad's conventions as they are: a radius-0 cone at the apex,
  `VERTEX_LOOP` caps, inside-out void shells under `ORIENTED_CLOSED_SHELL(.F.)`.
- **Interpolation needs no tangents.** That matters because the SSI tangent vanishes at
  singular points where numeric edges end. About 150 control points reach 5e-10 on a
  unit-sized part.
- **Kernel vertices are the weak link for a tight STEP uncertainty**, not the curves:
  vertices are snapped at 1e-6 of the scene, while the file declares 1e-9.
- **OCP's own booleans are less accurate than jefscad's exported geometry** on crossing
  cylinders (2.8e-6 against 5e-11). The OCP-built oracle, preferred by decision 6 over
  the corpus values, is the noisier side for curved × curved parts.

## Current state and next steps

- Gap 5 and order item 2 are done. Next is order item 3, the geometry grid (R5, R4), which
  can use `tests/test_step_ocp_corpus.py`'s `read_ocp` and outline-area oracles.
- For jef's decision: the 33rd skip (above), and whether the declared uncertainty should
  match the kernel's vertex accuracy (`backlog.md`).
- Kernel bugs found on the way: `backlog.md`, "From the intersection-curve export run".

Spend: not tracked (Claude Code on jef's plan; the goal's countable limits apply: 4 commits,
under an hour).

## For the catalog

- **jefscad's STEP export is now complete for every edge the kernel makes:** numeric
  (curved × curved) edges are `INTERSECTION_CURVE(.CURVE_3D.)` with an export-time cubic
  B-spline fitted within half the declared uncertainty, and the kernel stores no
  approximation.
- **OCP 8.0.1 reads all 32 STEP corpus parts at three scales with exact volumes.** The
  feared rejections (cone apex, pole `VERTEX_LOOP`s, void shells) were not problems.
- **Technique:** to fit a curve that has singular points, interpolate exact points
  (chord-length parameters, Piegl–Tiller knot averaging) and refine the spans that fail a
  dense check. Don't use Hermite with the SSI tangent.
- **Oracle lesson:** OCP's own boolean of crossing cylinders is off its closed form by
  about 3e-6. Prefer closed forms (elliptic integrals by periodic midpoint quadrature) to
  OCP-built CSG when one exists.
- **OCP API gap:** this build doesn't bind `GetShapeProcessFlags` (`std::bitset`), so read
  healing can't be switched off from Python.
- **The wiki:** I didn't consult `~/wiki` pages for this run; the spec and code were enough.
