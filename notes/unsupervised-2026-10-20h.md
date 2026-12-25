# Unsupervised run 14 — 2026-10-20 (uv bridge; regions still open)

**Tier: 2 retained. Steinmetz still not green.**

- Branch `agent/run-2026-10-20`, start `df017dd`, final spend **$1.68** of the
  $6.00 cap (cumulative ≈$6.76). Experimental code reverted.

## What was tried

- Project numeric cut edges to face uv, intersect with the canonical
  `uv_intersection`, split numeric curves at the mapped parameters, share one
  corrected crossing point, and re-enable open cuts through the arrangement.

## Result

- Crossing vertices were shared, but the mesh result had unmatched cap-rim
  edges with one coedge. The remaining defect is region extraction/candidate
  closure: lateral pieces reaching the cylinder end caps are kept while their
  cap faces are not emitted.
- Open numeric SSI remains `Unsupported`; no broken shell left enabled.

## Tests

- `cargo test`: 90 passed, 0 failed, 0 ignored.
- `pytest`: 68 passed, 0 xfailed.
- fmt clean; clippy warning-free.

## Next step

Fix region extraction/candidate closure for the noded graph: verify the planar
X gate through the actual arrangement, then trace why the Steinmetz lateral
pieces at the caps are not bounded by emitted cap faces.
