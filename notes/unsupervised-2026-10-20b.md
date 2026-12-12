# Unsupervised run 8 — 2026-10-20 (curved SSI and Tier 2 re-earned)

**Tier: 2 re-earned on exact surfaces.** Analytic plane–curved SSI and
curved-face splitting are green; all seven former strict xfails now pass. The
curved–curved numeric marcher is present but not yet wired into booleans, so
Tier 3 is not claimed.

- Branch `agent/run-2026-10-20`, start `55b3338`, final spend **$0.46** of the
  $6.00 session cap (cumulative ≈$5.93). Stopped on completion.

## Steps completed

1. **Curve taxonomy and analytic plane–curved SSI.**
   - `Curve3::Ssi(SsiCurve3)` with a copyable `SsiKind::{Line, Ellipse}` and
     `Ellipse3` in eccentric-anomaly form.
   - `Curve2::Ssi(SsiPcurve2 { surface: ProjectSurface, curve })` evaluates by
     projecting the exact 3D curve; no sampled or polyline SSI edge.
   - Plane–cylinder: exact ellipse/circle section, split into half-ellipse arcs
     per lateral half-face. Rim sections reuse the existing rim edge and add
     only the plane coedge, matching the flush-cap identity rule.
   - Plane–sphere: exact circle. Plane–cone: exact ellipse from the implicit
     cone quadric, with the other nappe rejected; parabola/hyperbola are
     `Unsupported`.
2. **Curved-face splitting and Tier 2.**
   - Cut curves feed the existing uv arrangement; anti-aligned outer loops and
     two-edge cycles are handled.
   - Seven strict xfails removed. The coincident top-cap, interior-cylinder,
     two-solid cut, union/intersection and three selection cases all pass with
     their original oracles.
3. **Curved–curved numeric SSI.**
   - `src/numeric.rs`: 3D arc-length march, Newton correction against both
     surfaces, cached deterministic nodes, tangency/stall/seed checks, closed
     curve detection.
   - Tests: sphere–sphere circle closed and on both surfaces, determinism,
     pcurve projection onto both surfaces, tangency degeneracy, off-surface
     seed rejection.
   - **Not wired into booleans.** `Curve3` would need an arena-backed numeric
     variant to keep `Copy`; the goal allows recording the blocking wiring.

## What works

- `cargo test`: **85 passed, 0 failed, 0 ignored**.
- `pytest`: **67 passed, 0 xfailed**.
- fmt clean; clippy warning-free.
- Tier 1/1.5 planar, glyph, dice, contact and selection cases remain green.
- All curved §8 acceptance cases pass on exact surfaces; no tessellated builder
  and no polyline SSI remain.

## What does not work (deliberate)

- Curved–curved booleans still return `Unsupported` (numeric marcher not wired).
- Partial overlap of coincident curved faces is not resolved; exact planar
  coincidence and the acceptance cases are. This remains a clean `Unsupported`.
- Plane–cone parabola/hyperbola, partial sections that leave a face, and
  plane–sphere circles crossing the equator between hemisphere faces are
  `Unsupported`.
- Numeric SSI pcurves, curved NURBS/torus, M6 and STEP remain out of scope.

## Surprises and decisions

- The cylinder top-cap case initially duplicated the rim because the plane
  section lies exactly on the lateral face boundary. The correct rule is the
  glyph/flush rule: reuse the existing edge, add the missing coedge. Edge
  selection by endpoints alone was ambiguous because the two rim half-arcs share
  endpoints; matching the curve midpoint fixed it.
- The existing arrangement assumed Aligned faces (CCW outers) and cycles of at
  least three edges. Cylinder caps are AntiAligned, and a full circle cut by two
  half-ellipses is a two-edge cycle. Both assumptions had to be made
  sense-aware/count-aware.
- The numeric marcher's first correction solver had a Cramer sign/axis bug;
  fixing it made the Newton step converge, then the only remaining issue was
  choosing a non-tangent seed and a step budget long enough to close the circle.

## Next steps (run 9)

1. Arena-backed numeric curve variant (`Curve3::Numeric(NumericId)`) so the
   marcher can feed the boolean arrangement without breaking `Curve3: Copy`.
2. Curved–curved boolean acceptance (e.g. two crossing cylinders), with the
   same two-coedge and watertightness oracles.
3. Curved coincident partial-domain algebra if a target case needs it; otherwise
   keep the explicit `Unsupported`.

## Wiki proposal (not written; wiki read-only)

A note would say: once analytic SSI exists, curved splitting is mostly the
existing planar arrangement plus two sense/count corrections (anti-aligned
outers, two-edge cycles). The dangerous cases are boundary-coincident SSI
sections and edge identity: reuse the existing rim edge and add the missing
coedge rather than creating a second edge with the same endpoints.
