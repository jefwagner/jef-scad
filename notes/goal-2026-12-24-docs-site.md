# Goal: jef-scad's docs site: tutorials, guides and an API reference, built with Sphinx for GitHub Pages

## Approval

Approved by jef, 2026-12-24, in a control session
(`dispatch/jef-scad/goal-2026-12-24-docs-site.md`). Approval covers this
exact text; a changed goal needs approving again, in a new commit.

**Base branch:** `dev` at or after `09e2d88` (PR #41, the shared edges).
Work on `agent/2026-12-24-docs-site`, branched from `dev`, and push it
there. Never merge, and never push to `dev` or `main`. Stop at once and
report `blocked` if any of these fails:

- `python -c "import jef_scad, OCP"` works in the project's venv;
- `tests/test_readme.py`, `tests/test_stubs.py` and `tests/test_sdist.py`
  exist and pass;
- `command -v gh` is `/usr/local/bin/gh` (the `gh` extra's wrapper).

**Agent: Claude Code (jef's plan). No spend tracking:** `spend.py`
doesn't measure it and doesn't apply. Omit `--spend` from `notify-jef`.
The countable limits are:

- **Steps:** the Goal's steps, in order, each ending green and committed.
- **At most 14 commits** on the branch.
- **Wall clock: 5 hours** from the first commit. When the time is up,
  finish the commit in hand and close.
- **Stall rule** (from `AGENTS.md`): two failed attempts at one
  sub-problem means record it in `notes/` and `backlog.md` and move on.
  If it blocks everything left, stop.
- If a usage-limit message appears, stop new work, commit, and close.

## Context

Read `AGENTS.md`, `README.md`, `spec/python-api.md`,
`python/jef_scad/_jef_scad.pyi`, `python/jef_scad/dice.py`,
`python/jef_scad/viewers.py`, `examples/`, `tests/test_readme.py`,
`tests/test_sdist.py`, `.github/workflows/wheels.yml` and
`notes/remaining-work.md` ("Documentation (track 7)") first.

The next step for jef-scad is R8b, its first upload to PyPI. jef wants
its documentation online by then, at
`https://jefwagner.github.io/jef-scad/`, in the way his project flint
does it: Sphinx, the furo theme, and GitHub Pages published from `main`.
The PyPI page of a version can't be edited after the upload, so its docs
link has to be right first time.

**The reader** knows Python and roughly what a solid model is, and has
never seen jef-scad. They want a part they can print or send to a
machine shop. They don't care how the kernel works.

## Decisions made in control (jef, 2026-12-24; don't reopen)

1. **Tools:** Sphinx, furo, and MyST, with pages in Markdown under
   `docs/`. They go in a new `docs` dependency group in `pyproject.toml`,
   never in the package's own dependencies or its `viewer` extra.
   `uv.lock` changes for this and nothing else.
2. **The API reference is generated** from the stub and the Python
   modules' docstrings, not written twice. Most names in the compiled
   module have no `__doc__`, so a tool that imports it (`autodoc`) gives
   empty entries. Try `sphinx-autoapi` first, since it reads `.pyi`
   files. If it can't do it, use another tool that reads the stub.
3. **One source for shared text.** What the README already says well (the
   quickstart, what's supported, the limits) is included from
   `README.md`, not copied. Invisible markers may be added to the README
   for that.
4. **Every Python example on the site runs as a test,** and every picture
   of a part is made by the docs build from the code shown beside it. No
   picture of a part is committed.
5. **`spec/` isn't published.** Link to it on GitHub where a reader may
   want it.
6. **No changes to behaviour.** `src/` doesn't change. In `python/`, only
   docstrings may change, where the reference shows one to be wrong,
   missing or unclear; no signature does. A bug found on the way goes in
   `backlog.md` with its smallest case, and at the top of the summary if
   a new user would meet it. The page uses an example that works.
7. **`tests/` is the contract.** Existing tests don't change. New ones
   are welcome.
8. **The sdist stays as it is:** `docs/` is excluded, and new tests that
   need it skip, saying why, where it is absent.
9. **No release work:** the version stays 0.1.0; no tag, no upload. This
   run doesn't publish the site.

## Goal

### Step 0: the base

Record in `notes/`, on the unchanged code: the test ids collected by
`pytest`, each test's result, and the times of `pytest` and the fast set.
`notes/first-use-fixes-base.md` shows a method that works.

### Step 1: the skeleton and the reference

- `docs/` with its configuration, a home page and the API reference.
  `sphinx-build -W --keep-going` passes, with output outside the repo.
- First prove decision 2 on a few names: a class with methods (`Node`), a
  function (`difference`) and a Python module (`jef_scad.dice`). Record in
  `notes/` which tool was chosen and why.
- The reference shows names as a user writes them, `jef_scad.Node`, never
  `jef_scad._jef_scad.Node`. Group them by purpose (solids, profiles,
  booleans, transforms, output, dice, viewers) rather than in one
  alphabetical list.
- A test: every public name of `jef_scad`, `jef_scad.dice` and
  `jef_scad.viewers` is in the built reference, with a description.

### Step 2: examples and pictures

- One mechanism that takes a page's example, runs it in the tests, and
  draws the result in the docs build. Pages show the code that ran.
- The pictures: shaded, with the part's edges drawn, readable in furo's
  light and dark themes, with alt text. The build needs no display, GPU
  or browser. The tool is the agent's choice, in the `docs` group; one
  already in the `viewer` extra or the dev group is preferred.
- If the pictures stall, the pages go on without them, and the summary
  says so.

### Step 3: the pages

1. **Home:** what jef-scad is, with a picture; install; the quickstart
   (decision 3); where to go next.
2. **Tutorials,** each a complete model built up in steps, with a picture
   after each main step:
   - a mechanical part: a bracket or flange with holes and a slot,
     exported to STEP;
   - a revolved knob, stretched and colored;
   - text engraved in a plate;
   - a die, engraved, refined for printing and exported to STL.
3. **Guides,** short and to look things up in: profiles with `Path2D`;
   booleans, and shapes that touch or share edges; transforms, their
   order, and color; choosing faces; STEP and STL export, and when to use
   which; mesh quality and `linear_deflection`; looking at parts in a
   notebook.
4. **Limits:** from the README (decision 3), with what the errors mean.
5. **API reference:** step 1.

Write plainly: say what the reader will make, show it, explain what isn't
obvious. No kernel internals, no claims the tests don't back, no
comparison with other CAD packages. Say early that angles are radians and
that lengths have no unit until export, whatever the code and the STEP
header show to be true. Check such facts in the code, not in notes.

### Step 4: the links and the workflow draft

- `pyproject.toml`: a `Documentation` project URL,
  `https://jefwagner.github.io/jef-scad/`. The README links there too.
- `notes/ci/docs.yml`, a draft for jef to install as
  `.github/workflows/docs.yml`: on pull requests into `dev`, build the
  extension and the docs with warnings as errors; on a push to `main`,
  build and publish to GitHub Pages; also by hand. Only the publishing job
  has write permissions (`pages`, `id-token`). Name the action versions as
  `wheels.yml` does. Check it with `actionlint` if that can be had without
  installing it in the repo, and run its build commands in a clean
  checkout.

### Step 5: the project's own docs

- `AGENTS.md`: Status, layout, and Build and test, with the command that
  builds the site.
- `notes/remaining-work.md`: the docs item, and under R8b that the site is
  published when `dev` is merged into `main`.
- `backlog.md`: anything found, and what the site still lacks.

### Step 6: the PR

After `close-chunk` and before `notify-jef`, open a PR with `gh` from
`agent/2026-12-24-docs-site` into `dev`: a one-line title, and the
summary's opening and results as the body. Never merge it, and never run
`gh auth`. If `gh pr create` fails, record the error in the summary and in
the notification.

## Definition of done

| Check | Expect |
|---|---|
| `sphinx-build -W --keep-going`, from a clean checkout | passes; under 5 minutes, not counting the extension's build |
| the pages | every page in step 3 exists and is reachable from the home page |
| the reference | every public name, with a description, under its public path; tested |
| the examples | each one on the site runs in the tests |
| the pictures | made by the build from the shown code; none committed |
| links | Sphinx's `linkcheck` run once: each broken one fixed, or explained (the site's own address, and paths not on `main` yet) |
| `pytest` | every base test still collected, with the base's result; 0 failed; under 15 minutes |
| `pytest -m "not slow and not grid"` | 0 failed; under 2 minutes |
| `git diff <base> -- src/ tests/` | no change in `src/`; only new files in `tests/` |
| `mypy.stubtest` | passes; the allowlist is empty |
| the wheel | the same files and required dependencies as the base |
| the sdist | `tests/test_sdist.py` passes unchanged |
| the version, `Cargo.lock` | unchanged |
| the PR | opened, or the error recorded |

`pytest` takes about 12 of its 15 minutes and the fast set 1.4 of 2: the
new tests add at most 60 seconds to the first and 10 to the second. The
grid isn't needed, since no geometry code changes. Run the full `pytest`
on the last change to code or examples, with nothing else running. If only
a time check fails, rerun it once alone.

The run is `done` if every check passes. Otherwise it is `partial`, with
what's left in the summary and `backlog.md` (`notify-jef` has no
`partial`: send `blocked` and say so in the subject). Keep the subject
short.

**Before closing, read the built site as the reader above,** page by page,
pictures included: look at each picture, not only at whether its file
exists. Fix what confuses.

Also required: the end of the run follows `unsupervised-run`, with the
summary in `notes/unsupervised-2026-12-24-docs-site.md`, a copy of this
goal in `notes/goal-2026-12-24-docs-site.md`, and a "For the catalog"
section. The summary opens with the exact commands that build the site and
open it in a browser from a fresh clone, for jef's review, and the pages
that most need his eye. The changelog entry names this goal. Delete every
worktree and scratch directory the run creates, or name each one left and
why.

## Constraints

- **Don't touch `.devcontainer/`, `agentkit.toml` or `.github/`.** The
  PAT can't push workflow changes, by design. If the container lacks a
  system package the docs need, choose a tool that doesn't need it.
- **Out of scope:** R8b (publishing to PyPI, the version, tags); rustdoc
  and Rust `///` docstrings; `DEVELOPMENT.md`; more than one version of
  the site; a custom domain; interactive 3D views; every kernel, mesher
  and STEP item in `backlog.md`.
- No built HTML in the repo, and no `gh-pages` branch.
- The site loads nothing from other servers beyond what furo itself does:
  no analytics, no web fonts.
- Don't change an expectation in the table to make it pass.
- Never amend, force-push, or use a bare `git stash`.
- Stage paths explicitly; no `git commit -am`.

## Hand-off (jef, on the host)

```sh
cp ~/tools/control/dispatch/jef-scad/goal-2026-12-24-docs-site.md ~/projects/jef-scad/goal.md
agentkit up ~/projects/jef-scad
tmux new-window -n jef-scad -c ~/projects/jef-scad "agentkit shell ~/projects/jef-scad -- claude"
```

Then run `/unsupervised-run`. Afterwards:

1. Build the site from the PR's branch in `~/src/jef-scad`, with the
   commands at the top of the summary, and read it.
2. On that branch, move `notes/ci/docs.yml` to
   `.github/workflows/docs.yml`, commit and push. The PR then builds the
   docs in CI. Merge it once CI is green.
3. In the GitHub repo's settings, under Pages, set the source to "GitHub
   Actions". Under Environments, check that `github-pages` allows
   deployments from `main`.

The site goes live when `dev` is merged into `main`, in R8b.
