# Unsupervised run 2026-11-24: compile cache and silent-failure hardening

Branch `compile-cache` (from `main` at the goal-cleanup commit). Start
2026-11-24T23:26Z. Goal: `goal.md` (removed after the run, text in git history at
`ac1c9aa`). Budget 6 steps / 12 commits / 4 h; used 6 steps, ~8 commits, well
under 1 h.

## What changed

1. **Memoized compilation** (`src/py.rs`): `compile_node` is cached per
   `(node id, bits of accumulated transform)` as `Arc<CompiledNode>`; FIFO cap
   256; only successes cached; no lock held while compiling. `PyMesh` shares the
   `Arc` instead of cloning a `Context` per `mesh()`.
2. **Silent no-op guard** (`src/boolean.rs::ensure_not_silent_noop`): a
   Difference whose subtrahend has a vertex strictly inside the minuend must
   change the minuend's (faces, edges, solids) fingerprint, otherwise
   `Degenerate("Difference had no effect ...")`. Not applied to intersections
   (a first version was, and an existing test caught the false positive).
3. **Tiny-scale tolerances**: the 1e-8 silent result was caused by an
   unmeshable tool (absolute `1e-16` uv area in `mesher::ear_clip`), plus
   absolute `1e-15` uv-area and `1e-12` duplicate-point thresholds in the
   region extraction. Now relative below one uv unit. Squares work 1e-7..1e4
   (was 1e-6..1e4); below that they raise `open result`.
4. **Flush tool caps** (overcut 0): fixed. A cut running along the face's own
   straight boundary (wall end ~1e-17 off the die plane) produced a coincident
   duplicate half-edge and an unsampleable 192-point region; such cuts are now
   ignored (`cut_runs_along_boundary`, a 3D test).

## Measurements

| | before | after |
|---|---|---|
| d8 + 8 labels `faces()` (first / repeat) | 2.86 s / 2.83 s | 2.9 s / 0.01 s |
| d8 + 8 labels `mesh()` (repeat) | 2.9 s | 0.05 s (pure meshing) |
| `num_solids()` (repeat) | 2.87 s | 0.00 s |
| d8 + 8 squares `faces()` repeat | 0.47 s | 0.00 s |
| full pytest | 3m28s | 1m20s |

Counts: `cargo test` 192 passed / 2 ignored (199 with `--features
extension-module --lib`); pytest 337 passed / 1 xfailed (squares at 1e5). fmt and
clippy clean.

## Decisions and lessons

- Default-parameter meshes are not cached: `Mesh` is mutable via `refine`, the
  remaining per-call cost is 0.05 s, and a copy would cost as much as a re-mesh.
- Failures are recomputed rather than cached; the message is deterministic.
- The uv `OnBoundary` verdict uses one isotropic tolerance, wrong for natural uv
  of extrusion walls (`u` in [0,1], `v` in model units). My first flush-cap fix
  used it and regressed squares at 1e-7; the 3D boundary test fixed that. This is
  the same root as the 1e5 xfail and is the next target.
- Face/edge/solid counts are the right no-op fingerprint for differences but
  not for intersections.

## Open

- Squares at 1e5 and <= 1e-8 (anisotropic natural-uv tolerances; stall rule
  applied at 1e-8 after two numeric attempts).
- Curved-SSI tolerance audit (`numeric.rs`, marching step, 1e-12..1e-15 tests).
- `dice` depth warning in `engrave_on_face`; all-or-nothing reassembly.
