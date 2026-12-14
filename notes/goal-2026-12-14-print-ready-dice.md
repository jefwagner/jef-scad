# Goal: jefscad's print-ready dice (mesh quality, the real d4)

## Approval

Approved by jef, 2026-12-14, in a control session
(`dispatch/jefscad/goal-2026-12-14-print-ready-dice.md`). Approval
covers this exact text.

**Base branch:** `dev` at or after `7ea2ed7` (PR #12, the multi-digit
labels run). Work on `agent/2026-12-14-print-ready-dice`, branched from
`dev`, and push it there. Never merge, and never push to `dev` or
`main`. If `notes/dice-2026-12-multi-digit.md` or `src/section2d.rs` is
missing, stop at once and report `blocked`: the base is wrong.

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

Read `AGENTS.md`, `notes/remaining-work.md` (its "Suggested order" and
"Dice MVP"), `notes/dice-2026-12-multi-digit.md`, `notes/state-2026-12.md`
§2, `notes/mesh-refinement-plan.md` and `notes/mesh-triangulation-slivers.md`
first. Then read `spec/index.md` and `spec/meshing-export.md` before
touching the mesher or `src/refine.rs`.

jefscad's minimum viable product is a 3D-printable D&D die with labels
engraved on its faces. After the multi-digit run, all 28 runs of the dice probe
(`notes/probes-2026-12/dice_probe.py`, mode `one`) engrave into closed,
manifold single solids with the expected volume. But the caps mesh with
slivers: the smallest triangle angle is 0.000–0.016° with the default mesh
and 0.104–1.613° with `mesh(delaunay=True)` (the note's table says
degrees; the Delaunay column can't be radians, since no triangle's minimum
angle exceeds π/3). `Mesh.refine` (R0–R6 of the refinement plan, complete)
has never been tried on a die.

Slivers matter for printing even in a watertight mesh: a slicer follows
each tiny edge across a sliver, so too many of them mean too many G-code
moves, and prints sometimes fail. That is why this run has a hard floor
and a quality target, not only a validity check.

Baseline at `7ea2ed7`: `cargo test` 231 passed / 2 ignored; `pytest`
2491 passed, 38 skipped, 22 xfailed, 1 xpassed (~5 min).

## Decisions made in control (jef, 2026-12-14; don't reopen)

1. **Scope is roadmap order item 1 ("mesh quality for printing") plus a
   real d4.** The rotated or mirrored coincident unions (item 2) and
   everything later are out.
2. **Two tiers for mesh quality.**
   - **Hard floor (required):** every triangle of every refined die in
     the probe has a minimum angle **> π/180 rad**. The die must still be
     closed, manifold, a single solid, and within the volume error the
     probe records today.
   - **Quality target (stretch):** minimum angle **≥ π/9 rad**, except in
     triangles incident to an input vertex (a glyph outline or face
     corner) whose own angle is below π/9. No refinement can beat a sharp
     input corner. If refinement doesn't finish within its insertion
     budget at π/9, try **π/10** and record which target each die reached.
     Ruppert's planar bound (~0.361 rad, √2 radius-edge) covers π/9 away
     from small input angles, so failure there is a finding worth
     recording, not just a tuning problem.
3. **Radians everywhere.** jef expects every angle passed into a function
   to be in radians, and mixing units is where errors come from.
   - `RefineOptions::min_angle_deg` (Rust) and `Mesh.refine(min_angle_deg=...)`
     (Python) become `min_angle`, in radians. Do the same for any angle
     that `Mesh.quality()` or the refine and legalize stats report, so they
     report radians (rename keys that say `deg`).
   - Audit every other public function, Rust and Python, that takes an
     angle as input. Convert any that take degrees to radians. List each
     one found (converted or already radians) in the run summary.
   - The probe, the notes and the tests report angles in radians. Where a
     reader would benefit, a degree value may follow in parentheses, but
     never as an input.
   - Before measuring anything, check the quality metric against a
     triangle with known angles (for example 3-4-5), and say in the
     summary which unit it used before.
4. **`mesh()` doesn't refine by default.** Its behaviour and defaults
   are unchanged. The dice workflow (`jefscad.dice`,
   `examples/dice-polytope.py`) and the probe opt in to refinement.
5. **Record times, no cap.** Record the wall time of the boolean, the
   mesh and the refinement for each die in the probe. No time limit is a
   pass/fail criterion.
6. **The d4 is a real d4.** Each of the four vertices carries a number.
   On each face, three glyphs sit near that face's three vertices, each
   with its top toward its vertex. So the three faces meeting at a vertex
   show that vertex's number, and the number at the top is the roll. This
   is layout in `jefscad.dice` (an API that takes per-vertex labels), not
   a kernel change. The existing one-label-per-face API keeps working.
