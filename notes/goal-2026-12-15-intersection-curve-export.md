# Goal: jefscad's STEP export of numeric intersection edges, and an OCP read-back of the corpus

## Approval

Approved by jef, 2026-12-15, in a control session
(`dispatch/jefscad/goal-2026-12-15-intersection-curve-export.md`). Approval
covers this exact text.

**Base branch:** `dev` at or after `43e04bd` (PR #16, the OCP brief).
Work on `agent/2026-12-15-intersection-curve-export`, branched from `dev`,
and push it there. Never merge, and never push to `dev` or `main`. If
`tests/test_step_ocp.py` is missing, or `python -c "import OCP"` fails in
the project's venv, stop at once and report `blocked`: the base or the
container is wrong.

**Agent: Claude Code (jef's plan). No spend tracking:** `spend.py` doesn't
measure it and doesn't apply. Omit `--spend` from `notify-jef`. The
countable limits are:

- **Steps:** the Goal's steps, in order. Each ends green (the checks
  below) and committed.
- **At most 30 commits** on the branch.
- **Wall clock: 10 hours** from the first commit. When the time is up,
  finish the commit in hand and close.
- **Stall rule** (from `AGENTS.md`): two failed attempts at one
  sub-problem means record it in `notes/` and move on. If it blocks
  everything left, stop.
- If a usage-limit message appears, stop new work, commit, and close.

## Context

Read `AGENTS.md`, `notes/remaining-work.md` ("Beta release", gap 5 and
"Suggested order" item 2), `notes/unsupervised-2026-11-26-step-export.md`,
`notes/step-validation.md` and `notes/coverage/04-edges-pcurves.md` first.
Then read `spec/index.md` and the STEP part of `spec/meshing-export.md`
(or wherever `spec/index.md` puts STEP export) before touching the
exporter.

`Node.export_step` writes AP242 with the exact b-rep. Every edge type has
an exact STEP form except one: an edge whose 3D curve is a `NumericCurve`
(curved × curved intersections, marched), which is refused with a named
"numeric" error (`test_unrepresentable_entities_give_named_errors`,
Steinmetz). So most curved × curved booleans mesh but can't be written to
STEP, and STEP export is one of jefscad's three reasons to exist.

Until 2026-12-15 no CAD kernel had read a jefscad STEP file. The OCP brief
(PR #16) put OCP in the container (`cadquery-ocp-novtk`, dev group) and
added `tests/test_step_ocp.py`: a cuboid and a cylinder read back as valid
shapes with exact volumes. The 32-part corpus in `tests/test_step_export.py`
has only been checked by jefscad's own independent reader,
`tests/step_reader.py`. The STEP export run predicted what a real reader
might reject: the radius-0 `CONICAL_SURFACE` at a cone's apex,
`VERTEX_LOOP` pole caps, and void-shell orientation.

Control checked the target form on 2026-12-15, in a scratch venv with the
same OCP: two crossing cylinders fused in OCP and written to STEP give
`SURFACE_CURVE` edges (a B-spline 3D curve plus a B-spline pcurve on each
surface). Rewritten as `INTERSECTION_CURVE('',#bspline,(#surface1,#surface2),.CURVE_3D.)`,
naming the two surfaces directly with no pcurves, OCP reads the file into
a valid solid whose volume agrees to about 1.4e-6 relative (OCP rebuilds
the pcurves by projection).

Baseline at `43e04bd`: `cargo test` 242 passed / 2 ignored; `pytest` 2556
passed, 32 skipped, 22 xfailed, 1 xpassed (~5 min).

## Decisions made in control (jef, 2026-12-15; don't reopen)

1. **Scope is the beta's order item 2 (gap 5):** an OCP read-back of the
   existing STEP corpus, with fixes to the exporter for what it finds, and
   the export of numeric intersection edges. The geometry grid, CI, STEP
   import, NURBS surfaces, extrusion × quadric (gap 1) and everything
   later are out.
2. **The kernel never stores an approximate curve.** A `NumericCurve`
   stays what it is: an intersection of two exact surfaces. The B-spline
   exists only in the STEP file, fitted at export time.
3. **The STEP form:** each edge whose 3D curve is a `NumericCurve` is
   written as `INTERSECTION_CURVE` with master representation
   `.CURVE_3D.`: its `curve_3d` is a non-rational B-spline
   (`B_SPLINE_CURVE_WITH_KNOTS`) fitted to the exact curve, and its
   `associated_geometry` is the two surfaces it lies on, as surfaces (not
   pcurves). Writing pcurves as well is allowed only if OCP or
   `step_reader.py` needs them, and the summary must say why.
4. **The fit tolerance is stated and checked, never silently loosened.**
   The fitted curve must stay within the length uncertainty the file
   declares (`UNCERTAINTY_MEASURE_WITH_UNIT`) of the exact curve, and of
   both surfaces, checked by dense sampling at export time (an export that
   can't meet it is a named error, not a looser fit). If that uncertainty
   is too tight to fit with a reasonable number of control points (more
   than about 1000 per edge on any corpus part), stop that sub-problem,
   record the numbers in `notes/`, and propose a value in the summary for
   jef to decide; don't change the declared uncertainty yourself. Record
   the fitting method and tolerance rule in `notes/spec-decisions.md` and
   the spec, in the same commit as the code.
5. **What stays a named error:** an edge the fit can't follow within
   tolerance (for example a curve through a singular point, such as the
   truncated Steinmetz crossing), with a message naming the edge and why.
   No edge is written approximately without `INTERSECTION_CURVE` and the
   two surfaces.
6. **Oracles.** A volume oracle must not be jefscad's own `volume()`, which
   measures a mesh. Use, in this order of preference: a closed form; the
   same CSG built in OCP (`BRepPrimAPI`, `BRepAlgoAPI`) with OCP's volume;
   the corpus's existing expected values. Record which oracle each test
   uses.
7. **`tests/` is the contract.** Changes allowed to existing files in
   `tests/`:
   - `test_unrepresentable_entities_give_named_errors`: the Steinmetz
     (numeric) case stops expecting an error, because numeric curves now
     export; it moves to a new test that exports it and reads it back.
     The test's other cases don't change. If the truncated Steinmetz stays
     a named error under decision 5, it may stay in that test with a
     narrowed message;
   - `tests/step_reader.py` may learn `INTERSECTION_CURVE` and
     `B_SPLINE_CURVE_WITH_KNOTS` (and any entity the exporter newly
     writes), with checks at least as strict as for other curves (edge
     samples on both surfaces within the declared uncertainty). No
     existing check is weakened;
   - removing a `strict=True` xfail mark from a test that now passes;
     updating the `reason` of an xfail or skip that still applies for a
     narrower cause.

   New tests and new test files are allowed. Don't change any other
   assertion, tolerance, input or oracle in an existing test.

## Goal

### Step 1: the OCP read-back of the corpus

Add an OCP check over the whole `tests/test_step_export.py` corpus (all 32
parts, three scales), in `tests/test_step_ocp.py` or a new file, with
`pytest.importorskip("OCP")`: each file read by `STEPControl_Reader`, the
shape valid (`BRepCheck_Analyzer`), one solid (or the part's expected
count), and the volume within 1e-6 relative of an oracle (decision 6).
Record in the commit message and the summary which parts OCP rejects or
mis-reads, and why.

**Green for step 1:** a part OCP rejects is a `strict=True` xfail in the
new test, with OCP's message as the reason, until step 2 fixes it. Every
other check below holds.

### Step 2: fix what OCP found

Fix the exporter for each finding of step 1 (expected: the cone apex, pole
caps, void shells; there may be others), one commit per cause, each with
its xfail removed. The fix is in the exporter, not in the parts. If a
finding is a defect in OCP rather than in jefscad's file (check the
entity against ISO 10303-42 / AP242, and against what OCP itself writes
for the same shape), record the evidence and leave the xfail with that
reason. `tests/step_reader.py` must still accept every file.

### Step 3: export numeric intersection edges

Implement decisions 3–5. Then add a test, read by both `step_reader.py`
and OCP, over at least these curved × curved parts, at three scales: two
crossing cylinders of different radii (union, difference), a sphere minus
a crossing cylinder, a cone minus a crossing cylinder, the Steinmetz
bicylinder, and a sphere–sphere lens if its curve is numeric. Each: the
file validates in `step_reader.py`, OCP reads one valid solid, its volume
within 1e-6 relative of the OCP-built oracle (decision 6), and every
`INTERSECTION_CURVE`'s B-spline within the declared uncertainty of both
surfaces at dense samples. The volume bar here is 1e-5, not 1e-6: OCP
rebuilds the pcurves by projection, and in control's check that alone moved
the volume by about 1.4e-6. Record the actual errors; if they are far below
1e-5, say so. Update
`test_unrepresentable_entities_give_named_errors` under decision 7.

### Step 4: the docs

- `notes/remaining-work.md`: gap 5 and order item 2 to Completed with
  their evidence; the next item is order item 3 (the geometry grid).
- `notes/coverage/` (STEP and edge tables): numeric edges now export.
- `backlog.md`: OCP findings not fixed, with their evidence.
- `AGENTS.md` Status: the new test counts and the next step.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test` | all pass (at least 242, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --features extension-module`, then `pytest` | 0 failed; xfailed no higher than 22 plus any strict OCP-defect xfails recorded under step 2; skipped no higher than 32 |
| the corpus through OCP | every part at every scale: valid, expected solid count, volume within 1e-6 relative of its oracle; or a recorded OCP defect |
| numeric-edge parts (step 3) | validate in `step_reader.py`; OCP reads one valid solid; volume within 1e-5 relative of the OCP-built oracle; B-splines within the declared uncertainty |
| `git diff 43e04bd -- tests/` | existing files change only by decision 7's kinds of change |
| spec | the STEP section states the `INTERSECTION_CURVE` form, the fit method and the tolerance rule; `notes/spec-decisions.md` records them |

If step 3 isn't finished, the run is `partial`: steps 1, 2 and 4 are
still required; the numeric edges stay a named error, and the summary
says how far the fit got and what stopped it.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-intersection-curve-export.md` with a "For the
  catalog" section, then `close-chunk` (its changelog entry names this
  goal), then `notify-jef`.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml` or `pyproject.toml`'s
  runtime dependencies,** and change `spec/` only as decision 4 says, with
  the code that needs it.
- **Out of scope:** STEP import; NURBS surfaces; new surface kinds;
  extrusion × quadric; the geometry grid; CI; the runtime-dependency
  cleanup (R8a); the tangency and degeneracy xfails; `Mesh` export; Tier 3
  surfaces.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
cp ~/tools/control/dispatch/jefscad/goal-2026-12-15-intersection-curve-export.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review
`agent/2026-12-15-intersection-curve-export` in `~/src/jefscad` and merge
it into `dev` by PR.
