# Brief for jefscad: OCP in the container, and R6 on the roadmap

> From control, 2026-12-15. Three parts:
> 1. `pair`: OCP's system libraries in `.devcontainer/Dockerfile.local`,
>    `cadquery-ocp-novtk` as a dev dependency, and the beta's R6
>    decisions and handoff order in `notes/remaining-work.md`.
> 2. jef, on the host: rebuild the container, approving the diff.
> 3. `pair`, in the new container: one OCP smoke test, checks, PR.
>
> The brief goes into jefscad's `notes/from-control/`. The session closes
> it at the end of Part 3.

## Approval

Approved by jef, 2026-12-15, in a control session. Approval covers this
exact text; a changed brief needs approving again, in a new commit.

## Why

The beta (`notes/remaining-work.md`, "Beta release") checks STEP files by
reading them back with OCP, the OpenCascade kernel behind FreeCAD (decision
5). No CAD kernel has ever read a jefscad STEP file: the STEP export run
(`notes/unsupervised-2026-11-26-step-export.md`) installed `cadquery-ocp`,
but it couldn't load (`libGL.so.1`) and there was no root to add the
library. The next two handoffs, gap 5's STEP export and the geometry grid,
both need OCP, so it comes first.

The beta's R6, the supported matrix, was decided in control on 2026-12-15,
along with the order of the remaining handoffs. They belong in jefscad's
own roadmap, where its agents read the order.

## Decided in control (record them; don't reopen)

1. **OCP needs two system packages, `libgl1` and `libx11-6`.** Control
   checked this on 2026-12-15 in its own container (the same Ubuntu 24.04
   agent-kit base image): with them, `cadquery-ocp-novtk` imports, and a box
   written to STEP and read back has the right volume. `apt` brings in their
   dependencies (libglvnd, libglx, mesa's GLX, libxcb and a few small X
   libraries).
