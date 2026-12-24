# Brief for jefscad: rename it to jef-scad

> From control, 2026-12-23. Three parts:
> 1. jef, on GitHub and the host: rename the repo, move the folders, the
>    PAT and the Claude volume, render and start the new container.
> 2. A `tdd` session in the new container: rename the package, crate,
>    module and docs, in one PR into `dev`.
> 3. jef: the workflow edit if one is needed, green CI, merge.
>
> The brief goes into `~/projects/jef-scad/notes/from-control/` in Part 1;
> the Part 2 session closes it.

## Approval

Approved by jef, 2026-12-23, in a control session. Approval covers this
exact text; a changed brief needs approving again, in a new commit. jef
checked the same day that `jef-scad` is free on PyPI (1a's first check).

## Why

The name should match jef's other packages: `jef-cut` (imported as
`jef_cut`) and the planned `jef-flint` (`jef_flint`). Now is the cheapest
time. R8a is done, nothing is on PyPI, and the release (R8b) registers a
trusted publisher and uploads under whatever name the project has then.

## Decided by jef (record them; don't reopen)

1. **Names:**

   | What | Old | New |
   |---|---|---|
   | GitHub repo | `jefwagner/jefscad` | `jefwagner/jef-scad` |
   | folder, container, `agentkit.toml` name | `jefscad` | `jef-scad` |
   | PyPI package | `jefscad` | `jef-scad` |
   | Python import and `python/` folder | `jefscad` | `jef_scad` |
   | Cargo package | `jefscad` | `jef_scad` |
   | compiled module | `_jefscad` | `_jef_scad` |
   | the name in prose | jefscad | jef-scad |

2. **No compatibility alias.** `import jefscad` stops working.
3. **Names only.** No change to behaviour, the API, the version (0.1.0)
   or any dependency version.
4. **`tests/` is still the contract.** Tests may change names (imports,
   paths, expected strings that contain the name) and nothing else: no
   assertion loosened, no input, tolerance, marker or skip changed.
5. **History keeps the old name:** existing `changelog.md` entries,
   dated and finished notes (`goal-*`, `unsupervised-*`, `checks-*`,
   `*-base.md` and the like), git history, tags and old branches. The
   file names of old notes don't change either.
6. **The old GitHub name is never reused.** A new `jefwagner/jefscad`
   would break GitHub's redirect from the old URLs.

## Part 1: jef, on GitHub and the host

### 1a. Checks first

- `jef-scad` is free on PyPI. Control hasn't checked. If it's taken,
  stop here.
- No session is running in the jefscad container, no PR is open, and
  `git status` is clean and pushed in both `~/projects/jefscad` and
  `~/src/jefscad`.

### 1b. Rename the repo (GitHub)

`https://github.com/jefwagner/jefscad/settings` → **General** →
**Repository name** → `jef-scad` → **Rename**. Then check:

- the branch rules for `dev` and `main` are still there;
- the fine-grained token used by the container now lists
  `jefwagner/jef-scad`, with the same permissions. If the repo is missing
  from the token, add it. Rename the token too if its name says jefscad.

### 1c. Move everything on the host

```sh
# 1. Remove the old container; it is tied to ~/projects/jefscad.
docker ps -a --filter label=devcontainer.local_folder=$HOME/projects/jefscad -q \
  | xargs -r docker rm -f

# 2. Both checkouts, and their remotes.
mv ~/projects/jefscad ~/projects/jef-scad
mv ~/src/jefscad ~/src/jef-scad
git -C ~/projects/jef-scad remote set-url origin https://github.com/jefwagner/jef-scad.git
git -C ~/src/jef-scad remote -v      # then set-url in the form it already uses

# 3. The PAT. agentkit mounts exactly ~/.config/jef/<name>-pat.
#    Do this before `agentkit up`, which creates an empty file if none is there.
mv ~/.config/jef/jefscad-pat ~/.config/jef/jef-scad-pat
ls -l ~/.config/jef/jef-scad-pat     # not empty, mode 600

# 4. Copy the Claude login and session history to the new volume.
#    Optional: skip it, and sign in again with `claude`.
docker volume create jef-scad-claude-config
docker run --rm --user root --entrypoint cp \
  -v jefscad-claude-config:/from:ro -v jef-scad-claude-config:/to \
  agent-base:2026-12-21.2 -a /from/. /to/
```

If you have a host virtual environment for `~/src/jef-scad`, recreate it:
its scripts hold the old path.

### 1d. Render and start

In `~/projects/jef-scad/agentkit.toml`, change only `name = "jefscad"` to
`name = "jef-scad"`. `github_repo` stays out: its default is
`jefwagner/jef-scad`. Then:

```sh
agentkit render ~/projects/jef-scad
git -C ~/projects/jef-scad diff .devcontainer/ agentkit.toml   # names only
mkdir -p ~/projects/jef-scad/notes/from-control
cp ~/tools/control/dispatch/jef-scad/brief-2026-12-23-rename.md \
   ~/projects/jef-scad/notes/from-control/
agentkit up ~/projects/jef-scad
```

`up` shows the whole toml for approval, as for a new repo, because the
key is now `projects/jef-scad`. It should report no drift. If `up` or a
safety check refuses, stop and bring the message to control.

**Keep until Part 3 is done:** the old volume `jefscad-claude-config`.

## Part 2: the rename (`tdd`)

Branch `agent/rename-jef-scad` from `dev` (`0979b59` or later). The
rendered `.devcontainer/` and `agentkit.toml` from Part 1 are uncommitted
in the working tree; they are the first commit.

