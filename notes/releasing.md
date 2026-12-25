# Releasing jef-scad

How a version gets to PyPI. 0.1.0 was released this way on 2026-12-25; replace `0.1.0` with the
version.
jef does the steps on GitHub and PyPI: agents can't push workflows, merge or approve.

A pushed tag `v0.1.0` starts `.github/workflows/release.yml`. It checks the commit, builds and
tests the wheels with `wheels.yml`, checks the files, waits for jef's approval, and uploads them to
PyPI. Started by hand, the same workflow is a rehearsal and uploads to TestPyPI.

**PyPI never takes a different file under a used filename,** even after the first is deleted. So
rehearse first, and look before approving.

## One-time setup

**Trusted publishers.** PyPI and TestPyPI are separate sites, each with its own account and 2FA.
Each trusts one workflow file in one environment; there is no token.

| Field | PyPI | TestPyPI |
|---|---|---|
| Project name | `jef-scad` | `jef-scad` |
| Owner, repository | `jefwagner`, `jef-scad` | `jefwagner`, `jef-scad` |
| Workflow name | `release.yml` | `release.yml` |
| Environment name | `pypi` | `testpypi` |

- Before a project's first upload this is a *pending* publisher, on the account's Publishing page.
  It doesn't reserve the name. The first upload creates the project and makes it a normal one.
- Renaming `release.yml` or an environment breaks publishing until both sites are changed too.

**GitHub,** in Settings:

- Environments > `pypi`: **Required reviewers** ticked, with jef; "Prevent self-review" off;
  deployment limited to tags `v*`. Without a reviewer, a pushed tag uploads without asking.
- Environments > `testpypi`: no rules.
- Pages > Source: "GitHub Actions".

**The workflow files.** When `notes/ci/` holds drafts, install them on the release branch, so that
the PR's CI runs with them:

```sh
git mv -f notes/ci/release.yml notes/ci/wheels.yml .github/workflows/
git commit -m "Install the release workflow" && git push
```

## Before the release

1. **Set the version.** 0.1.0 is already set. For a later one, change:
   - `pyproject.toml` and `Cargo.toml` (a test compares them);
   - `Cargo.lock` and `uv.lock`: run `cargo check`, then `uv lock`, and see that only this
     package's version changed;
   - `tests/test_smoke.py`, which expects the exact version;
   - the example in `python/jef_scad/_jef_scad.pyi`, if you like.
2. **Read the README as a PyPI visitor.** The page can't be edited after the upload.
3. **Check `changelog.md`:** the GitHub release is written from it.

## Release

1. **Merge the release PR into `dev`,** with its CI green.
2. **Open a PR from `dev` into `main`, and merge it with a merge commit,** not a squash or a rebase:
   those give `main` commits that `dev` doesn't have, and the next release PR then conflicts.
3. **Look at the site:** the `docs` workflow publishes it from `main`, to
   <https://jefwagner.github.io/jef-scad/>. The README's links into the repo also work from now on.
4. **Rehearse.** Actions > release > Run workflow, and choose **branch `main`** (GitHub offers
   `dev`). It runs the full suites too. Then install the result:

   ```sh
   python3.12 -m venv /tmp/rehearsal
   /tmp/rehearsal/bin/pip install --index-url https://test.pypi.org/simple/ jef-scad==0.1.0
   /tmp/rehearsal/bin/python -c "import jef_scad; print(jef_scad.__version__)"
   ```

   Look at <https://test.pypi.org/project/jef-scad/> as well: it shows the README as PyPI will.
   A second rehearsal of the same version runs everything, but TestPyPI keeps the first files.
5. **Tag `main`:**

   ```sh
   git switch main && git pull
   git log -1                     # the commit that was rehearsed
   git tag -a v0.1.0 -m "jef-scad 0.1.0"
   git push origin v0.1.0
   ```

6. **Approve the upload.** The run stops at "upload to PyPI". See that every other job is green,
   then Review deployments > `pypi` > Approve and deploy.
7. **Check the published package** (below).
8. **Make the GitHub release:** Releases > Draft a new release, choose the tag `v0.1.0`, and write
   the text from `changelog.md`.

## Check the published package

In a checkout of the tag, with Python 3.12 or later:

```sh
python3.12 -m venv /tmp/released
/tmp/released/bin/pip download jef-scad==0.1.0 --no-deps --only-binary :all: --dest /tmp/released-wheel
python3.12 scripts/smoke_wheel.py /tmp/released-wheel/*.whl
/tmp/released/bin/pip install jef-scad==0.1.0 pytest
/tmp/released/bin/python -m pytest -p no:cacheprovider tests/test_readme.py   # the quickstart
```

On <https://pypi.org/project/jef-scad/>: the text and the links, and under "Download files" one
sdist and five wheels. A new version can take a few minutes to reach `pip`.

## If something goes wrong

- **A check, a build or a test fails.** Nothing was uploaded. If it was chance (a runner that
  died), use "Re-run failed jobs". Otherwise fix it through `dev` and `main`, then move the tag:

  ```sh
  git tag -d v0.1.0 && git push origin --delete v0.1.0      # only while nothing is on PyPI
  ```

  and tag the new commit as in step 5.
- **The upload fails.** Look at PyPI first. With no files there, fix the cause (usually a publisher
  field or the environment's name) and re-run the failed job. With some of the files there, re-run
  only that job: it uploads the same build, and PyPI accepts a file it already has if it is
  identical. Don't start a new run for this: its files would differ, and PyPI would refuse them.
  If the upload can't be completed, yank the version and release the next.
- **A bad release is out.** Yank it: PyPI > the project > Manage > Releases > Options > Yank. `pip`
  then skips it unless a user asks for that exact version. Then release 0.1.1. Don't delete the
  release: its filenames stay used, and installs that pin it break. Never move a tag that is on
  PyPI.