2. **`cadquery-ocp-novtk`, not `cadquery-ocp`.** The same OCP (8.0.1.1.0)
   without VTK: 382 MB against 1.3 GB. It still needs the two packages
   (OCCT's display modules link them). It goes in a dev dependency group,
   pinned by `uv.lock`; the user-facing package doesn't depend on it.
3. **Tests that use OCP begin with `pytest.importorskip("OCP")`,** so a
   checkout without it still passes. CI installs the same two packages
   (R8a, later).
4. **R6 is closed.** The supported matrix, gap by gap:
   - **Gap 1, in:** curved extrusion walls (arc, elliptical, quadratic,
     cubic) against cylinders, cones and spheres, and extrusions whose
     directions cross. Extrusion × torus stays a named error.
   - **Gap 2, in:** a torus against a tilted plane. A torus against a
     non-coaxial cylinder, cone, sphere or torus stays a named error.
   - **Gap 3, out:** quadratic and cubic revolves (the general
     `Revolution` surface) stay a documented named error.
   - **Gap 4, in, by a limited NURBS goal over two runs:** non-uniform
     scale of a sphere, cone, torus or line/arc revolve. A rational NURBS
     surface kind, exact for these: evaluation, derivatives, point
     inversion, control-point bounds, meshing, STEP export as a rational
     B-spline surface; no knot manipulation (faces split in uv). It keeps
     the source surface's implicit equation. Run 1: the surface kind and
     the ellipsoid. Run 2: the elliptic cone, curved × curved pairs, then
     the torus. STEP import isn't in the beta. Deferred only on a real
     blocker: per-pair special cases that keep multiplying, no exact STEP
     form, or run 1 stalling before the ellipsoid works end to end.
   - **Gap 5, in:** intersection edges with no closed form are exported as
     `INTERSECTION_CURVE` (`.CURVE_3D.`), naming their two surfaces, with a
     B-spline fitted within a stated tolerance. The fit exists only in the
     file; the kernel never stores an approximate curve. Control checked
     that OCP reads this form into a valid solid (two crossing cylinders).
5. **The handoff order** (control's roadmap, "jefscad beta"): 1 this brief;
   2 gap 5 (`INTERSECTION_CURVE` export and an OCP read-back of the STEP
   corpus); 3 R5 and R4 (the grid and the pinned coincident cases); 4 R8a
   (CI wheel builds on all five platforms and the smoke test, no
   publishing; LICENSE); 5 R2 (jef chooses the non-manifold-edge policy in
   a pair session, then a goal); 6 R3 (tangency and degeneracy); 7 gap 1;
   8 gap 2 (may become a last step of 7); 9 and 10 gap 4, runs 1 and 2;
   11 R7 docs; 12 R8b, the release. 2–4 may swap; 6–10 may be reordered
   once the grid shows where the failures are.

## Part 1: the container and the roadmap (`pair`)

Branch `agent/ocp-and-matrix` from `dev` (`3094ab1` or later).

Outcomes:
- `.devcontainer/Dockerfile.local` exists with only this (or the same,
  if the file already exists and needs merging; then show jef both):
  ```dockerfile
  # OCP (cadquery-ocp-novtk) links libGL and libX11, for STEP read-back
  # tests. Control's check, 2026-12-15: these two are enough.
  USER root
  RUN apt-get update \
      && apt-get install -y --no-install-recommends libgl1 libx11-6 \
      && rm -rf /var/lib/apt/lists/*
  USER vscode
  ```
- `.devcontainer/` re-rendered so the committed form matches.
  `agentkit` is host-only: the container can't run it. jef runs
  `agentkit render ~/projects/jefscad` on the host during the session,
  and the session shows him the diff of `.devcontainer/` and commits it.
  If the render refuses the file (a safety check), stop and report the
  finding; don't work around it.
- `cadquery-ocp-novtk` in a dev dependency group in `pyproject.toml`, and
  `uv.lock` updated. If no wheel exists for the project's Python version,
  stop and report which versions exist.
- `notes/remaining-work.md`, "Beta release": R6 marked decided, with
  decision 4's matrix; the gap 1, 2, 4 and 5 work added as items
  (mapped to the order items they extend, or new); "Suggested order"
  rewritten to decision 5's order, keeping the [beta] tags and the
  post-beta items after it. `notes/coverage/README.md`'s gap list points to
  the matrix.
- Commit, push the branch. No PR yet: the container must be rebuilt
  first.

## Part 2: rebuild (jef, on the host)

```sh
agentkit up --rebuild ~/projects/jefscad
```

`agentkit up` shows the new `Dockerfile.local` as a diff and asks to
approve it. Check that it is exactly the block above.

## Part 3: the smoke test (`pair`, in the new container)

Outcomes:
- `uv sync` (with the dev group); `python -c "import OCP"` works.
- One new acceptance test, `tests/test_step_ocp.py`, with
  `pytest.importorskip("OCP")`: a cuboid and a cylinder from jefscad,
  `export_step`, read back by OCP's `STEPControl_Reader`; the shape is
  valid (`BRepCheck_Analyzer`) and its volume is within 1e-6 relative
  of jefscad's. Only these two: the corpus read-back is goal 2's.
- If OCP rejects or mis-reads either part, don't fix the exporter here:
  mark the case `xfail(strict=True)` with OCP's message and record it in
  `backlog.md` for goal 2.
- Checks at the baseline: `cargo test` 242 passed / 2 ignored, clippy and
  fmt clean, `pytest` 0 failures with the new tests added and the xfail
  list otherwise unchanged.
- A PR into `dev`, as a merge commit. Never push to `dev` or `main`.

## Not in this brief

- Changing the STEP exporter, or reading the corpus through OCP (goal 2).
- CI (R8a).
- Changing `src/` or `python/jefscad/`.

## Contracts touched

None. `Dockerfile.local` is approved by jef at `agentkit up`, as agent-kit
requires.

## Report back

In jefscad, on `dev`, pushed (by the merged PR):
- `Dockerfile.local`, the re-render, the dev dependency and `uv.lock`;
- `tests/test_step_ocp.py`, with its results (and any OCP findings in
  `backlog.md`);
- the R6 matrix and the new order in `notes/remaining-work.md`;
- `changelog.md` names this brief, and the same commit deletes
  `notes/from-control/`.

Control then drafts goal 2 (gap 5).

## Hand-off (jef, on the host)

```sh
mkdir -p ~/projects/jefscad/notes/from-control
cp ~/tools/control/dispatch/jefscad/brief-2026-12-15-ocp-and-matrix.md \
   ~/projects/jefscad/notes/from-control/
agentkit up ~/projects/jefscad
agentkit shell ~/projects/jefscad -- claude
```

Run `/pair` for Part 1, pointing it at
`notes/from-control/brief-2026-12-15-ocp-and-matrix.md`. Then Part 2 on
the host, and `/pair` again in the rebuilt container for Part 3.
