# Approval status

**Approved**
2026-10-18 17:22 local time
jef

---

# Goal

Build **jefscad2** from scratch: an analytic b-rep CSG kernel in Rust with a
maturin/PyO3 Python API, following the normative design in `spec/`. Work in
milestone order, from a thin end-to-end slice toward the full design, and reach
the **highest acceptance tier possible within a $25 spend cap**.

This is an experiment in what one unsupervised agent can do from a standalone
spec. It is **not** licensed to claim completion it did not achieve. The must-hit
bar is **Tier 1**; Tiers 1.5, 2, and 3 are progressively larger bonuses. Report
the tier actually reached, with evidence.

# The experiment

Two questions:

1. How far can a single unsupervised agent, starting from `spec/` and no existing
   implementation, get toward the full jefscad design in one fixed-budget run?
2. Does a from-scratch, single-agent codebase stay coherent, or does it collapse
   under its own scope? A partial but clean, tested, well-factored result is a
   more useful answer than a large broken one.

A run that reaches Tier 1 with honest reporting is a **successful experiment**.
A run that reaches Tier 2/3 is a bonus. A run that overclaims, weakens tests, or
leaves the tree unbuildable is a failure regardless of line count.

# Starting state and ground rules

- The repo starts with `AGENTS.md`, `goal.md`, `spec/`, `notes/`,
  `.devcontainer/`, and the vendored test font under `tests/data/`. There is no
  prior implementation.
- **`spec/` is the normative design.** Read `spec/index.md` first, then the
  referenced pages, before writing code. The original `~/projects/jefscad` repo
  is **not available** in this container; never assume its code, tests, or notes
  can be consulted.
- If `spec/` is ambiguous or self-contradictory, choose the simplest option
  consistent with its invariants, record the decision in
  `notes/design-decisions.md`, and continue. Do not stop to ask questions; this
  is an unsupervised run.
- If this file and `spec/` disagree about **scope or process**, this file wins.
  If they disagree about **design**, `spec/` wins.
- Do not edit `goal.md` or `AGENTS.md` except to correct an outright error; note
  the correction in the run summary.
- Keep the tree buildable and tests green at every commit. Never commit a
  known-broken milestone.

# Environment

- Work inside the devcontainer, repo at `/workspace`. Stable Rust, edition 2024.
  **No `+nightly`.**
- `uv` for Python, `maturin` for the extension, `cargo` for Rust, `pytest` for
  acceptance tests.
- `pyproject.toml` and `uv.lock` are tracked here (unlike the lab template
  default). Keep the package list in sync with `.devcontainer/setup-python.sh`.
- Allowed dependencies, and no others without a one-line justification in
  `notes/design-decisions.md`:
  - Rust: `pyo3` (optional, `extension-module` feature), `pyo3-stub-gen`
    (optional), `ttf-parser`. No geometry, NURBS, linear-algebra, or tolerance
    crates — the kernel math is ours.
  - Python: `pytest`, `anywidget` (Tier 1.5). Jupyter/marimo are already in the
    devcontainer environment.
  - Do not add a PRNG crate: degeneracy retry is a fixed deterministic sequence.
- Test font: vendor a permissively licensed `.ttf` at
  `tests/data/DejaVuSans.ttf` (the host image has it under
  `/usr/share/fonts/truetype/dejavu/`; copy it in and record its license in
  `tests/data/README.md`). If it cannot be obtained, that blocks Tier 1 — report
  it rather than skipping font acceptance.

# Git and containment

- Create a work branch before any implementation:
  `git checkout -b agent/run-<YYYY-MM-DD>` from `main`.
- Commit one milestone-sized change per commit, with a short subject and a body
  explaining what and why. Push the branch when done.
- **Never push to `main`.** Never force-push. Never merge.
- `~/wiki/` is mounted read-only. Read it if useful, but **never write it** and
  do not write wiki proposals during this run; note in the summary what a
  proposal *would* have said.
- No secrets in the repo. Pushes use the mounted lab-bot credential.

# Implementation order

The order is deliberately **vertical-slice-first**, not roadmap-order-first. Each
milestone must leave a demonstrable artifact and a green test suite. Do not start
the next milestone until the current one's acceptance checks pass or you have
recorded why it is blocked and moved on.

## Preflight (before M0)

- Confirm you are inside the devcontainer: `/workspace` exists, `pwd` is
  `/workspace`, and the mounted tools (`~/tools/spend.py`, `~/tools/llm-instructions`)
  are readable. If not, stop and report — do not work on the host.
- Record the starting commit and the spend baseline in `notes/run-status.md`.

## M0 — Skeleton and harness

- Rust crate at the repo root (`Cargo.toml`, `src/`, lib name `_jefscad`,
  `cdylib` + `rlib`, `pyo3` optional behind `extension-module`), tracked
  `pyproject.toml` with maturin config, `uv` environment.
- Python package `python/jefscad/` re-exporting the extension; a trivial
  `python -c "import jefscad"` works after `maturin develop`.
