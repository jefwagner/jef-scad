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

**Status (2026-12-15, after the `INTERSECTION_CURVE` export):** the code is the
agent-built rewrite formerly called jefscad2, absorbed as the primary line on
2026-12-12 and renamed `jefscad`; the hand-written v1 is at the tag
`archive/v1`. About 34k lines of Rust; `cargo test` 247 passed / 2 ignored,
`pytest` 2677 passed, 33 skipped, 22 xfailed, 1 xpassed. Planar, curved and coincident booleans, revolve and torus,
non-uniform scale, STEP export, and booleans between parallel ruled walls work
(`notes/state-2026-12.md`, `notes/dice-2026-12-multi-digit.md`). **The dice MVP
is print-ready:** every die of the standard set, d4–d20 and d100, regular and
oblique, engraves single- and multi-digit labels into a correct solid, and a
real d4 carries a number per vertex (`dice.engrave_vertex_labels`).
`dice.print_mesh` refines the mesh (`Mesh.refine(split_brep_edges=True)`:
Ruppert refinement that splits shared b-rep edges on both faces at once) to a
minimum angle above π/180 rad on all 32 probe runs and π/9 on 30
(`notes/dice-2026-12-print-ready.md`); `mesh()` itself is unchanged. Angles are
radians at every public boundary. Coincident unions of boxes built in a rotated
or mirrored frame work, and the transform test's oracle no longer hides kernel
errors (`notes/unsupervised-2026-12-14-coincident-unions.md`). OCP, the
OpenCascade kernel, reads every part of the STEP corpus back as a valid solid of
exact volume (`tests/test_step_ocp_corpus.py`; `cadquery-ocp-novtk` in the `dev`
group). Curved × curved edges with no closed form now export too, as
`INTERSECTION_CURVE`s with a B-spline fitted within half the file's uncertainty
(`src/curvefit.rs`, `tests/test_step_intersection_curves.py`,
`notes/unsupervised-2026-12-15-intersection-curve-export.md`). Next
(`notes/remaining-work.md`, "Beta release"): publish a beta to PyPI, gated on
R1–R8b and the supported matrix decided 2026-12-15 (R1, R6 and gap 5 done).
Next comes the geometry grid (R5, R4), then CI wheels (R8a).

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
pytest -v                    # Python acceptance tests (~5 min)
uv run python examples/dice.py --font tests/data/DejaVuSans.ttf --char A --out /tmp/a.stl
```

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
