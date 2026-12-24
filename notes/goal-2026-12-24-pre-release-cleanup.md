# Goal: jef-scad's pre-release cleanup: path arguments, internal names, the sdist and the notices check

## Approval

Approved by jef, 2026-12-24, in a control session
(`dispatch/jef-scad/goal-2026-12-24-pre-release-cleanup.md`). Approval
covers this exact text; a changed goal needs approving again, in a new
commit.

**Base branch:** `dev` at or after `1079eb1` (PR #38, the rename). Work
on `agent/2026-12-24-pre-release-cleanup`, branched from `dev`, and push
it there. Never merge, and never push to `dev` or `main`. Stop at once
and report `blocked` if any of these fails:

- `python -c "import jef_scad, OCP"` works in the project's venv, and
  `import jefscad` doesn't;
- `tests/test_packaging.py` and `tests/test_stubs.py` exist and pass;
- `command -v gh` is `/usr/local/bin/gh` (the `gh` extra's wrapper).

**Agent: Claude Code (jef's plan). No spend tracking:** `spend.py`
doesn't measure it and doesn't apply. Omit `--spend` from `notify-jef`.
The countable limits are:

- **Steps:** the Goal's steps, in order, each ending green and committed.
- **At most 10 commits** on the branch.
- **Wall clock: 3 hours** from the first commit. When the time is up,
  finish the commit in hand and close.
- **Stall rule** (from `AGENTS.md`): two failed attempts at one
  sub-problem means record it in `notes/` and `backlog.md` and move on.
  If it blocks everything left, stop.
- If a usage-limit message appears, stop new work, commit, and close.

## Context

Read `AGENTS.md`, `backlog.md` ("Wanted"), `spec/python-api.md`,
`notes/third-party-licenses.md`, `pyproject.toml`,
`tests/test_packaging.py`, `tests/test_stubs.py` and
`python/jef_scad/_jef_scad.pyi` first.

The next step for jef-scad is R8b, its first upload to PyPI. This run
fixes the small things that are cheaper to change before that: an API
that refuses `pathlib.Path`, a spec that disagrees with the module, an
sdist that carries the whole repo, and notices that nothing checks. It
closes six entries of `backlog.md`'s "Wanted" section, or parts of them.

## Decisions made in control (jef, 2026-12-24; don't reopen)

1. **Paths:** every public function that takes a file path accepts
   `str | os.PathLike[str]`. What a `str` does today doesn't change.
2. **Internal names:** the compiled module exports `read_stl` and
   `read_obj`. `read_stl_py` and `read_obj_py` go, with no alias. The
   public names, `jef_scad.read_stl` and `jef_scad.read_obj`, don't
   change.
3. **`line_to_close()`** is removed from the spec. No alias is added.
4. **The sdist** holds the source, `tests/`, `README.md`, both license
   files and what's needed to build. It drops `notes/`,
   `.devcontainer/`, `.github/`, and the agent and planning files
   (`AGENTS.md`, `CLAUDE.md`, `agentkit.toml`, `backlog.md`, `todo.md`,
   `goal.md`).
5. **`tests/` is the contract.** An existing test may change only where
   it uses the two old internal names: no changed assertion, input,
   tolerance, marker or skip. New tests are welcome.
6. **No geometry changes.** `src/` changes only for decisions 1 and 2.
7. **No release work:** the version stays 0.1.0; no tag, no upload.

## Goal

### Step 0: the base

Record in `notes/`, on the unchanged code: the test ids collected by
`pytest` and by `pytest -m grid`, both suites' results, the `cargo test`
count, and the sdist's size and file list. `notes/rename-base.md` shows
a method that works.

### Step 1: path arguments

- List every public function and method that takes a path: the exporters
  on `Node` and `Mesh`, `read_stl`, `read_obj`, the font functions, and
  the Python helpers in `dice.py` and `viewers.py`. Put the list in the
  summary.
- Decision 1 for each of them, in Rust or Python, with the stub widened
  in the same commit. Errors for a missing file or folder keep their
  type and still name the path.
- New tests, for each function on the list: a `str` and a
  `pathlib.Path` give the same result. Also test one path with a space
  and a non-ASCII character, and that a wrong type (an `int`) is still a
  `TypeError`.
- `spec/python-api.md` says what a path argument accepts.

### Step 2: the internal names

Decision 2, in `src/`, `python/jef_scad/__init__.py` and the stub.
`mypy.stubtest` passes with its allowlist still empty.

### Step 3: the spec

`spec/python-api.md`: decision 3, and add what §1's module surface
leaves out (`pyramid`, `convex_hull`, `font_text`, `Node.faces()`). Then
compare the whole module surface with the stub, both ways. Fix the spec
where it is out of date. If the code looks wrong instead, change neither:
record it in `backlog.md`.

### Step 4: the sdist

- Decision 4, through maturin's settings in `pyproject.toml`. For a
  tracked file that decision 4 doesn't name (such as `spec/`,
  `examples/`, `scripts/` or `uv.lock`), keep it if building or the tests
  use it, drop it otherwise, and list each choice in the summary.
- A new test builds the sdist and checks it: the required files are
  there, and nothing decision 4 drops is.
- A wheel built from the unpacked sdist passes
  `scripts/smoke_wheel.py`. The wheel's own contents don't change,
  beyond steps 1 and 2.

### Step 5: the notices check

A new test in the fast set fails when `THIRD-PARTY-LICENSES` is out of
date:

- a crate linked into the wheel is added, removed or changes version in
  `Cargo.lock`;
- `RUST_VERSION` in `.github/workflows/wheels.yml` differs from the Rust
  version the notices were made for.

Its failure message says what changed and points to
`notes/third-party-licenses.md`. It needs no network. Where a needed
file is absent, as in an unpacked sdist, it skips and says why. Show that
it works: make each kind of change in a temporary copy, and record that
the test fails on every one. If the notices are already out of date,
fix them as that note describes.

### Step 6: the backlog and docs

- **`backlog.md`:** move every closed (`[x]`) entry, whole, to
  `notes/backlog-closed-2026-12.md`, under its original heading. No entry
  is lost or in both files, checked by a count. Open entries keep their
  text. G-6 stays, since `tests/grid_xfail.toml` cites it. A mention
  elsewhere of a moved entry still leads to it: `backlog.md` names the
  new file at its top.
- Close the entries this run finishes. The "LICENSE, DEVELOPMENT.md"
  entry keeps only `DEVELOPMENT.md`.
- `notes/remaining-work.md`, under R8b: the sdist and notices questions
  are settled. `AGENTS.md`: Status, layout, and Build and test, where
  they changed.

### Step 7: the PR

After `close-chunk` and before `notify-jef`, open a PR with `gh` from
`agent/2026-12-24-pre-release-cleanup` into `dev`: a one-line title, and
the summary's opening and results as the body. Never merge it, and never
run `gh auth`. If `gh pr create` fails, record the error in the summary
and in the notification.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | no fewer passing than the base; 0 failed |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean |
| `pytest` | every base test still collected, with the base's result; 0 failed; under 15 minutes |
| `pytest -m grid` | the same cells and results as the base; under 15 minutes |
| `pytest -m "not slow and not grid"` | 0 failed; under 2 minutes |
| `git diff <base> -- tests/` | existing tests change only as decision 5 allows |
| path arguments | every function on step 1's list accepts both kinds, tested |
| `mypy.stubtest` | passes; the allowlist is empty |
| the sdist | decision 4 holds, tested; a wheel built from it passes the smoke test |
| the notices test | passes; fails on each kind of change in step 5 |
| `backlog.md` | no closed entries; none lost |
| the version, `Cargo.lock`, `uv.lock` | unchanged |
| the PR | opened, or the error recorded |

Run both full suites after step 5, which holds the last code change.
Steps 1–5 need the fast set and the tests they touch. Run the two full
suites one after the other, since a loaded machine breaks the time
checks. If only a time check fails, rerun it once alone.

The run is `done` if every check passes. Otherwise it is `partial`, with
what's left in the summary and `backlog.md` (`notify-jef` has no
`partial`: send `blocked` and say so in the subject).

Also required: the end of the run follows `unsupervised-run`, with the
summary in `notes/unsupervised-2026-12-24-pre-release-cleanup.md` and its
"For the catalog" section. The changelog entry names this goal. Delete
every worktree and scratch directory the run creates, or name each one
left and why.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml` or `.github/`.** The
  PAT can't push workflow changes, by design. If CI needs an edit, put
  the exact text at the top of the summary for jef.
- **Out of scope:** R8b (publishing, trusted publishing, the version,
  tags); every kernel, mesher and STEP item in `backlog.md`; Rust
  docstrings; text shaping; writing `DEVELOPMENT.md`.
- No new dependencies, in Rust or Python.
- Don't change an expectation in the table to make it pass.
- Stage paths explicitly; no `git commit -am`.

## Hand-off (jef, on the host)

```sh
cp ~/tools/control/dispatch/jef-scad/goal-2026-12-24-pre-release-cleanup.md ~/projects/jef-scad/goal.md
agentkit up ~/projects/jef-scad
tmux new-window -n jef-scad -c ~/projects/jef-scad "agentkit shell ~/projects/jef-scad -- claude"
```

Then run `/unsupervised-run`. Afterwards, review the PR and merge it once
CI is green. Then run the full suites in CI from the Actions tab
("wheels", "Run workflow", branch `dev`): they haven't run there yet, and
this is the code R8b will release.
