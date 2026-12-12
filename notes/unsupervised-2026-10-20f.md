# Unsupervised run 12 — 2026-10-20 (crossing noding blocked)

**Tier: 2 retained. The Steinmetz open/seam acceptance did not land.**

- Branch `agent/run-2026-10-20`, start `58d88c2`, final spend **$1.52** of the
  $6.00 cap (cumulative ≈$6.76). The experimental noding code was reverted to
  keep the tree verified and green.

## What was tried

- Approximate intersections between open numeric node polylines, followed by
  splitting both curves at the nearest parameters and correcting the midpoint
  to both surfaces.
- A larger cut-endpoint snap and classification-sample nudging to avoid
  boundary-classification samples.

## Why it failed

- The two ellipse branches cross inside the cylinder half-face. Pairwise nearest
  points produced several slightly different crossing points, not one canonical
  vertex. Even with a larger cut snap, the arrangement received duplicate and
  zero-length numeric edges at the crossing (some with three coedges) and still
  left cap-rim edges with one coedge.
- Approximate pairwise polyline intersections are not a planar graph builder.

## What remains

- A canonical node pass: cluster crossing parameters/points, split each edge
  exactly once at the canonical vertex, discard zero-length pieces, and only
  then extract regions (arrangement or explicit loop split).
- The run-11 `split_loop_with_cut` primitive is still the right foundation.
- Open numeric SSI remains `Unsupported`; no broken shell or polyline fallback.

## Tests

- `cargo test`: 89 passed, 0 failed, 0 ignored.
- `pytest`: 68 passed, 0 xfailed.
- fmt clean; clippy warning-free.

## Next step

Build the planar graph explicitly: collect cut-edge intersections, cluster them
into canonical 3D points with deterministic ids, split edges by those ids, and
then run region extraction. Do not rely on nearest-segment approximations as
the topology.
