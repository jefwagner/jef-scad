# AGENTS.md — jef-scad

## Project summary

**jef-scad** is a code-based solid-modelling language for constructive solid
geometry: an analytic boundary-representation (b-rep) kernel in Rust, exposed
to Python through maturin + PyO3. CSG is authored in Python (primitives,
`Path2D` extrusions and revolutions, transforms, union / intersection /
difference) and compiled to a b-rep that is meshed only at export time. It
targets three OpenSCAD pain points: faceting fixed at creation time, no STEP
export, and slivers from coincident faces.

It exists to produce one concrete deliverable, and that is the minimum viable
product: a 3D-printable D&D die, a convex polytope with a font glyph (or a
short string) engraved into each face. The cuboid with one glyph-engraved face
that this aim started from is out of date. The polytope workflow is in the
tree (`convex_hull`, `jef_scad.dice.engrave_labels`,
`examples/dice-polytope.py`, `tests/test_dice_polytope_workflow.py`); making it
robust for real dice is the current measure of whether the kernel works. The
surface and boolean coverage beyond what dice need is in service of that.

The design rests on keeping primitives analytic until export: a circle stays
a circle (or an exact ellipse under non-uniform scale), mesh smoothness is a
mesh-time parameter, and the surface taxonomy maps onto STEP's native entities
(`Node.export_step` writes AP242). Booleans (splitting, coincidence,
classification, shell reassembly) are the risk concentration, so their parts
are built and tested standalone first. The Python API is value-based: `Node`
and `Path2D` are immutable handles over a hidden append-only arena. `spec/` is
the normative design; start at `spec/index.md`.

