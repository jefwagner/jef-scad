# todo

**Session goal: release jef-scad 0.1.0 on PyPI (R8b).** `pip install jef-scad` works on all five
platforms, and the docs site is live. Planned with jef 2026-12-25.

Items 1–3 are one PR into `dev`; item 4 is a second, after the upload.

- [x] **1. Make the README true on release day, so that the PyPI page is right.** It can't be edited
      after the upload. Remove "not yet on PyPI" and "From the beta release on"; the docs site
      includes the same text.
      Done when a test refuses such phrases, and the README and docs tests pass.
- [x] **2. Draft `release.yml`, so that a tag `v0.1.0` on `main` publishes to PyPI.** It reuses the
      jobs of `wheels.yml` (which needs a `workflow_call` trigger) and uploads exactly the files
      those jobs tested, by trusted publishing, with no stored token.
      - It stops if the tag isn't the version in `pyproject.toml` and `Cargo.toml`, if the commit
        isn't on `main`, or if there aren't five wheels and one sdist.
      - Started by hand, it uploads to TestPyPI instead.
      - Both files go in `notes/ci/`: agents can't push to `.github/`, so jef installs them.

      Done when `actionlint` is clean and the checks are tested locally.
- [x] **3. Write `notes/releasing.md`, so that this and later releases follow one list.** jef's steps
      below, how to check the published package, and what to do if one is bad (yank it, then
      release 0.1.1).
- [ ] **4. After the upload: check the release and close the chunk.** Install from PyPI in a clean
      environment and run the smoke test and the README's quickstart. Then `changelog.md`,
      `AGENTS.md`'s status and `notes/remaining-work.md`.

## jef's steps, between items 3 and 4

The details, with commands, are in `notes/releasing.md`.

1. PyPI and TestPyPI: an account with 2FA on each, and a pending publisher for the project
   `jef-scad` (`jefwagner/jef-scad`, workflow `release.yml`, environment `pypi` or `testpypi`).
   It doesn't reserve the name. Can be done now.
2. GitHub: create the environments `pypi` (with jef's approval required) and `testpypi`. Check that
   Pages' source is "GitHub Actions". Can be done now.
3. Install the two workflow files, and merge the PR into `dev`.
4. Open a PR from `dev` into `main` and merge it. The site goes live: look at it.
5. Rehearse: run `release` by hand from `main`, and install the result from TestPyPI.
6. Tag `v0.1.0` on `main`, push the tag, and approve the upload.
7. Make the GitHub release by hand, from the changelog.

## Decided

- Rehearse on TestPyPI first: PyPI never accepts the same file twice.
- The GitHub release is made by hand; the workflow only publishes the package.
- The backlog is left for the 0.1.1 planning session; nothing in it blocks 0.1.0.
