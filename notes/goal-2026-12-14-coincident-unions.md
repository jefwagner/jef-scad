# Goal: jefscad's coincident unions in a rotated or mirrored frame

## Approval

Approved by jef, 2026-12-14, in a control session
(`dispatch/jefscad/goal-2026-12-14-coincident-unions.md`). Approval
covers this exact text.

**Base branch:** `dev` at or after `0fa7682` (PR #13, the print-ready
dice run). Work on `agent/2026-12-14-coincident-unions`, branched from
`dev`, and push it there. Never merge, and never push to `dev` or
`main`. If `notes/dice-2026-12-print-ready.md` or
`tests/test_dice_refined.py` is missing, stop at once and report
`blocked`: the base is wrong.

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

Read `AGENTS.md`, `notes/remaining-work.md` (its "Suggested order", item
1), `backlog.md` (the two coincident-union bugs and the two test gaps),
`notes/state-2026-12.md` §1d and its oracle probe
(`notes/probes-2026-12/oracle_probe.py`) first. Then read `spec/index.md`
and `spec/boolean-ops.md` (coincident faces, transforms) before touching
the kernel.

jefscad's booleans handle coincident faces by rule: aligned or
anti-aligned outward normals, decided before classification. That works
in the authoring frame. Two kinds of union of boxes that share coplanar
faces fail once the boxes are transformed before the union:

1. **Mirrored primitives.** `js.union(js.cuboid(2, 1, 1).scale(-1, 1, 1),
   js.cuboid(1, 2, 1).scale(-1, 1, 1)).mesh()` fails: "open result: edge
   2 has 1 coedges". Mirroring the union afterwards works, and so does one
   mirrored box. In `tests/test_boolean_transform.py` this is `lshape` and
   `three-boxes` under `mirror-x` and `mirror-rotate` (4 skips).
2. **A rotated frame.** `lshape` under `rotate-oblique` (axis (1, 2, 3),
   0.9 rad): "face loop 0 has a zero-length edge"; `three-boxes` under
   `rotate-translate`: "open result: edge 11 has 1 coedges" (2 skips).
   This is next to the dice path: dice engrave on oblique faces.

All six show up as skips, not failures, because the transform test's
`_oracle` (the part built in place) catches `BaseException`. Of that
test's 22 oracle skips at the time of the state evaluation, 4
(`sphere-minus-box`, the mesher panic) were fixed on 2026-12-13, 12 are
by design (non-uniform scale of `box-inside-a-ball` and
`revolve-with-a-cut`, 4 each; `rotate-then-scale-x` of the cuboid parts,
"sheared cuboid transform", 4), and these 6 are bugs.

Separately, `tests/test_boolean_errors.py`'s
`test_open_result_names_edge_location_and_faces` is skipped: its input (a
sphere minus a cylinder tangent to the equator) now succeeds, so the
"open result" message format is untested.

Baseline at `0fa7682`: `cargo test` 236 passed / 2 ignored; `pytest`
2536 passed, 38 skipped, 22 xfailed, 1 xpassed (~5 min).

## Decisions made in control (jef, 2026-12-14; don't reopen)

1. **Scope is roadmap order item 1: both bugs**, the rotated frame first
   (next to the dice), then the mirrored primitives. A non-manifold-edge
   policy, tangency and degeneracy, extrusion × quadric, the small d100s'
   π/9 target and everything later are out.
2. **Fix the kernel, not the inputs.** The parts and maps in the
   transform test stay as they are. A fix must not snap, round or
   re-orthogonalize the user's transform, or rebuild the part in another
   frame and transform it back, to dodge the bug. Tolerances stay
   relative to local feature size, as the spec says. If the fix needs a
   spec decision, record it in `notes/spec-decisions.md`; any spec edit
   goes in the same commit as the code that needs it.
3. **The oracle stops swallowing bugs.** `_oracle` in
   `tests/test_boolean_transform.py` may be narrowed so that it skips only
   on the by-design cases: the 12 listed in Context, each recognised by
   its exception type and message, not by catching broadly. Any other
   exception, a `PanicException` included, fails the test. Nothing else
   in that file changes. Do this first (step 1), so the six bugs become
   visible failures before they are fixed. If a by-design case raises
   something the narrowed oracle doesn't expect, stop and record it, don't
   widen the catch.
4. **`test_boolean_errors` gets an input that fails by design.** Replace
   the skipped test's input with one that is unsupported by design, not by
   bug, so it won't go stale when a bug is fixed, and that still produces
   the "open result" message the test checks. If no by-design input
   produces "open result", leave the Python test skipped with a narrowed
   `reason` that says so, and test the message format in a Rust unit test
   on the error itself instead. Record which in the summary.
5. **The stale spec section is fixed.** `spec/python-api.md` around line
   313 shows `Mesh.refine(min_angle_deg=25.0)`; the code takes
   `min_angle` in radians since 2026-12-14, and the same section lacks
   `split_brep_edges` and `Mesh.quality(sharp_corner=)`. Edit only that
   section, to match the code as it is. No behaviour change.
