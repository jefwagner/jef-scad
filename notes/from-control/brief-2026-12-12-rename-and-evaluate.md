# Brief for jefscad: rename the crate, then evaluate the state and refresh the docs

> From control, 2026-12-12. Four parts:
> 0. jef checks jefscad2's old branches on the host, before handing off.
> 1. The rename, in jefscad's container (`tdd`).
> 2. The evaluation (`pair`): what works, judged from code and tests.
> 3. The docs refresh, from the evaluation (`pair`).
>
> The brief goes into jefscad's `notes/from-control/`. The session closes
> it at the end of Part 3.

## Approval

Approved by jef, 2026-12-12, in a control session. Approval covers this
exact text; a changed brief needs approving again, in a new commit.

## Why

jefscad's docs trail its code. `notes/remaining-work.md` and the
`design-decisions.md` dice section still list work that later runs
report as done, and the roadmap contradicts itself:

- item 4 says "planar caps need a robust constrained triangulation", but
  `notes/mesh-triangulation-performance.md` reports a boundary-only UV
  constrained Delaunay done, and `notes/mesh-refinement-plan.md` reports
  R0–R6 complete;
- item 5 and track 4's SSI table say "coincident curved:
  partial/unsupported", with "Define and test coincident curved-face
  semantics" unticked, while the same file ticks coincident quadrics
  (2026-11-25) and curved partial overlap (2026-11-26);
- the absorption's checks (`notes/checks-2026-12-12-absorb.md`) show
  8 xpassed tests: xfail marks that no longer hold.

jef thinks the robust die faces and more are already done. Before any
further unsupervised run, such as the "print-ready dice" run control
sketched, the roadmap must say what is actually true. The crate rename,
left over from the absorption (absorb brief, decision 6), goes first, so
that the evaluation and the docs use the final names.

## Decided in control (record them; don't reopen)

1. **Evidence, not notes.** An item is done only on evidence from the
   code: a named test that passes, or a probe run in this session. A
   note saying "done" is a lead, not evidence.
2. **jef gives the verdicts.** For each item, the session presents the
   evidence and proposes done / partial / open / deferred / drop; jef
   decides. That is why Part 2 is `pair`.
3. **New tests are welcome.** Acceptance tests in `tests/` that pin
   down behaviour the evaluation verified may be added, and confirmed
   gaps get `xfail(strict=True)` with a reason that cites the report.
   Existing acceptance tests aren't changed, except that an xfail
   proven to pass may lose its mark, with jef's verdict.
4. **No kernel changes.** Nothing in `src/` or `python/jefscad/`
   changes in Parts 2–3. A bug the evaluation finds goes to `backlog.md`
   with its evidence, not into a fix.
5. **Old notes stay.** The dated `unsupervised-*` reports,
   `run-status.md` and the other historical notes stay where they are,
   with their old names. A note that the evaluation shows to be
   superseded gets a dated line at its top saying so and pointing to the
   report; its history isn't rewritten.
6. **Rename scope:** the Cargo package `jefscad2` → `jefscad`,
   `pyproject.toml`'s project name `workspace` → `jefscad`, the
   `src/lib.rs` doc header, `spec/index.md`'s title, and every other
   *live* mention (AGENTS.md, `spec/`, `examples/`, `tests/`, live
   notes such as `remaining-work.md` and `notes/README.md`). The lib
   name `_jefscad` and the import `jefscad` don't change. Dated notes
   and `changelog.md` keep `jefscad2` as history. `Cargo.lock` and
   `uv.lock` change as the tools regenerate them.
7. **Two PRs into `dev`, both merge commits:** `agent/rename-jefscad`
   (Part 1), then `agent/state-evaluation` (Parts 2–3), branched from
   `dev` after the first is merged. Never push to `dev` or `main`.

## Part 0: jefscad2's old branches (jef, host, before hand-off)

The absorption brought in jefscad2's `main` (`d33618a`). Its 12 merged
`agent/*` branches and 6 others (`compile-cache`, `dice-polytope`,
`mesh-quality`, `mesh-triangulation-perf`, `remaining-work`,
`scale-robust-booleans`) stayed in the archived bot repo. If any carries
work that never reached `main`, the evaluation would miss it. This is a
read-only check in jef's host clone; nothing is pushed.

```sh
export GIT_TERMINAL_PROMPT=0
cd ~/src/jefscad && git status --short          # empty
git cat-file -t d33618a                          # commit (jefscad2's main, in the merged history)
git fetch https://github.com/jefwagner-bot/jefscad2 '+refs/heads/*:refs/remotes/incoming/*'
git for-each-ref --format='%(refname:short)' refs/remotes/incoming/ | wc -l   # 19 expected (main + 18)

main_tree=$(git rev-parse 'd33618a^{tree}')
for b in $(git for-each-ref --format='%(refname:short)' refs/remotes/incoming/); do
  t=$(git merge-tree --write-tree d33618a "$b" 2>/dev/null | head -1)
  n=$(git rev-list --count --cherry-pick --right-only --no-merges "d33618a...$b")
  if [ "$t" = "$main_tree" ]; then s="in main"; else s="DIFFERS"; fi
  printf '%-8s %3s  %s\n' "$s" "$n" "$b"
done

# for each DIFFERS line:
#   git log --oneline --cherry-pick --right-only --no-merges d33618a...incoming/<branch>
#   git diff --stat d33618a...incoming/<branch>

git for-each-ref --format='%(refname)' refs/remotes/incoming/ | xargs -r -n1 git update-ref -d
```

