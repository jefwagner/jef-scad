# Handoff: Steinmetz numeric face splitting

Written 2026-10-20 at the end of the pair-mode session that landed the
per-face-pair machinery. Read this with `spec/` — the spec is normative.

## Branch / baseline

- Branch `agent/run-2026-10-20`, HEAD `5b6e952`.
- Working tree clean at handoff (this note itself is the only addition).
- `cargo test`: **104 passed, 0 failed, 0 ignored**.
- `pytest`: 68 passed, 0 xfailed (not rerun after every Rust-only gate).
- fmt clean; clippy warning-free.
- Session spend ≈ **$3.18** (cumulative ≈ **$9.93**).

## What is landed and proven

### Numeric curves: exact / deterministic

- `march` / `march_segment` use a canonical node spacing derived from seed
  scale, so the requested step count no longer changes the cached curve.
- `NumericCurve::eval` Newton-corrects between nodes at `1e-3 ×` kernel
  tolerance and is memoryless.
- Tests: step-count sweep and 100 interleaved evals.
- `march_to_singular` returns the last well-defined branch tangent when the
  surface normals align; `continue_from` continues a branch through the
  crossing. The degree-4 Steinmetz crossing test uses numerically captured
  tangents, not analytic ones.

### Transient DCEL

- `src/dcel.rs`: scratch nodes (uv + 3D), twin half-edges, angular `next`,
  positive/negative cycles, endpoint tangent overrides.
- Tests: square face; degree-4 crossing with four sectors.
- Transient invalidity is explicitly allowed; only emitted faces / final
  `SolidSet` must satisfy invariants.

### Face-piece emission

- `emit_face_pieces(ctx, face, cut_edges)` builds the transient DCEL from a real
  face boundary + cut edges, emits real coedges/loops/faces, checks loop
  contiguity, and rejects cut pcurves outside the face uv domain.
- `split_face_boundary_at_many` collects all split parameters per boundary edge
  and calls `split_edges` once. Splitting endpoints sequentially lost the first
  split.
- Commit chain:
  - `6301412` split both endpoints per edge
  - `ed07070` A half-face emits four faces
  - `c241ea1` extraction of `emit_face_pieces`
  - `ddaaeea` pcurve-domain guard

### Cylinder A/B0 pairing gate

- Real A and B0 cylinder half-faces split to 8 boundary coedges.
- A and B0 each emit 4 face pieces.
- Classification keeps the correct intersection regions.
- **Every cut edge has exactly two opposite coedges across kept A/B0 faces.**
- This is the current working per-pair gate (`5b6e952`).

## Critical findings / traps

1. **`Mat4::rotation_y` and `Node.rotate_y` both take radians.** Use
   `FRAC_PI_2` in Rust and `math.pi / 2` in Python. The B test had been using 90
   radians, which made the built B cylinder frame wrong. Fixed in `49ae870` with
   a regression test asserting `p0=(-2,0,0)`, `axis=+x`, `ref_dir=-z`, and
   projection of `(1,0,1)` to `v=3`.
2. **B1 is not the missing partner for these cut edges.** The crossing
   `p=(0,1,0)` has B0 uv `u=π/2`; B1's domain is `u∈[π,2π]`. The cut branches
   never enter B1. Any attempt to emit them on B1 fails the uv-domain guard.
3. **The periodic uv branch must be face-aware.** `NumericPcurve2` now:
   - left half-face (`0..π`): near `2π` wraps to `0`; `π` stays `π`;
   - right half-face (`π..2π`): near `0` wraps to `2π`.
   This fixed the bogus C3 sample and let B0 emit four valid pieces (`821ca51`).
4. **PIS is correct.** At a known SSI point, each face has an inside and outside
   side against the other solid (`ef9d171`). Do not chase PIS.
5. **Never reintroduce negative-cycle-as-outer.** It produced duplicate Reverse
   coedges.
6. **No approximate 3D nearest-point noding.** Canonical crossings are made in
   2D uv (`uv_intersection` / `node_uv_segments`).
7. **Cut pcurves outside the face domain are rejected.** The guard in
   `emit_face_pieces` is deliberate; do not bypass it.

## What is not landed

- The **full cylinder face-pair sweep**. The A0/B0 gate is proven; the
  Steinmetz solid needs every A lateral face × B lateral face pair combined.
- Shell/SolidSet assembly from the selected pieces; `validate_set`; meshing and
  the volume/bbox acceptance.
- Truncated Steinmetz cap-rim splitting and cap face pieces.
- `pytest` Steinmetz acceptance tests do not exist yet.

## Next steps (start here)

### 1. `build_intersection_pieces(ctx, a_set, b_set) -> Result<Vec<FaceId>>`

Collect all lateral cylinder faces of A and B. For every A-face × B-face pair:

- discover seeds and run the full numeric loop (`find_numeric_seeds` +
  `numeric::march`);
- clip to **both** face domains with `clip_numeric_to_pair`;
- split boundary edges at arc endpoints (`split_face_boundary_at_many`), sharing
  vertices across pairs;
- create cut edges with A/B pcurves, choosing the periodic branch from each
  face domain;
- call `emit_face_pieces` for A and B;
- classify each emitted piece (`sample_region` + `pis::classify_set`) and keep
  the intersection regions.

Avoid duplicate cut edges when a boundary/SSI vertex is shared by two face
pairs; reuse existing edges/vertices.

### 2. Assemble and accept Case A

- Put all kept pieces into one shell and a new `SolidSet`.
- `ctx.rebuild_indices(); ctx.validate_set(set)`.
- Mesh and assert:
  - one solid,
  - watertight/manifold,
  - volume `16/3 ≈ 5.333333 ± 1%`,
  - bbox `(-1,-1,-1)..(1,1,1)`.
- Add the Python acceptance test. This case has no cap faces.

### 3. Case B — truncated Steinmetz

- Same perpendicular cylinders, A length `1` centered (`z∈[-0.5,0.5]`), B
  radius `1` length `4` axis `+x`.
- At numeric arc endpoints on A's cap rims, split the rim and emit cap pieces;
  reuse the same vertices/coedges.
- Assert one solid, watertight/manifold, volume `3.0976014168 ± 1%`, bbox
  `(-1,-1,-0.5)..(1,1,0.5)`.

### 4. Housekeeping

- Keep Tier 2 green and do not claim Tier 3 (M6 absent).
- Merge to `main` remains a later plan-mode step, not part of this work.
- Keep each step in its own green commit; do not leave experimental
  arrangements in `Context`.

## Useful locations

- `src/numeric.rs` — marcher, singular stop, continuation, deterministic eval.
- `src/dcel.rs` — transient planar DCEL.
- `src/boolean.rs`:
  - `emit_face_pieces`
  - `split_face_boundary_at_many`
  - `find_numeric_seeds`
  - `clip_numeric_to_pair`
  - `numeric_ssi_cuts` (currently the older arrangement path for closed cuts)
  - tests: `cylinder_half_face_dcel_emits_four_faces`,
    `cylinder_pair_shares_crossing_vertices_and_cut_edges`
- `src/geom.rs` — `NumericPcurve2` periodic branch selection.

## Suggested first commands for a fresh agent

```bash
cd /workspace
git status
cargo test -q
.venv/bin/python -m pytest -q
uv run ~/tools/spend.py --cap 12
```

Then read this note, `notes/design-decisions.md` run 10–15 entries, and the
functions above. Start with `build_intersection_pieces`.
