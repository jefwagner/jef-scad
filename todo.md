# todo

Goal: rename jefscad to jef-scad, names only, in one PR into `dev` from
`agent/rename-jef-scad`. This is Part 2 of
`notes/from-control/brief-2026-12-23-rename.md`, whose "Decided by jef" and "Definition
of done" apply to every item. If a count differs from the base, stop and show jef.

- [x] **1. Record the base and commit the container's new name**, so that the rename has
      something to be compared with.
  - On the unchanged code, `notes/rename-base.md` records the counts of `cargo test
    --release`, `pytest` and `pytest -m grid`, and the collected test IDs.
  - The same commit holds the render and `agentkit.toml` (diff checked: names only), this
    file, and the brief, which item 4 deletes.
  - `git push --dry-run` works for the branch, and `gh repo view` names
    `jefwagner/jef-scad`.
- [x] **2. Rename the code**, so that it builds, installs and passes only as `jef_scad`.
  - Package folder, stub, `Cargo.toml`, `pyproject.toml`, `#[pymodule]` and the pyclass
    module names, `tests/`, `examples/` (`jefscad-examples.py` becomes
    `jef-scad-examples.py`), `scripts/smoke_wheel.py`, `THIRD-PARTY-LICENSES`, both
    lock files with no dependency version changed, and `README.md`, whose code and links
    `tests/test_readme.py` checks (moved here from item 3, agreed by jef).
  - Names in output become `jef-scad`: the STEP header and default product name, the
    binary STL header, ASCII STL's `solid` and `endsolid` lines, and the viewers'
    messages, with the install hint `pip install "jef-scad[viewer]"`.
  - The Rust error type `JefscadError` becomes `JefScadError`.
  - Before trusting any test: list what is left in `python/jefscad/` and **stop for jef's
    OK to delete it**. Remove the whole folder (left behind, it still imports as an empty
    namespace package), uninstall `jefscad` from `.venv`, and rebuild.
  - Done when the brief's checks pass: `cargo test --release`, clippy, fmt, `pytest`,
    `pytest -m grid`, `import jefscad` raising `ModuleNotFoundError`, and the smoke test
    on the built wheel. `git diff <base> -- tests/` is names only.
  - One test ID may differ from the base, agreed by jef:
    `test_jefscad_reexports_resolve_in_the_stub` becomes
    `test_jef_scad_reexports_resolve_in_the_stub`.
- [ ] **3. Rename the docs**, so that they describe the present.
  - `AGENTS.md`, `spec/` (with `JefScadError`), `backlog.md`, and the live
    notes: `README`, `remaining-work`, `grid-2026-12`, `step-validation`, `viewer-plan`
    and `tolerance-audit`. All other notes are history and stay as they are, including
    the `probes-2026-12/` scripts.
  - `AGENTS.md` gets the new remote, PAT path, Claude volume and host clone. The wiki path
    stays `~/wiki/projects/jefscad/`. Its abi3 cleanup paragraph is replaced: after
    pulling the rename, delete `python/jefscad/` and uninstall `jefscad`.
  - Done when the fast test set passes, and jef has seen every remaining match of
    `git grep -il jefscad` and of the file names: only history, the wiki path and
    `wheels.yml`.
- [ ] **4. Close the chunk and open the PR** (`close-chunk`).
  - The changelog entry names `brief-2026-12-23-rename.md`, and the same commit deletes
    `notes/from-control/`.
  - Push, then `gh pr create` into `dev`; never merge. The PR body gives jef's Part 3 edits
    to `.github/workflows/wheels.yml`, which agents can't push: line 54,
    `dist/jefscad-*` → `dist/jef_scad-*` (the wheel jobs fail until then), and line 121,
    the step title, `jefscad` → `jef-scad`.

Not in this chunk: the release, and triaging the backlog's ticked entries. Both belong to
the R8b planning session.
