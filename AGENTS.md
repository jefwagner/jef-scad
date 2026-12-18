# AGENTS.md — jefscad

## Project summary

**jefscad** is a code-based solid-modelling language for constructive solid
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
tree (`convex_hull`, `jefscad.dice.engrave_labels`,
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

**Status (2026-12-18, after the grid mesh check):** the code is the
agent-built rewrite formerly called jefscad2, absorbed as the primary line on
2026-12-12 and renamed `jefscad`; the hand-written v1 is at the tag
`archive/v1`. About 35k lines of Rust; `cargo test` 254 passed / 2 ignored,
`pytest` 3199 passed, 32 skipped, 47 xfailed, 0 failed. Planar, curved and coincident booleans, revolve and torus,
non-uniform scale of boxes and cylinders, STEP export, booleans between
parallel ruled walls, curved extrusion walls against cylinders, cones,
spheres and each other, and a torus against any plane work (`notes/state-2026-12.md`). **The dice MVP is
print-ready:** every die of the standard set, d4–d20 and d100, regular and
oblique, engraves single- and multi-digit labels into a correct solid, a real
d4 carries a number per vertex, and `dice.print_mesh` refines the mesh for
printing (`notes/dice-2026-12-print-ready.md`). Angles are radians at every
public boundary. OCP, the OpenCascade kernel, reads every part of the STEP
corpus back as a valid solid of exact volume; curved × curved edges export as
`INTERSECTION_CURVE`s; each file declares the kernel's real vertex snap as its
uncertainty. **The geometry grid measures the kernel** (`tests/test_grid.py`,
`notes/grid-2026-12.md`): 16 shapes × 4 ops × 7 placements × 3 transforms,
8388 cells, each read back through OCP and checked by closed forms and
inclusion–exclusion, and since 2026-12-18 meshed: every non-empty result must
mesh watertight, manifold and outward. No crash or broken file; out-of-matrix
cells all give a named error. Clear overlaps inside the beta's supported matrix
pass 1442 of 1956 (73.7%; 98.2% without gap 4's cells): 488 failures wait on
gap 4, 24 are OCP's sphere volumes (G-5), and 2 don't mesh (G-8). The kernel
bugs G-1 to G-4 are fixed and R2's, R3's and gaps 1 and 2's cells pass
(2026-12-18: 6413 of 8388). Other placements pass 58.2%. Every failing cell is a strict xfail in
`tests/grid_xfail.toml` naming what it waits on. R4's coincident cases pass
(`tests/test_coincident_r4.py`). Next (`notes/remaining-work.md`, "Beta
release"): a beta on PyPI, gated on R1–R8b; R1–R6 and gap 5 are done,
and so are the grid's G-1 to G-4 and gaps 1 and 2. R2: results that touch along a curve are
split into manifold solids sharing geometry, not topology, with a named
"non-manifold result" fallback (`spec/boolean-ops.md` §7.5). R3 (2026-12-17):
tangent contacts are section edges, so internally tangent cylinders mesh, and
a section ends at a cone's apex (`notes/unsupervised-2026-12-17-r3-tangency.md`).
Gap 1 (2026-12-17): arc, elliptical, quadratic and cubic walls are marched
against crossing cylinders, cones, spheres and crossing walls; extrusion × torus
stays a named error (`notes/unsupervised-2026-12-17-gap1-extrusion.md`).
Gap 2 (2026-12-17): a plane tilted against a torus is marched, the special
planes (bitangent, tangent along a parallel or at a point) included; a torus
against a non-coaxial quadric stays a named error
(`notes/unsupervised-2026-12-17-gap2-torus-plane.md`).
The grid mesh check (2026-12-18, order item 8a, partial): 37 cells exported but
didn't mesh; 35 are fixed (a planar loop pinched at a point, slit loops, S-shaped
cubic edges), 2 clear cells are left on G-8
(`notes/unsupervised-2026-12-18-grid-mesh-check.md`).
Next: G-8's last cause, gap 4, docs (R7), CI wheels (R8a) and the release.

## System layout

- `agentkit.toml` — this container's setup. `.devcontainer/` is generated from
  it by `agentkit render` and is never edited by hand. The container starts
  with `agentkit up` and is entered with `agentkit shell` (`-- claude` or
  `-- pi` to start an agent). Git pushes through
  `.devcontainer/git-askpass.sh` with the repo-scoped PAT; Claude Code's login
  lives in the volume `jefscad-claude-config`.
- `spec/` — the normative design. Start at `spec/index.md`; the module map
  is there.
- `Cargo.toml` + `src/` — one Rust crate (`jefscad`, lib `_jefscad`).
  `python/jefscad/` is the thin Python package, `tests/` the black-box
  acceptance tests, `examples/` the dice scripts and notebooks. The test
  font is vendored at `tests/data/DejaVuSans.ttf` with a licence note.
- `notes/` — working notes, run reports, coverage matrices
  (`notes/coverage/`) and design records (`design-decisions.md`,
  `spec-decisions.md`). `notes/remaining-work.md` is the roadmap.
- `todo.md`, `backlog.md`, `changelog.md` — session items, parked ideas,
  milestones.
- `goal.md` — the prompt for an unsupervised run; only exists while one is
  underway or recently completed.

## Build and test

```bash
cargo check
cargo test                   # Rust unit + integration tests
cargo clippy
cargo fmt --check
maturin develop --features extension-module   # rebuild + install the extension (release profile)
pytest -v                    # Python acceptance tests (~10 min; bar 15 min), with the grid's sample
pytest -m grid               # the full geometry grid, 8388 cells, meshed (~8.5 min; bar 15 min)
uv run python examples/dice.py --font tests/data/DejaVuSans.ttf --char A --out /tmp/a.stl
```

The geometry grid (`tests/test_grid.py`, `notes/grid-2026-12.md`) runs each
group of cells in worker subprocesses and reads every result back through OCP.
Its failing cells are strict xfails in `tests/grid_xfail.toml`, one line each
with what it waits on: when work makes a cell pass, delete its line. From
`tests/`: `python grid_runner.py report` prints the counts from that file;
`python grid_runner.py run --all --out /tmp/g.json` then `propose /tmp/g.json`
lists cells that changed.

`pyproject.toml` and `uv.lock` are tracked, so a fresh clone is reproducible.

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

- Remote: `jefwagner/jefscad` over HTTPS. Pushes use the repo-scoped PAT at
  `~/.config/jef/jefscad-pat` through the container's askpass; never put a
  token in a URL.
- `dev` is the primary branch; `main` holds releases. Both are protected
  (no force-push), and that binds jef too.
- Work goes on `agent/<desc>` branches and reaches `dev` by PR. Never
  commit to `dev` directly.
- Commit style: a short summary line, then a body saying what and why.
- **jef's host clone.** On the host, jef does his own git and test work in a
  separate clone, `~/src/jefscad`, never in this working tree
  (`~/projects/jefscad`), which the container can write. Agent work reaches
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
