# Unsupervised run 13 — 2026-10-20 (uv noding gate only; blocked)

**Tier: 2 retained. Steinmetz is still not green.**

- Branch `agent/run-2026-10-20`, start `bb47adc`, final spend **$1.59** of the
  $6.00 cap (cumulative ≈$6.76).

## What landed

- `uv_intersection` / `node_uv_segments`: canonical 2D uv crossing noding with
  zero-length removal.
- Gate test: rectangle with two crossing chords → one shared crossing point,
  8 noded edges, and 4 interior regions by Euler count.

## What did not land

- Mapping numeric cut edges to uv segments with canonical crossing ids, then
  splitting the 3D numeric curves/pcurves and running region extraction through
  classification. Open numeric SSI still returns `Unsupported`; both Steinmetz
  cases are not green.

## Tests

- `cargo test`: 90 passed, 0 failed, 0 ignored.
- `pytest`: 68 passed, 0 xfailed.
- fmt clean; clippy warning-free.

## Next step

The uv node pass is now proven; next is the edge-id bridge: each numeric cut
edge owns a uv segment, crossings get canonical ids, and those ids drive 3D
sub-edge/pcurve creation before region extraction.