6. **`tests/` is the contract.** The only changes allowed to existing
   files in `tests/` are these:
   - removing a `strict=True` xfail mark from a test that now passes;
   - updating the `reason` of an xfail or skip that still applies for a
     narrower cause;
   - decision 3's change to `_oracle`, and nothing else in that file;
   - decision 4's change to `test_open_result_names_edge_location_and_faces`:
     its input, and its skip mark (removed, or kept with a narrowed
     reason). Its assertions don't change;
   - only if the run ends `partial`: a `strict=True` xfail on exactly
     those of the six transform-test cases still failing, with a reason
     naming the bug.

   New tests and new test files are allowed. Don't change any other
   assertion, tolerance, input or oracle in an existing test.

## Goal

### Step 1: make the bugs visible

1. Narrow `_oracle` (decision 3). Run `tests/test_boolean_transform.py`
   and record, in the commit message and the summary: how many oracle
   skips remain (expect 12, plus the `select-closest` and named-error
   skips, which are unchanged) and which cases now fail (expect the 6
   listed in Context). If the numbers differ, record which cases and why
   before going on.
2. Add the two minimal cases as new tests, strict xfails until fixed:
   the mirrored union in Context, and a minimal rotated-frame union
   reduced from `lshape` under `rotate-oblique`. Reduce `three-boxes`
   under `rotate-translate` too if its cause turns out to be different.

**Green, until steps 2 and 3 land:** the six transform-test cases in
Context are the only failures allowed, and every commit's message lists
which of them still fail. Every other check below holds at every commit.

### Step 2: the rotated frame

Find and fix why a union of boxes sharing coplanar faces, built in a
rotated frame, leaves a zero-length edge or an open result. Done when
`lshape` under `rotate-oblique` and `three-boxes` under
`rotate-translate` pass in the transform test against their in-place
oracle, and the minimal case's xfail mark is removed. Re-run the dice
probe (`notes/probes-2026-12/dice_probe.py one`, all 32 runs, refined as
in `notes/dice-2026-12-print-ready.md`): every run must still be closed,
manifold, one solid, within its recorded volume error, above π/180 rad,
and at the same target (π/9 or floor) as before.

### Step 3: the mirrored primitives

Find and fix why a union of mirrored boxes sharing faces fails. A mirror
reverses orientation: check that every place that decides aligned vs
anti-aligned normals, loop direction or face sense accounts for a
transform with a negative determinant. Done when `lshape` and
`three-boxes` under `mirror-x` and `mirror-rotate` pass, and the minimal
case's xfail mark is removed. Add tests for a mirrored union in which the
two boxes share a face anti-aligned, and for a mirror combined with an
oblique rotation, if those aren't already covered. Re-run the dice probe
as in step 2.

### Step 4: `test_boolean_errors` and the spec

1. Decision 4: the by-design input, or the Rust unit test and the
   narrowed reason.
2. Decision 5: the `spec/python-api.md` section.

### Step 5: the docs

- `notes/remaining-work.md`: move what landed to Completed with its
  evidence; the next item is the non-manifold-edge policy.
- `backlog.md`: close the two bugs and the two test gaps that landed,
  and the stale spec line, each with its commit.
- `notes/state-2026-12.md` is history: don't edit it; cite it.
- `AGENTS.md` Status: the new test counts and the next step.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test` | all pass (at least 236, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --features extension-module`, then `pytest` | 0 failed; xfailed no higher than 22; skipped no higher than 32 (38 less the 6 bug cases) |
| `tests/test_boolean_transform.py` | the 6 cases in Context pass against their in-place oracle; the oracle skips only the 12 by-design cases |
| `git diff 0fa7682 -- tests/` | existing files change only by decision 6's kinds of change |
| dice probe, all 32 runs refined | closed, manifold, 1 solid, volume error and min angle no worse than `notes/dice-2026-12-print-ready.md`, same target reached |
| new tests | the two minimal cases, unmarked; the extra mirrored cases of step 3 |
| `spec/python-api.md` | the `Mesh.refine` / `Mesh.quality` section matches the code; `rg -n 'min_angle_deg' spec/` finds nothing |

If a bug isn't fixed, the run is `partial`: it names the cases still
failing, their error and the cause as far as it got, in `notes/` and the
summary, and leaves those cases as strict xfails, in the new tests and
in the transform test (decision 6), not as failures and not as oracle
skips. Steps 4 and 5 are still required.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-coincident-unions.md` with a "For the
  catalog" section, then `close-chunk` (its changelog entry names this
  goal), then `notify-jef`.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml` or `spec/`,** except
  for a spec edit under decision 2 (with the code that needs it) and
  decision 5's section.
- **Out of scope:** a non-manifold-edge policy; tangency and degeneracy
  xfails; extrusion × quadric; the small d100s' π/9 target; refinement on
  quadrics; the per-patch refiner's degenerate triangles; NURBS; STEP;
  text shaping; `mesh()`'s defaults; docs beyond step 5; LICENSE/README.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
cp ~/tools/control/dispatch/jefscad/goal-2026-12-14-coincident-unions.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review
`agent/2026-12-14-coincident-unions` in `~/src/jefscad` and merge it
into `dev` by PR.