**Status (2026-12-25): 0.1.0, a beta, is on PyPI** (`pip install jef-scad`; tag `v0.1.0` on
`main`), and the docs site is live at `https://jefwagner.github.io/jef-scad/`. **Next: plan
0.1.1**, starting with `backlog.md`. The code is the agent-built rewrite formerly called jefscad2, absorbed as the
primary line on 2026-12-12 and renamed `jefscad`, then jef-scad on 2026-12-24; the
hand-written v1 is at the tag `archive/v1`. About 42k lines of Rust; `cargo test` 294 passed / 2 ignored,
`pytest` 4111 passed, 25 skipped, 0 xfailed, 0 failed. Planar, curved and
coincident booleans, revolve and torus, STEP export, booleans between parallel
ruled walls, curved extrusion walls against cylinders, cones, spheres and each
other, a torus against any plane, and non-uniform scale of every primitive the
grid uses work (`notes/state-2026-12.md`): a sphere, cone or ring torus under
any affine map is an ellipsoid, elliptic cone or elliptic torus, the
constrained rational NURBS surface kind (`spec/geometry.md` §3.8); one map's
images of coaxial revolved surfaces meet in exact ellipses; an elliptic torus
against any other curved surface is a named error. **The dice MVP is
print-ready:** every die of the standard set, d4–d20 and d100, regular and
oblique, engraves single- and multi-digit labels into a correct solid, a real d4
carries a number per vertex, and `dice.print_mesh` refines the mesh for printing
(`notes/dice-2026-12-print-ready.md`). Angles are radians at every public
boundary. OCP, the OpenCascade kernel, reads every part of the STEP corpus back
as a valid solid of exact volume; curved × curved edges export as
`INTERSECTION_CURVE`s, the NURBS surfaces as rational B-spline surfaces, and every
edge carries a pcurve on each of its faces, which OCP uses; each file declares
the kernel's real vertex snap as its uncertainty. **The geometry
grid measures the kernel** (`tests/test_grid.py`, `notes/grid-2026-12.md`): 16
shapes × 4 ops × 7 placements × 3 transforms, 8388 cells, each read back
through OCP, checked by closed forms and inclusion–exclusion, and meshed
watertight, manifold and outward. No crash or broken file; out-of-matrix cells
all give a named error. 8387 of 8388 cells pass. **Clear overlaps inside the
beta's supported matrix all pass, 1956 of 1956** (the beta's 100% bar), and
**other placements 3497 of 3498**, past the beta's ≥95% gate. The one
failing cell (mapped revolves whose walls coincide, `equal-radii:scale`) is a
strict xfail in `tests/grid_xfail.toml` naming backlog G-6. **Shapes that
line up at round numbers work too:** shared edges, rims, corners and points of contact (a ball on
a rod's end, a cylinder that just fits a box). A survey of plain shapes at default positions
(`tests/first_try_survey.py`, `notes/first-try-survey-2026-12.md`) has 588 of 588 right and, with
the round ones turned, 764 of 764; 1600 random models of eight such contacts
(`tests/shared_edge_sweep.py`, `notes/shared-edges-sweeps.md`), 6397 of 6400 results. What is left
is in `backlog.md` and the README's limits. The beta's gates, R1–R8b, are all done
(`notes/remaining-work.md`, "Beta release"). **The package:** MIT
(`LICENSE`), the linked crates' notices (`THIRD-PARTY-LICENSES`), no required
dependencies (the notebook viewers are the `viewer` extra), and one `cp312-abi3` wheel
per platform, which `scripts/smoke_wheel.py` checks in a clean venv. The sdist holds only
the source, the tests and what building needs. CI builds and
checks them on five platforms, on every pull request into `dev`; a tag `v<version>` on `main` publishes what CI built, once jef
approves (`notes/releasing.md`). **The docs:** `README.md` (install, a quickstart that
`tests/test_readme.py` runs, the supported matrix; PyPI's long description) and a
hand-written stub, `python/jef_scad/_jef_scad.pyi` with `py.typed`, whose docstrings
editors show and which `mypy.stubtest` checks against the module. **The docs site** is in
`docs/`: tutorials, guides and an API reference made from the stub, whose examples all run
as tests. It is published when `dev` is merged into `main`,
by `.github/workflows/docs.yml`. **Sloped parts on flush unions work** (a rib in the corner of two
united boxes, in any order; `notes/flush-unions.md`): of 3000 random flat-faced models
(`tests/flush_union_sweep.py`), 17,993 of 18,000 results are right and none is wrong without an error (10,400
and 7 before). Every letter of the test font up to U+024F is a solid too, but for 15 that the font
draws as overlapping outlines, a named error. The G-6 flush-faces run (2026-12-19) made flush and stacked faces with
curved outlines resolve from the operands' exact curves (coplanar rims split where
they cross, flush Bézier rims, stacked rings, shared corners) and coincident
quadratic and cubic walls one surface (`notes/unsupervised-2026-12-19-g6-flush-faces.md`);
earlier runs: the mesher causes (G-8), STEP pcurves (G-5), gap 4 (the ellipsoid,
elliptic cone and torus), R2, R3, gaps 1 and 2, the grid mesh check; see
`changelog.md`.

## System layout

- `agentkit.toml` — this container's setup, with the extras `python-notebook`,
  `rust` and `gh`. `.devcontainer/` is generated from
  it by `agentkit render` and is never edited by hand. The container starts
  with `agentkit up` and is entered with `agentkit shell` (`-- claude` or
  `-- pi` to start an agent). Git pushes through
  `.devcontainer/git-askpass.sh` with the repo-scoped PAT; Claude Code's login
  lives in the volume `jef-scad-claude-config`.
- `spec/` — the normative design. Start at `spec/index.md`; the module map
  is there.
- `Cargo.toml` + `src/` — one Rust crate (`jef_scad`, lib `_jef_scad`).
  `python/jef_scad/` is the thin Python package, `tests/` the black-box
  acceptance tests, `examples/` the dice scripts and notebooks. The test
  font is vendored at `tests/data/DejaVuSans.ttf` with a licence note.
- `docs/` — the documentation site (Sphinx, furo, MyST; the `docs` dependency group).
  `docs/README.md` says how to build it and write an example; `notes/docs-site-tools.md` why
  these tools. Never commit built HTML or a picture of a part.
- `.github/workflows/docs.yml` — builds it on pull requests into `dev`, and publishes it from `main`.
- `scripts/smoke_wheel.py` — installs a built wheel in a clean venv and checks it.
- `scripts/check_release.py` — checks a release's versions, tag, branch and files before the upload.
- `LICENSE`, `THIRD-PARTY-LICENSES` — both ship in the wheel and the sdist;
  `notes/third-party-licenses.md` says how the second was made. Update it when
  `Cargo.lock` or the Rust toolchain that builds the wheels changes;
  `tests/test_third_party_licenses.py` fails until you do.
- `.github/workflows/wheels.yml` — CI, on pull requests into `dev`: the five wheels and
  the sdist, smoke-tested, and the fast test set; the full suites by manual dispatch.
  It publishes nothing itself.
- `.github/workflows/release.yml` — publishes: a tag `v<version>` on `main` to PyPI, after jef's
  approval; a run started by hand to TestPyPI. It calls `wheels.yml` for the files.
  `notes/releasing.md` is the guide. PyPI trusts it by its filename: don't rename it.
- Only jef can change the workflows: the agents' PAT has no Workflows permission. Drafts go in
  `notes/ci/`.
- `notes/` — working notes, run reports, coverage matrices
  (`notes/coverage/`) and design records (`design-decisions.md`,
  `spec-decisions.md`). `notes/remaining-work.md` is the roadmap.
- `todo.md`, `backlog.md`, `changelog.md` — session items, parked ideas,
  milestones. `backlog.md` holds open entries only; closed ones move, whole, to
  `notes/backlog-closed-2026-12.md`.
- `goal.md` — the prompt for an unsupervised run; only exists while one is
  underway or recently completed.

## Build and test

```bash
cargo check
cargo test                   # Rust unit + integration tests
cargo clippy
cargo fmt --check
maturin develop --features extension-module   # rebuild + install the extension (release profile)
pytest -m "not slow and not grid"   # the fast set (~1.5 min; bar 2 min): a test from every file
pytest -v                    # Python acceptance tests (~13 min; bar 15 min), with the grid's sample
pytest -m grid               # the full geometry grid, 8388 cells, meshed (~7.5 min; bar 15 min)
uv sync --group docs         # the site's tools (all groups: add --all-groups), then build it, output outside the repo:
sphinx-build -W --keep-going -j auto -d /tmp/docs/doctrees docs /tmp/docs/html   # ~40 s; open /tmp/docs/html/index.html
pytest tests/test_docs_examples.py tests/test_docs_site.py   # every example; the site and its reference (skips without the group)
pytest tests/test_stubs.py   # the .pyi stub against the module (mypy.stubtest; mypy is in the dev group)
maturin build --release --out /tmp/dist   # the wheel; then its smoke test, on a Python with ensurepip (the container's has none):
uv run --no-project --managed-python --python 3.12 scripts/smoke_wheel.py /tmp/dist/*.whl
uv run python examples/dice.py --font tests/data/DejaVuSans.ttf --char A --out /tmp/a.stl
```

The geometry grid (`tests/test_grid.py`, `notes/grid-2026-12.md`) runs each
group of cells in worker subprocesses and reads every result back through OCP.
Its failing cells are strict xfails in `tests/grid_xfail.toml`, one line each
with what it waits on: when work makes a cell pass, delete its line. From
`tests/`: `python grid_runner.py report` prints the counts from that file;
`python grid_runner.py run --all --out /tmp/g.json` then `propose /tmp/g.json`
lists cells that changed.

The `slow` marker only leaves a test out of the fast set; the default run and the grid
run are the bar for a change. Mark a new test function `slow` if its cases together take
over about 2 s. In a worktree, set `UV_PROJECT_ENVIRONMENT=$PWD/.venv` before any `uv`
command: the container points it at the main checkout's venv.

**After pulling the rename (2026-12-24),** clean up an older checkout: `git pull` leaves the
ignored build files behind, so delete `python/jefscad/`, run `uv pip uninstall jefscad`, and
rebuild. Until then `import jefscad` still succeeds and can hide a missed rename.

The Python API's types are the hand-written `python/jef_scad/_jef_scad.pyi`
(`spec/python-api.md` §9): a change to an exported name, signature or class goes into
the stub in the same commit, or `tests/test_stubs.py` fails. `README.md`'s Python
blocks are run by `tests/test_readme.py`.

`pyproject.toml` and `uv.lock` are tracked, so a fresh clone is reproducible.

The sdist's contents are set by `[tool.maturin] exclude` in `pyproject.toml`.
`tests/test_sdist.py` checks its top level against an exact list, so a new top-level file
in the repo, even an untracked one, fails there until it is excluded or added to the list.

## Modes of work

The modes and their rules come from the global instructions and the skills:
`pair`, `tdd-plan` then `tdd-implement`, `unsupervised-goal` then
`unsupervised-run`. The default is **pair**; all three are allowed here when
jef says so.

## What this repo adds

- **Read-only checks:** `cargo check`, `cargo test`, `cargo clippy`,
  `cargo fmt --check`, `pytest -v`. `maturin develop` reinstalls the
  extension into `.venv`, so in pair mode it needs approval.
- **`tests/` is the contract.** Inline Rust unit tests may be rewritten in a
  refactor; the acceptance tests in `tests/` may not. If a refactor seems to
  need one changed, the public contract is changing — say so explicitly.
- **Unsupervised work** branches from `dev`, onto `agent/<date>-<slug>`, and
  is pushed there — never merged, never pushed to `dev` or `main`.
- **Budget.** pi's OpenRouter spend is checked with
  `uv run ~/tools/spend.py --cap <cap>`. Claude Code runs on jef's plan, where
  dollars aren't observable, so `goal.md` also sets countable limits: ordered
  steps each ending green and committed, a maximum commit count, a wall-clock
  limit, and a stall rule (two failed attempts at one sub-problem → record it
  in `notes/` and move on or stop). If a usage-limit message appears, stop
  new work and commit.

## Git

- Remote: `jefwagner/jef-scad` over HTTPS. Pushes use the repo-scoped PAT at
  `~/.config/jef/jef-scad-pat` through the container's askpass; never put a
  token in a URL.
- `dev` is the primary branch; `main` holds releases. Both are protected
  (no force-push), and that binds jef too.
- Work goes on `agent/<desc>` branches and reaches `dev` by a PR. Never
  commit to `dev` directly. An unsupervised run opens its own PR with `gh`
  (`gh pr create`, into `dev`), through agent-kit's wrapper, which supplies
  the repo's PAT for each call (the PAT needs *Pull requests: read and
  write*); jef reviews and merges it. Agents never merge (the wrapper refuses
  `gh pr merge`) and never run `gh auth`.
- Commit style: a short summary line, then a body saying what and why.
- **jef's host clone.** On the host, jef does his own git and test work in a
  separate clone, `~/src/jef-scad`, never in this working tree
  (`~/projects/jef-scad`), which the container can write. Agent work reaches
  his clone only as a pushed branch he has reviewed. So nothing in `.git/`
  here (hooks, config) ever runs on the host, and a change is "done" when it
  is pushed, not when it is in this working tree. Why: agent-kit's
  `SECURITY.md`, "jef's host practice".

## Wiki

`~/wiki/` is mounted read-only; `~/wiki/projects/jefscad/` has the project's
pages and `~/wiki/kb/` the fundamentals (b-rep, CSG, NURBS). Those pages were
written against v1: where they disagree with `spec/` or the code, say so rather
than silently picking one. Never write to `~/wiki/`. Knowledge goes in
`notes/`, `changelog.md` and the Project summary.