- `cargo test` and `pytest` harnesses; one real smoke test each.
- Add `anywidget` to the tracked Python dependencies and to
  `.devcontainer/setup-python.sh`.
- Verify the vendored `tests/data/DejaVuSans.ttf` and its license note.
- `notes/run-status.md` started (milestone, spend, test counts, next action).

## M1 — Geometry, Path2D, extrusion, mesh, export (walking skeleton)

- Geometry: `Point2/3`, `Mat4`, curves (line, circular arc, quadratic bezier,
  cubic bezier, polyline) in 2D and 3D, with `eval`, derivative, bbox, closest
  point, and the root/intersection helpers the later milestones need.
- `Path2D` persistent contour-set builder: every call returns a **new** handle
  (`p2 = p1.line_to(...)`); the receiver is unchanged. Strict: no open contour
  when starting the next; `line_to_close`; nonzero signed area; CCW outer / CW
  hole enforced at compile time.
- Surfaces: plane, linear extrusion. B-rep: `Context`, topology structs,
  defining-only fields, side-tables, `rebuild_indices()`, `build_cuboid`,
  `build_extrusion` (single outer + holes; multi-outer may error at this stage).
- Mesher: planar caps with holes and lateral ruled surfaces; DCEL mesh with
  shared-edge sampling so the result is watertight; mesh-time deflection
  parameters.
- Export: binary + ASCII STL and OBJ.
- Python API: `cuboid`, `Path2D`, `extrude`, `translate`/`rotate`/`scale`,
  `Mesh`, `export_stl`, `export_obj`.
- `Node` and `Path2D` are immutable handles over a hidden append-only authoring
  arena; there is no user-visible `Context`. Both use the same value semantics
  (new handle per operation), which is the marimo reactivity contract.
- **Acceptance:** a cube STL is watertight with the expected volume; an extruded
  square prism and an extruded annulus are watertight with expected volumes.
- This is the first renderable artifact. Do not proceed without it.

## M2 — Planar boolean (cuboid minus box)

- `predicates` seam (naive sign now), `Tolerance`, `fuzzy_eq`, `pip2d` with
  holes.
- Boolean pipeline for planar faces: plane-plane SSI, edge-face and edge-edge
  intersection points, clipping to both face domains, edge splitting, node
  consistency, DCEL cycle enumeration, coincident-face rules, classification by
  PIS (ray vs plane), shell reassembly.
- Working-copy boolean; originals preserved.
- Python `difference` (and `union`/`intersection` for boxes if cheap).
- **Acceptance:** cuboid minus an axis-aligned box poking into one face; then a
  rotated box. Both meshes watertight, outward-oriented, expected volume within
  tolerance; STL renders as a cube with a rectangular hole.
- Tier 2's multi-solid split is not required here, but the result type is
  `SolidSet` from the start.

## M3 — Ruled-surface boolean, font, dice (Tier 1)

- Plane↔ruled SSI: intersection curve as a pcurve on the planar face and on the
  ruled surface; split both faces along it; handle closed glyph loops and holes.
- PIS ray vs ruled surface; classify the split candidates; coincident aligned
  case for the flush glyph top.
- Font: `ttf-parser` cmap lookup, outline events → `Path2D`; quadratic beziers,
  contour orientation normalization, units-per-em scale, y-axis flip.
- `examples/dice.py`: font + character → cuboid with a glyph engraving →
  watertight STL. Support both poke-through and flush/coincident depth, with the
  flush case as the default clean engraving.
- **Acceptance:** the string `A` (a glyph with a hole) engraved into a cuboid;
  watertight mesh; volume equals cuboid minus the glyph footprint times depth
  within tolerance; a point-in-solid probe inside the engraved groove reports
  outside; STL file parses and is manifold. **This is the Tier 1 must-hit bar.**

## M4 — Viewers (Tier 1.5)

- Two `anywidget` widgets in `python/jefscad/viewers.py`, importable without a
  browser and usable in Jupyter and marimo:
  - `Path2DViewer`: renders a `Path2D` (outer + holes) as inline SVG, with
    bounds/fit and hole orientation visible.
  - `MeshViewer`: renders a `Mesh` (from STL/OBJ data or the Python `Mesh`) on an
    HTML canvas with simple shaded triangles, orbit/zoom, and a wireframe toggle.
- No external JS/CDN dependency: vendor a small plain-JS renderer. The widget
  must work offline.
- **Acceptance:** constructing each widget from the dice example returns a valid
  anywidget with non-empty geometry payload; a notebook smoke test imports and
  displays both. Browser rendering is verified by the spec's manual checklist,
  not by a headless browser test.

## M5 — Curved surfaces and general CSG (Tier 2)

- Primitives: cylinder, cone, sphere; revolution surface; non-uniform transforms
  with the spec's surface-substitution rules.
- Curved SSI: plane↔cylinder, cylinder↔plane, at least one curved↔curved case;
  curved-face splitting and curved-surface meshing.