7. **`tests/` is the contract.** The only changes allowed to existing
   files in `tests/` are these:
   - removing a `strict=True` xfail mark from a test that now passes;
   - updating the `reason` of an xfail that still fails for a narrower
     cause;
   - decision 3's rename: an angle argument or key renamed to its radian
     form, with a value that is exactly equivalent (`25.0` degrees →
     `math.radians(25.0)` or `5 * math.pi / 36`). Nothing else on such a
     line may change.

   New tests and new test files are allowed. Don't change any other
   assertion, tolerance, input or oracle in an existing test.
8. **Fix the mesher, not the caller.** Refinement must reach the floor
   because the mesh is good. It must not get there because labels are
   shrunk, spaced, simplified or dropped, or because slivers are filtered
   out of the measurement.

## Goal

### Step 1: mesh quality (the floor required, the target stretch)

1. **Units first** (decision 3): the quality-metric check against a known
   triangle, then the radian rename and the angle audit. Commit these
   before changing any behaviour.
2. **Measure.** Extend the dice probe to refine each die (opt-in,
   decision 4) and to report, per run, the minimum angle (radians) for
   the default mesh, `delaunay=True` and refined; the triangle count
   before and after; the volume error; closed, manifold, solids; and the
   times (decision 5). Record a first refined table before fixing
   anything.
3. **Reach the floor.** Fix whatever stops refinement from getting every
   triangle above π/180 rad on all 28 runs (and the new d4 runs once
   step 2 lands). Work in `src/refine.rs` or the mesher. If a fix needs a
   spec decision, record it in `notes/spec-decisions.md`; any spec edit
   goes in the same commit as the code that needs it.
4. **Aim for the target.** Try for π/9 per decision 2, falling back to π/10.
   Bounded by the stall rule; reaching the floor and not the target is
   an acceptable outcome when the notes say where and why it stopped.
5. **Pin it.** Add acceptance tests: every die in the standard set, refined,
   has a minimum angle > π/180 rad and stays closed, manifold and single.
   For each die that reaches π/9 (or π/10), add a test that pins the
   target it reached, measured as decision 2 defines it.

### Step 2: the real d4

Add per-vertex labelling to `jefscad.dice` (decision 6) and use it in
`examples/dice-polytope.py`. Tests:

- a regular and an oblique d4, labels 1–4, auto and small size: each
  engraves into a closed, manifold single solid with the expected
  volume, and each face carries three glyphs;
- the orientation: each glyph's top points to its vertex, and the three
  glyphs around a vertex are the same number;
- refined, each meets step 1's floor.

Add the d4 runs to the probe as a row each.

### Step 3: the docs

- `notes/dice-2026-12-print-ready.md`: the probe's full table (radians),
  compared with `notes/dice-2026-12-multi-digit.md`, with the target
  each die reached and the times.
- `notes/mesh-refinement-plan.md`: what changed and what the dice
  showed.
- `notes/remaining-work.md`: move what landed to Completed with its
  evidence; if the target wasn't reached everywhere, say where it
  stands. Update the order so the next item is the rotated or mirrored
  coincident unions.
- `AGENTS.md` Status: the new test counts and the next step.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test` | all pass (at least 231, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --features extension-module`, then `pytest` | 0 failed; xfailed no higher than 22 |
| `git diff 7ea2ed7 -- tests/` | existing files change only by decision 7's three kinds of change |
| `rg -n 'deg' src/ python/` | no public angle input in degrees left; any remaining match justified in the summary |
| refined probe, all dice (28 + the new d4 runs) | min angle > π/180 rad; closed, manifold, 1 solid; volume error no worse than today's |
| new tests | the floor on the standard set; the target pinned where reached; the d4 layout and orientation |
| `notes/dice-2026-12-print-ready.md` | the table in radians, the targets reached, the times |

If the floor isn't reached on every die, the run is `partial`: it names
the dice that miss it, their minimum angle and the cause, in `notes/`
and the summary. Step 2 and step 3 are still required. If step 2 stalls,
the run is `partial` too, with the same record.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-print-ready-dice.md` with a "For the
  catalog" section and the angle-audit list, then `close-chunk` (its
  changelog entry names this goal), then `notify-jef`.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml` or `spec/`,** except for
  a spec edit under step 1.3.
- **Out of scope:** changing `mesh()`'s defaults; mirrored or rotated
  coincident unions; the non-manifold-edge policy; tangency and
  degeneracy xfails; extrusion × quadric; NURBS; STEP; text shaping;
  anisotropic size fields; docs beyond step 3; LICENSE/README.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
cp ~/tools/control/dispatch/jefscad/goal-2026-12-14-print-ready-dice.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review
`agent/2026-12-14-print-ready-dice` in `~/src/jefscad` and merge it
into `dev` by PR.
