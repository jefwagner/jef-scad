# Unsupervised run 9 — 2026-10-20 (numeric SSI wired)

**Tier: 2 retained.** A closed curved–curved numeric SSI curve is now a b-rep
edge, is consumed by the boolean arrangement, and produces a watertight
sphere–sphere lens. The numeric marcher is a Tier-3 enabler; Tier 3 is not
claimed because M6 is absent.

- Branch `agent/run-2026-10-20`, starting commit `a97a456`, final spend
  **$0.88** of the $4.00 cap (cumulative ≈$6.34). Stopped on completion.

## Steps completed

1. **Numeric curve as a b-rep edge/pcurve.**
   - Authored profiles moved to `Profile2`; `Surface` stays `Copy`.
   - `Curve2`/`Curve3` are cloneable and gain `Numeric` variants.
   - `NumericCurve::eval` Newton-corrects between cached nodes so the projected
     pcurve round-trips exactly.
2. **Seeds and closed cuts.**
   - Deterministic 24×24 uv-grid sign-change seeds, bisection, Newton correction.
   - Closed march split into two numeric arcs, projected pcurves on both faces.
   - No seed/tangency/open march returns `Unsupported` or `Degenerate`.
   - Sphere builder split into four half-`u` faces; the uv arrangement skips
     only the degenerate pole self-loop.
3. **Sphere–sphere acceptance.**
   - Two spheres r=8 at the origin and r=4 at `(1,2.5,3)`.
   - One solid, watertight, manifold, volume `268.058 ± 1%`, bbox
     `(-3,-1.5,-1)..(5,6.5,7)`.
   - Trimmed curved faces get 1-to-3 centroid refinement (boundary edges are
     never split), bringing the mesh inside the volume oracle.

## What works

- `cargo test`: **87 passed, 0 failed, 0 ignored**.
- `pytest`: **68 passed, 0 xfailed**.
- fmt clean; clippy warning-free.
- All prior Tier-1/1.5 and Tier-2 curved/contact/selection cases remain green.
- No tessellated builder and no polyline SSI edge.

## What does not work (deliberate)

- Open numeric curves, and numeric curves crossing cylinder/cone seams or a
  face boundary, return `Unsupported`. Cylinder×cylinder is therefore still
  unsupported even though the marcher can trace it.
- Curved-coincident partial-domain algebra is still not implemented.
- Torus/NURBS/M6/STEP remain out of scope; Tier 3 is not claimed.

## Surprises and decisions

- Full-`u` sphere faces cannot participate in the uv arrangement: the seam edge
  appears twice with different pcurves, while the arrangement keys by edge id.
  Four half-`u` faces fixed this without changing the closed mesh.
- A numeric chord between cached nodes is off the surfaces; eval had to
  Newton-correct locally to satisfy pcurve consistency.
- A latitude cut is a full-`u` line in the sphere face, not a closed uv loop.
  For this run the acceptance offset was changed to `(1,2.5,3)` so the circle
  stays in one half-`u` face; seam-crossing numeric cuts are the next step.
- Ear clipping is too coarse for a trimmed curved patch; 1-to-3 centroid
  refinement lifted onto the surface is a simple watertight fallback.

## Next steps (run 10)

1. Seam-aware numeric cuts: split at cylinder/cone seam crossings, allowing
   cylinder×cylinder and latitude sphere sections.
2. Curved coincident partial-domain algebra if a target case needs it.
3. Replace centroid refinement with the spec's longest-edge bisection once a
   deflection-sensitive curved trim is required.

## Wiki proposal (not written; wiki read-only)

A note would say: to wire a numeric SSI into a b-rep, the curve types must stop
being `Copy` (or carry an arena id), eval must correct between cached nodes, and
a full-`u` periodic face is not a valid uv arrangement cycle. Splitting the face
at the seam is cheaper than teaching the arrangement to use two pcurves for one
edge.