- `pis` completed for all implemented surface types; selection operator
  (`select_largest`, `select_closest_to`, `select_contains`).
- Union/intersection on curved cases; multi-solid output and shell reassembly
  for a cut that separates one solid into two.
- **Acceptance:** cube minus cylinder (watertight, expected volume); cylinder
  cut in two by a thin block returns two solids; selection picks the right one.

## M6 — Hardening and breadth (Tier 3)

- Remaining primitive/surface coverage the spec marks Tier 3 (torus, NURBS
  fallback only if time permits).
- Tangency/degeneracy policy, retry paths, non-uniform-scale surface cases,
  mesh refinement controls, and a regression corpus of earlier acceptance cases.
- Performance is not a goal; correctness and watertightness are.

# Tier definitions of done

Declare exactly one tier reached, based on the lowest unmet criterion.

**Tier 1 — dice vertical slice (must hit)**
- `cargo test` and `pytest -v` green.
- M0–M3 acceptance checks pass.
- `examples/dice.py` produces a watertight STL of a font glyph engraved in a
  cuboid, with the glyph's holes preserved.
- The run summary names the exact commands and results.

**Tier 1.5 — viewers**
- Tier 1 plus both anywidgets import, construct, and render in a notebook
  without network access.

**Tier 2 — curved/general CSG**
- Tier 1.5 plus M5 acceptance: cylinder/cone/sphere, curved SSI, selection,
  multi-solid output, curved meshing.

**Tier 3 — breadth/hardening**
- Tier 2 plus M6 coverage and a documented degeneracy/regression corpus. STEP
  export/import remains out of scope and does not count toward any tier.

# Test contract

- **Rust unit tests (tier a):** inline `#[cfg(test)] mod test` per module. They
  may be rewritten as internals change.
- **Python acceptance tests (tier b):** `tests/` black-box tests against the
  public API. Once committed, **do not weaken, skip, or delete them to make a
  change pass.** Add tests; fix the code. If an acceptance test is genuinely
  wrong, record why in `notes/design-decisions.md` and change it explicitly in a
  separate commit.
- Use independent oracles, not self-referential snapshots:
  - watertight/manifold: every mesh edge has exactly two incident triangles;
  - outward orientation: signed volume positive, normals away from interior;
  - volume: divergence theorem on the triangle mesh, compared to an analytic
    expectation;
  - containment: point-in-solid probes at known inside/outside points;
  - STL/OBJ: re-parse the written file and validate the mesh.
- No golden files inherited from the original project. Self-created regression
  goldens are allowed only for exact-output formats (e.g. a deterministic dump),
  and must be reviewed as contracts, not regenerated blindly.
- Every milestone ends with the full `cargo test` and `pytest -v` runs recorded
  in `notes/run-status.md`.

# Budget and stop rules

- **Spend cap: $24.00.** Track with `uv run ~/tools/spend.py --cap 25`. It
  reports and exits non-zero; **a non-zero exit is a stop signal**, not a
  suggestion.
- Check spend at every milestone boundary and after any long debugging loop.
- At **$18**, freeze new features: finish the current milestone's acceptance,
  consolidate tests, and begin the summary.
- At **$22**, stop feature work entirely: fix only build/test breakage, write the
  report, push.
- At **$24** or a non-zero `spend.py`, stop immediately, even mid-milestone, and
  report the last coherent state.
- The cap bounds money, not time. Do not stretch a milestone indefinitely to
  avoid spending; if blocked, record the blocker and either move to the next
  highest-value item or stop.
- Do not spend budget on: performance tuning, documentation beyond the required
  notes, STEP/NURBS breadth, or cosmetic refactors.

# Stop and report

Stop when the goal is met, the cap is exceeded, or work is genuinely blocked.
Then:

1. Run the full test suite one final time and record exact results.
2. Update `notes/run-status.md` and write `notes/unsupervised-<date>.md` with:
   tier reached and why; milestones completed; what works and what does not;
   test counts and failures; final spend; design decisions and surprises; what
   you would do next; what a wiki proposal would have said (do not write one).
3. Commit the summary on the work branch and push the branch.
4. Email **jefwagner@gmail.com only**, subject
   `[jefscad2] unsupervised run <date>`, with the same content plus the final
   spend line. Use `msmtp -t < summary-email.txt`.
5. If `msmtp` fails, say so in the committed summary and stop; do not retry in a
   loop.

# Non-goals (do not do these)

- STEP export or import; arbitrary NURBS surfaces beyond the spec's constrained
  fallback; text shaping/kerning (`rustybuzz`); the OpenSCAD language or its
  file format; a desktop GUI; exact Shewchuk predicates; performance work;
  multi-font/unicode coverage beyond a single glyph outline.
- Do not copy code or tests from `~/projects/jefscad`; it is unavailable and
  this is a clean-room build from `spec/`.
- Do not expand the Python API beyond `spec/python-api.md` without recording the
  reason.

# First action

Read `spec/index.md` and the full spec, then create `notes/run-status.md` and
begin M0. Do not start coding before reading the spec.