`in main` means merging the branch into `d33618a` would change nothing.
`DIFFERS` with a count of 0 usually means the work landed and `main`
changed it afterwards. **If every line reads `in main`, or jef judges
every `DIFFERS` line harmless, hand off.** Otherwise bring the output to
control first: the brief is amended to bring that work into the
evaluation.

## Part 1: the rename (`tdd`)

Branch `agent/rename-jefscad` from `dev` (`aa195fb` or later).

Outcomes:
- the names in decision 6 changed; `maturin develop` rebuilds and
  `import jefscad` works;
- `rg -n jefscad2` lists only historical mentions (dated notes,
  `changelog.md`, `archive/v1` and bot-repo references), and the
  session shows jef that list;
- checks at the baseline: `cargo test` 222 passed / 2 ignored, `cargo
  clippy` and `cargo fmt --check` as before, `pytest` 0 failures with
  the same xfail/xpass/skip counts as `notes/checks-2026-12-12-agentkit.md`;
- a PR into `dev`; jef merges it before Part 2.

## Part 2: the evaluation (`pair`)

Branch `agent/state-evaluation` from `dev` after the rename is merged.
The output is `notes/state-2026-12.md` (top level of `notes/`, so
control's snapshot sees it): one row per item, with the claim, the
evidence (test names, probe and result), the proposed status and jef's
verdict.

Items, in this order:

1. **Every xfail, skip and ignored test.** Run `pytest -rxXs` and
   `cargo test -- --ignored`; for each, record whether it still fails
   and why. The 8 xpasses come first.
2. **The dice MVP** (`remaining-work.md` item 4 and the dice section of
   `design-decisions.md`): planar-cap triangulation, slivers from small
   text on oblique faces, and the order sensitivity of multi-island
   engraving. Probe with a standard set (d4, d6, d8, d10 numbered 0–9,
   d12, d20, a d100 numbered 00–90) in `tests/data/DejaVuSans.ttf`, at
   auto-fit and at a small explicit size, on a regular and an oblique
   blank. For each: closed, 2-manifold, consistently oriented, smallest
   triangle angle. Then try engraving in sequential order, not the
   one-difference workaround. Whatever holds becomes an acceptance test
   (decision 3).
3. **Coincident curved faces and the rest of track 4:** every row of
   the SSI table and every unticked box, against `tests/` and
   `notes/coverage/`.
4. **Tracks 5–7** (surfaces, STEP, docs) and "Other known gaps".
5. **`backlog.md`**: each entry is still wanted, done, or dropped.
6. **`notes/coverage/01`–`05`**: each matrix cell agrees with the tests.

Two failed attempts at a probe on one item: record "not established"
and move on.

## Part 3: the docs refresh (`pair`)

From the report, with jef's verdicts:
- `notes/remaining-work.md` rewritten: done items in the completed
  section with their evidence, open items with what's known, a new
  "Suggested order" that jef agrees;
- `notes/coverage/` matrices and `backlog.md` updated; the rename entry
  removed;
- superseded notes marked (decision 5), including the dice section of
  `design-decisions.md`;
- `AGENTS.md`'s Status and Next refreshed (`project-summary`);
- `close-chunk`: `changelog.md` names this brief, and the same commit
  deletes `notes/from-control/`; PR into `dev`.

## Not in this brief

- Fixes to the kernel (decision 4), and the "print-ready dice" run;
  control drafts any follow-up goal from the report.
- LICENSE, README.md and DEVELOPMENT.md (they stay in `backlog.md`,
  triaged by item 5).
- Moving or renaming the historical notes (decision 5).
- Releasing `dev` to `main`.

## Contracts touched

The Python distribution name changes (`workspace` → `jefscad`); the
import name doesn't. Nothing is published, so no user sees it.

## Report back

In jefscad, on `dev`, pushed (by the merged PRs):
- the rename and its checks (PR 1);
- `notes/state-2026-12.md`, the refreshed `remaining-work.md`,
  coverage, backlog and AGENTS.md Status (PR 2);
- `changelog.md` names this brief, and the same commit deletes
  `notes/from-control/`.

In control:
- Part 0's output (or "all in main").

control then refreshes jefscad's catalog card and drafts the next goal
from the new roadmap.

## Hand-off (jef, on the host)

1. Part 0; bring its output to control.
2. Then:
   ```sh
   mkdir -p ~/projects/jefscad/notes/from-control
   cp ~/tools/control/dispatch/jefscad/brief-2026-12-12-rename-and-evaluate.md \
      ~/projects/jefscad/notes/from-control/
   agentkit up ~/projects/jefscad
   agentkit shell ~/projects/jefscad -- claude
   ```
3. Run `/tdd-plan` for Part 1, pointing it at
   `notes/from-control/brief-2026-12-12-rename-and-evaluate.md`. After
   the rename PR is merged, run `/pair` for Parts 2–3.
