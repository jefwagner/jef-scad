# Goal: jefscad's R8a, the local half: license, metadata, a fast test set and a wheel smoke test (order item 12)

## Approval

Approved by jef, 2026-12-22, in a control session
(`dispatch/jefscad/goal-2026-12-22-r8a-local.md`). Approval covers
this exact text.

**Base branch:** `dev` at or after `93f00b0` (PR #34, the container
re-render). Work on `agent/2026-12-22-r8a-local`, branched from `dev`,
and push it there. Never merge, and never push to `dev` or `main`. Stop
at once and report `blocked` if any of these fails:

- `tests/test_stubs.py` and `tests/test_readme.py` exist;
- `python -c "import OCP"` works in the project's venv;
- `command -v gh` is `/usr/local/bin/gh` (the `gh` extra's wrapper).

**Agent: Claude Code (jef's plan). No spend tracking:** `spend.py`
doesn't measure it and doesn't apply. Omit `--spend` from `notify-jef`.
The countable limits are:

- **Steps:** the Goal's steps, in order, each ending green and committed.
- **At most 15 commits** on the branch.
- **Wall clock: 5 hours** from the first commit. When the time is up,
  finish the commit in hand and close.
- **Stall rule** (from `AGENTS.md`): two failed attempts at one
  sub-problem means record it in `notes/` and `backlog.md` and move on.
  If it blocks everything left, stop.
- If a usage-limit message appears, stop new work, commit, and close.

## Context

Read `AGENTS.md`, `notes/remaining-work.md` ("Beta release" and order
items 12 and 13), `backlog.md` ("Runtime dependencies the package
doesn't use"), `README.md`, `pyproject.toml`, `Cargo.toml` and the
pytest configuration first.

R8a is what the beta needs before the release (R8b). GitHub's half
can't be done here: the repo's PAT has no Workflows permission, by
design, so an agent can't push `.github/workflows/`, and only real CI
runs can test five platforms. This run does everything that can be
checked in the container and leaves a draft workflow for jef to install.

## Decisions made in control (jef, 2026-12-22; don't reopen)

1. **License: MIT.** `LICENSE` holds the standard MIT text, "Copyright
   (c) 2026 Jef Wagner".
2. **Dependencies:** no required runtime dependencies; a `viewer` extra
   with `anywidget` and `msgpack`; everything else that `tests/`,
   `examples/` or development needs in the `dev` group. A package used
   nowhere is dropped.
3. **Metadata is final except the version.** Don't change the version
   number, don't publish or upload anything, and don't create a tag.
   Those are R8b's.
4. **The test split only adds a selection.** Plain `pytest` and
   `pytest -m grid` collect and run exactly what they do now. The fast
   set is `pytest -m "not slow and not grid"`, through a new `slow`
   marker.
5. **`tests/` is the contract.** Existing tests may gain the `slow`
   marker and nothing else: no changed assertion, input, tolerance,
   parameter or skip. New tests are allowed.
6. **The workflow is a draft,** at `notes/ci/wheels.yml`, never under
   `.github/`. Don't work around the PAT.
7. **No kernel changes.** `src/` changes only if abi3 needs it (step 4).

## Goal

### Step 0: the base

Record: the test IDs collected by `pytest` and by `pytest -m grid`, both
suites' results and times, per-test durations (`--durations=0`), and the
`cargo test` count. Also build a wheel and record its file name, size,
contents and `METADATA`.

### Step 1: the license

- `LICENSE` (decision 1), the license fields in `pyproject.toml` and
  `Cargo.toml`, and a short License section in `README.md`. `LICENSE` is
  in both the wheel and the sdist.
- **Third-party licenses.** The wheel contains compiled Rust crates.
  List every crate linked into it, with its license, in
  `notes/third-party-licenses.md`. Ship the notices those licenses
  require in the wheel and sdist as `THIRD-PARTY-LICENSES`. If a crate
  has a copyleft license, no license or an unclear one, don't replace
  it: record it as a question for jef at the top of the summary, and
  carry on.
- The vendored DejaVu font keeps its own license note.

### Step 2: dependencies and metadata

- Decision 2, with `uv.lock` updated. Don't upgrade packages that don't
  need it.
- Importing `jefscad.viewers` without the extra raises an `ImportError`
  that names `pip install "jefscad[viewer]"`, with a test. `README.md`
  says how to install the viewers.
- Metadata: `Development Status :: 4 - Beta`, the Python versions the
  package supports, project URLs, and the README as long description.
  `requires-python` stays as it is.
- In a clean venv, installing the wheel with no extras installs
  `jefscad` and nothing else, and `import jefscad` works. With
  `[viewer]`, `import jefscad.viewers` works.

### Step 3: the fast test set

- Mark tests `slow` from step 0's durations until the fast set runs in
  **under 2 minutes** in the container, with nothing else running.
- Keep breadth: every test file still has a test in the fast set, unless
  its cheapest test takes over 10 s (list those files in the summary).
  The fast set includes at least one boolean of each kind (union,
  difference, intersection), a STEP export read back through OCP, and a
  mesh check.
- Register the marker, and document the three commands in `AGENTS.md`.

### Step 4: the wheel, the sdist and the smoke test

- **abi3:** the wheel is `abi3` for the oldest supported Python
  (decided 2026-12-14). If it isn't yet, turn it on. A Rust feature
  change on `pyo3` in `Cargo.toml` is allowed for this; no other Cargo
  dependency change is.
- **`scripts/smoke_wheel.py <wheel>`:** creates a clean venv, installs
  the wheel with no extras, builds a box minus a cylinder, checks its
  volume, exports a STEP file, and checks the file is complete. It uses
  only the standard library and the installed wheel, and avoids
  anything Linux-specific, because it will run on macOS and Windows. It
  exits non-zero on any failure.
- Run it on the built wheel, and on a wheel built from the unpacked
  sdist. Show that it fails when it should: once on a deliberately
  broken copy of the wheel.

### Step 5: the draft workflow

`notes/ci/wheels.yml`, for GitHub Actions:

- **Wheels** with maturin-action on five platforms: Linux x86_64 and
  aarch64 (manylinux), macOS Intel and ARM, Windows x86_64; plus the
  sdist. Each wheel is tested on its own platform's runner with
  `smoke_wheel.py`, and uploaded as a workflow artifact.
- **Tests** on Linux: the fast set, `cargo test`, clippy and fmt, with
  OCP's system packages (`libgl1`, `libx11-6`). The full suites run only
  by manual dispatch.
- **Triggers:** pull requests into `dev`, and manual dispatch.
  **Permissions:** `contents: read` only, no secrets and no publishing.
- Look up the current runner labels and action releases; don't rely on
  memory. Use releases that run on Node 24 or later, pinned to a commit
  SHA with the version in a comment.
- Lint it with `actionlint` (for example through `uvx`; don't add it as
  a dependency).

`notes/ci/README.md` gives jef the exact steps to install it: the copy
command, the branch and PR, what a green run looks like, and what
remains unverified until then.

### Step 6: the docs

- `notes/remaining-work.md`: R8a split into the local half (done, or
  what's left) and the CI half (jef installs the workflow and it runs
  green on five platforms). R8a itself stays open.
- `backlog.md`: the runtime-dependencies item closed; anything new.
- `AGENTS.md`: Status, layout, and Build and test.

### Step 7: the PR

After `close-chunk` and before `notify-jef`, open a PR with `gh` from
`agent/2026-12-22-r8a-local` into `dev`: a one-line title, and the
summary's opening and results as the body. Never merge it, and never run
`gh auth`. If `gh pr create` fails, record the error in the summary and
in the notification.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | no fewer passing than the base; 0 failed |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | no new warnings against the base; clean |
| `pytest` | every base test still collected and passing; 0 failed; under 15 minutes |
| `pytest -m grid` | the same cells and results as the base; under 15 minutes |
| `pytest -m "not slow and not grid"` | 0 failed; under 2 minutes; step 3's breadth |
| `git diff <base> -- tests/` | existing tests gain only the `slow` marker |
| the wheel | `abi3`; contains `LICENSE`, `THIRD-PARTY-LICENSES`, the stub and `py.typed`; no required dependencies |
| the sdist | builds a wheel that passes the smoke test |
| `smoke_wheel.py` | passes on both wheels; fails on the broken copy |
| `notes/ci/wheels.yml` | `actionlint` clean; nothing under `.github/` changed |
| the version number | unchanged |
| the PR | opened, or the error recorded |

Run both full suites after step 4, which holds the last code change.
Steps 1–3 need the fast set (once it exists) and the tests they touch.

The run is `done` if every check passes. Otherwise it is `partial`, with
what's left in the summary and `backlog.md` (`notify-jef` has no
`partial`: send `blocked` and say so in the subject).

Also required: the end of the run follows `unsupervised-run`, with the
summary in `notes/unsupervised-2026-12-22-r8a-local.md` and its "For the
catalog" section. The changelog entry names this goal. Delete every
worktree and scratch directory the run creates, or name each one left
and why.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml` or `.github/`.**
- **Out of scope:** publishing, trusted publishing, the version, tags,
  checking the PyPI name (all R8b); G-6's last 5 cells; the API and spec
  warts from R7; Sphinx and rustdoc.
- Don't change an expectation in the table to make it pass.
- Stage paths explicitly; no `git commit -am`.

## Hand-off (jef, on the host)

```sh
cp ~/tools/control/dispatch/jefscad/goal-2026-12-22-r8a-local.md ~/projects/jefscad/goal.md
agentkit up ~/projects/jefscad
tmux new-window -n jefscad -c ~/projects/jefscad "agentkit shell ~/projects/jefscad -- claude"
```

Then run `/unsupervised-run`. Afterwards, review and merge the PR in
`~/src/jefscad`, then follow `notes/ci/README.md` to install the
workflow.
