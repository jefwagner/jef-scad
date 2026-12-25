# Unsupervised run 2026-11-24 — scale-robust booleans

Branch `scale-robust-booleans` (from `main` at `5389caa`). Goal: `goal.md`
(approved 2026-11-23 18:39 local). Started 2026-11-24T00:39:35Z. Budget: 7 steps,
16 commits, 6 h, no spend tracking (Pro plan).

## Result

Definition of done is met for the planar/extrusion path, with the gaps below
recorded rather than hidden. The unit-scale octahedron with eight auto-fitted
engraved labels is a watertight manifold, has the same topology as the 10x model,
and its volume divided by `s^3` agrees with the 10x model to 1e-6
(`tests/test_unit_scale_d8.py`). The notebook is back at unit scale.

## The main lesson

The note I started from (`notes/scale-sensitivity-booleans.md`) attributed the
failures to hard-coded absolute tolerances. That was wrong about the dominant
cause. Evidence that pointed elsewhere:

1. Octahedron s=0.5 and s=1.0 failed on the *same* faces, while s=2 passed.
   Power-of-two scaling is exact in floating point, so any purely relative
   tolerance must behave identically at 1 and 2; the difference had to come from
   a quantity compared in mixed units.
2. Relaxing the mesh zero-area threshold to 0 changed nothing: the degenerate
   triangles were exactly degenerate, so the fault was upstream.
3. The b-rep after the boolean already differed: at s=1 the octahedron's own
   faces had extra loop vertices (a 7-vertex outer loop where s=2 had 3).
4. A debug print of each accepted edge/face crossing showed crossings of the
   octahedron's edges with the *planes* of the tool's side walls, far outside
   the walls, accepted with uv `(0.53, 0.2)` against a contour spanning
   `[0, 1] x [0, 0.21]`. The contour is in the face's natural uv (u = normalized
   segment parameter); the point was in plane-frame (world-unit) uv.

Fix: one line, `project_to_surface` instead of `project_to_plane`
(`src/boolean.rs`, `edge_face_intersections`). It repaired every case that the
suite had marked as a unit-scale failure.

## What was done, by step

| Step | Outcome | Commit |
|---|---|---|
| 1 Regression suite | `tests/test_scale_robust.py`: octahedron squares/labels over 1..100, orientation sweep, disjoint tools, small parts | `5b4edd2` |
| 2 Tolerances | root-cause fix; `.max(1.0)` floors -> `MIN_SCALE`; relative overlap-area / bbox / dedup / zero-area; relative `dice` overcut; `notes/tolerance-audit.md` | `9fd1ea1`, `fd11835`, `11688c9` |
| 3 Disjoint fast path | bbox-connected solid groups in `boolean()`; 8-tool union 2.1 s -> 0.1 s | `0309760` |
| 4 Diagnostics | operation/group/operand extents on every boolean error; open-edge endpoints + faces | `ffa5581` |
| 5 Text fitting | auto size fits the face outline; `EngravingWarning` | `2174263` |
| 6 Acceptance | `tests/test_unit_scale_d8.py`, notebook at unit scale | `d3bd4ee` |
| 7 Docs | spec §3.1.1 and §11.1, notes, this report | see git log |

## Surprises worth keeping

- `dice._MIN_TOOL_OVERCUT = 1e-3` was an absolute length. At 1e-4 it exceeded the
  whole die; at 1e3 it caused a pcurve error exactly equal to 1e-3. Now
  `1e-3 * depth`.
- A relative `1e-14` "zero area" mesh check broke existing tests: the old
  absolute check never fired on large models, so valid meshes already contain
  nearly-collinear slivers (relative area ~1e-16). The check now only rejects
  genuinely zero area. Those slivers are a mesher-quality issue.
- At s=1e-8 squares give a **silent, wrong result** (the uncut solid, volume
  4/3). It should become an error.
- The first draft of the pinned regression test passed even with the bug
  re-introduced (my synthetic geometry didn't trigger it). I replaced it with the
  real failing configuration and verified it fails with the bug and passes
  without it.

## Known gaps (also in `notes/remaining-work.md`)

- Squares at 1e5: `cut pcurve leaves its face uv domain` (xfail). Likely the
  anisotropic natural-uv tolerances (u in [0,1], v in model units).
- Squares at <= 1e-7: `open result`; 1e-8 silently uncut.
- Flush (overcut 0) tool caps on some rotated faces end in `open result` in the
  coplanar patch stage. Detection of the coincident pair is fine; a relative
  bbox margin did not help. Time-boxed to two attempts, then documented (xfail).
- Curved-SSI path still has absolute thresholds and `.max(1.0)` floors; listed
  in the audit, intentionally untouched.
- Compile is not cached: `faces()`/`mesh()` recompile every call (~3-5 s for the
  d8); the pytest run takes ~3.5 min, mostly this.
- Reassembly is still all-or-nothing; only the messages improved.
- The depth-vs-thickness warning is not applied to `engrave_on_face` (would cost
  an extra compile) and is skipped for parts with curved faces.

## Suggested next work

1. Compile/mesh caching on `Node` (large payoff for tests and notebooks).
2. Curved-SSI tolerance audit and the support-matrix gaps (track 4, second half).
3. The flush-cap coplanar patch failure, then turning the 1e-8 silent result
   into an error.
