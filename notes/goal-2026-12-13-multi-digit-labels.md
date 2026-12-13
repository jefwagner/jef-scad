# Goal: jefscad's multi-digit dice labels (roadmap items 1–2)

## Approval

Approved by jef, 2026-12-13, in a control session
(`dispatch/jefscad/goal-2026-12-13-multi-digit-labels.md`). Approval
covers this exact text.

**Base branch:** `dev` at or after `e99878b` (PR #11, the evaluation).
Work on `agent/2026-12-13-multi-digit-labels`, branched from `dev`, and
push it there. Never merge, and never push to `dev` or `main`. If
`notes/state-2026-12.md` or `tests/test_dice_standard_set.py` is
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

Read `AGENTS.md`, `notes/remaining-work.md` (its "Suggested order"),
`notes/state-2026-12.md` §2 and §5, and `backlog.md` first. Then read
`spec/index.md` and `spec/boolean-ops.md` before touching the boolean.

jefscad's minimum viable product is a 3D-printable D&D die with a label
engraved on each face. The evaluation (2026-12-13) found single-glyph dice
(d4–d12) engraving correctly, while multi-digit labels fail for two
reasons. First, there is no boolean between parallel extrusions with
curved walls: a "6" against a "0", and "plane parallel to extrusion
direction" for quad and cubic profiles. Second, a repeated glyph ("11")
gets nested as a hole. This run fixes both, plus two other small exact
bugs on the same path. Items 1–3 of the roadmap's order together are
"print-ready dice". Item 3, mesh quality, needs a threshold jef hasn't
agreed yet, so it isn't in this run.

Baseline at `e99878b`: `cargo test` 222 passed / 2 ignored; `pytest`
2402 passed, 42 skipped, 29 xfailed, 1 xpassed.

## Decisions made in control (jef, 2026-12-13; don't reopen)

1. **Scope is roadmap items 1 and 2.** Mesh quality (item 3), the
   rotated or mirrored coincident unions (item 4) and everything later
   are out.
2. **Item 1 is required; item 2 is bounded by the stall rule.** If item 2
   stalls, the run is `partial`. That's an acceptable outcome when the
   notes record what was tried and where it broke.
3. **`tests/` is the contract.** The only changes allowed to existing
   files in `tests/` are these:
   - removing a `strict=True` xfail mark from a test that now passes;
   - updating the `reason` of an xfail that still fails for a narrower
     cause.

   New tests and new test files are allowed. Don't change any assertion,
   tolerance, input or oracle in an existing test, including
   `_oracle` in `tests/test_boolean_transform.py`.
4. **Fix the kernel, not the caller.** The dice tests must pass because
   the boolean works. They must not pass because `jefscad.dice`
   or `engrave_labels` routes around it (cutting glyphs separately, say,
   or shrinking or spacing labels).
5. **The approach to item 2 comes from the spec if the spec has one.** If
   `spec/` doesn't fix how parallel curved extrusions intersect, choose,
   record the choice and why in `notes/spec-decisions.md`, and name it in
   the run summary. The choice could be analytic (a shared extrusion
   direction reduces it to 2D curve–curve intersection) or numeric. Any
   spec edit goes in the same commit as the code that needs it.

## Goal

### Step 1: the three small exact bugs (required)

One commit per bug, each with its test:

1. **Cubic Bézier signed area** (`Curve2::signed_area`, cubic arm,
   `src/geom.rs:306–318`). Done when `tests/test_path_area.py`'s strict
   xfails pass and their marks are removed. Add a Rust unit test against
   the closed form. Check that glyph orientation and nesting still hold
   across the dice suite.
2. **"11" nested as a hole.** The diagnosis in `backlog.md` (the +x ray
   from `representative_point` through the twin glyph's vertex) is a
   hypothesis. Confirm or replace it before fixing it, and say which in
   the commit body. Done when
   `test_repeated_glyph_splits_into_two_components` passes and its mark
   is removed. Add a test with more repeats ("111", "1111") and at least
   three sizes from 0.05 to 1.0.
3. **The mesher panic:** `js.difference(js.sphere(1.0).rotate_z(0.7),
   js.cuboid(2, 2, 2).rotate_z(0.7)).mesh()` panics at
   `src/mesher.rs:765`. Add a new acceptance test with this case, plus
   two other angles of your choice. It passes when the result is
   closed, manifold, and has the expected volume within 1%. If the root
   cause is upstream of the mesher, fix it there.

### Step 2: booleans between parallel curved extrusions

Make the boolean handle two extrusions with a shared (parallel) direction
whose walls are curved, plus the plane-parallel-to-extrusion-direction case
for quad and cubic profiles. Both errors are named in
`notes/state-2026-12.md` §2. Done when these strict xfails pass and their
marks are removed:

- `test_union_of_the_glyph_tools_of_a_two_digit_label`
- `test_d12_oblique_engraves`
- `test_d100_regular_engraves`

`test_d20_regular_engraves` should pass too, once both steps are in.
Also add:

- unit or acceptance tests for the new surface pair (or pairs), at the
  three scales the suite uses elsewhere (1e-3, 1, 1e3);
- a row for it in `notes/coverage/03-surface-pairs.md`.

Re-run `notes/probes-2026-12/dice_probe.py` (mode `one`, the full set)
and record the results table next to the evaluation's in a new
`notes/dice-2026-12-multi-digit.md`. Include the smallest triangle
angles, but don't act on them (item 3).

### Step 3: the docs

- `notes/remaining-work.md`: move what landed to Completed with its
  evidence, and update the order so the next item is mesh quality.
- `backlog.md`: tick the bugs fixed.
- `AGENTS.md` Status: the new test counts and the next step.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test` | all pass (at least 222, plus the new ones) |
| `cargo clippy --all-targets -- -D warnings` | no new warnings against the base |
| `cargo fmt --check` | clean |
| `maturin develop --features extension-module`, then `pytest` | 0 failed; xfailed down from 29 by at least the marks removed |
| strict xfail marks removed | step 1: all of `tests/test_path_area.py`'s and the "11" test's; step 2: the three named; and `test_d20_regular_engraves` |
| `git diff e99878b -- tests/` | existing files change only by removed xfail marks or narrowed reasons |
| `git diff e99878b -- python/jefscad/dice*` | no change that routes labels around the boolean |
| new tests | "111" / "1111" nesting; the mesher panic at three angles; the new surface pair at three scales |
| `notes/dice-2026-12-multi-digit.md` | the probe's results table, compared with the evaluation's |

If step 2 stalls: step 1 and step 3 are still required, and the run
reports `partial`. It names which of the three xfails still fail and
why, in `notes/` and the summary.

Also required:

- The end of the run follows `unsupervised-run`: a run summary in
  `notes/unsupervised-<date>-multi-digit-labels.md` with a "For the
  catalog" section, then `close-chunk` (its changelog entry names this
  goal), then `notify-jef`.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml` or `spec/`,** except for
  a spec edit under decision 5.
- **Out of scope:** mesh quality and `Mesh.refine`; a d4 with three
  numbers per face; mirrored or rotated coincident unions; the
  non-manifold-edge policy; extrusion × quadric; NURBS; STEP; text
  shaping; docs beyond step 3; LICENSE/README.
- Don't change an expectation in the table above to make it pass:
  changing one counts as not done.
- Snapshot text and wiki pages are background. Where `~/wiki` disagrees
  with `spec/` or the code, say so in the summary and don't edit either.

## Hand-off (jef, on the host)

```sh
cp ~/tools/control/dispatch/jefscad/goal-2026-12-13-multi-digit-labels.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. After the run, review
`agent/2026-12-13-multi-digit-labels` in `~/src/jefscad` and merge it
into `dev` by PR.