**Suggested items, one commit each** (the planning session may re-split):

1. **The base, then the container.** Record on the unchanged code: the
   `cargo test`, `pytest` and `pytest -m grid` counts and the collected
   test ids. Then commit the render and `agentkit.toml`, after checking
   that the diff is only names. Check access: `git push --dry-run` works
   for the new branch, and `gh repo view` names `jefwagner/jef-scad`.
2. **The code.** Everything has to change together to build:
   - `git mv python/jefscad python/jef_scad`, the stub `_jefscad.pyi` →
     `_jef_scad.pyi`, `Cargo.toml`, `pyproject.toml` (package name,
     maturin's module name, project URLs, the `viewer` extra's name in
     messages), and the `#[pymodule]` name in `src/`;
   - imports in `tests/`, `examples/` (notebooks included) and `scripts/`;
     `scripts/smoke_wheel.py` checks for the new name;
   - **names in output:** STEP headers, error messages, cache or temporary
     paths, environment variables. Show jef each one that a user could
     see. One stored in a file or a setting on someone's machine is a
     question for jef;
   - `Cargo.lock` and `uv.lock`, regenerated with no version changed;
   - `THIRD-PARTY-LICENSES`, if it names the package.
3. **The docs.** `README.md`, `AGENTS.md`, `spec/`, `backlog.md`,
   `todo.md`, and the live notes (`notes/README.md`,
   `notes/remaining-work.md` and others that describe the present). In
   `AGENTS.md`, include the remote, the PAT path, the Claude volume and
   jef's host clone. The wiki path there stays
   `~/wiki/projects/jefscad/`: control owns the wiki, and those old
   pages aren't moving.
4. **Close** (`close-chunk`).

**Clear out the old package before trusting any test.** `git mv` leaves
ignored files behind, so `python/jefscad/` may survive with an old
`_jefscad*.so` in it, and `.venv` still has the old package installed.
Either could let a missed `import jefscad` pass. List what is left in
`python/jefscad/` and show jef before deleting it; uninstall `jefscad`
from `.venv`; then rebuild with `maturin develop --features
extension-module`.

**The CI workflow.** The PAT can't push changes under `.github/`, by
design. Don't edit `.github/workflows/wheels.yml` or work around this.
Search it for the old name. If it's there, give jef the exact edit in
the session and in the PR body; it's Part 3's first step.

**The PR:** push the branch and open one PR into `dev` with `gh pr
create`. Never merge it.

## Part 3: jef

1. If the session found the old name in `wheels.yml`: in `~/src/jef-scad`,
   check out `agent/rename-jef-scad`, make the edit, commit and push.
2. CI is green on the PR: five wheels, the sdist and the fast set.
3. Merge with a merge commit, then pull `dev` in `~/src/jef-scad`.
4. Tell control, which checks the snapshot and updates the catalog.
5. Tidy, once the new container has worked for a few days:
   `docker volume rm jefscad-claude-config`, and the old state in
   `~/.local/state/agentkit/{approved,rendered}/projects/jefscad` and
   `~/.local/state/agentd/outbox/jefscad`. Look in the outbox's `new/`
   for unsent mail first.

## Definition of done

| Check | Expect |
|---|---|
| `cargo test --release` | the base's counts (281 passed, 2 ignored on 2026-12-22) |
| clippy with `-D warnings`, `cargo fmt --check` | clean |
| `pytest` | the base's test ids and results (3700 passed, 23 skipped) |
| `pytest -m grid` | the base's results (8383 passed, 5 xfailed) |
| `git diff <base> -- tests/` | names only |
| lock files | no dependency version changed |
| in the container, `import jefscad` | `ModuleNotFoundError` |
| the wheel | `jef_scad-0.1.0-cp312-abi3-….whl`; `scripts/smoke_wheel.py` passes on it |
| `git grep -il jefscad`, and `git ls-files` for file names | only history (decision 5), the wiki path, and `wheels.yml` until Part 3; the session shows jef the list |
| CI on the PR | green on all five platforms |

Don't change an expectation in the table to make it pass. If a count
differs from the base, stop and show jef.

## Not in this brief

- The release: the version, tags, trusted publishing and the upload are
  R8b's. So are the sdist's contents and keeping `THIRD-PARTY-LICENSES`
  current.
- The API and spec warts in `backlog.md`, and jef-cut's `_core` module
  name, which jef-scad doesn't copy.
- Mentions of jefscad in other repos. They are prose, and each is fixed
  when that file is next edited.
- The wiki card. Control moves it after the merge.

## Contracts touched

- The repo's identity in the estate: `jefwagner/jef-scad`,
  `~/projects/jef-scad`, `~/src/jef-scad`, the snapshot path
  `projects/jef-scad`, and the outbox `jef-scad`.
- agentkit's rules: `name` equals the folder name, and the PAT is
  `~/.config/jef/<name>-pat`.
- The public Python import, before its first release.

## Report back

Control reads this from the snapshot (`projects/jef-scad`):

1. `changelog.md`'s entry names `brief-2026-12-23-rename.md`, and the
   same commit deletes `notes/from-control/`.
2. `agentkit.toml` says `name = "jef-scad"`, and the PR is merged into
   `dev`.
3. jef tells control that the branch rules survived the rename and CI was
   green; the snapshot shows neither.

## Hand-off (jef, on the host)

Part 1 above, ending with `agentkit up ~/projects/jef-scad`. Then:

```sh
agentkit shell ~/projects/jef-scad -- claude
```

Run `/tdd-plan`, pointing it at
`notes/from-control/brief-2026-12-23-rename.md`, Part 2.
