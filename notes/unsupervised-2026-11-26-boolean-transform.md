# Unsupervised run 2026-11-26 — b-rep transform of boolean results

Branch `agent/boolean-transform` (from `main` e63f1b7). Budget 6 steps / 14 commits / 3 h.

## What changed
`translate`, `rotate`, `scale` (and reflections) now work on boolean and select results. One rule
table in `geom.rs` says how every surface, curve and pcurve maps under an affine `M`
(`Surface::transformed` with a `UvRemap`, `Curve3::transformed`, `Curve2::transformed`);
`Context::transform_set` applies it to a compiled solid set; the Boolean/Select arms compile in their own
frame and map a clone, so a pattern is one compile plus cheap transforms (12 engraved cubes: 0.12 s vs 0.67 s
engraved in place). Reflections of primitives go through the same path (world mirror applied to the primitive
built at `R * xform`). Spec `geometry.md` §5 is the rule table.

## Matrix before / after
`tests/test_boolean_transform.py`: 11 parts x 11 maps (+ operand/chain/color/repr, mirrors of every primitive,
scale sweep 1e-6..1e6, pattern, bracket). Baseline: every cell raised `transform of a boolean result is not
implemented`. After: all exact or a named error (see run-status).

## Decisions
- b-rep transform rather than pushing the matrix to the leaves: no recompile per placement, and a boolean that
  removed the unscalable surface can be stretched. No leaf fallback (named error instead).
- The surface sense flips iff `det(M) * det(R) < 0`; loops reverse under a reflection; the edge parameter never
  changes, so arcs map to arcs or to ellipses only when the images of `ref_dir`/`perp` stay orthogonal.
- Cylinder stretched unequally across its axis becomes a finite elliptic `Extrusion` over the height range of
  its faces.

## Open / stalls
- A rotation followed by a non-uniform scale of circles/cylinders (the image conic needs a parameter shift):
  named error; the leaf route handled it. A parameter shift on edges, pcurves and `Curve2::Line`/Bezier
  (their domain is [0,1]) is the design work.
- A curved-curved intersection curve ending up on an elliptic wall (closest point ~1e-5): refused.
- Sphere, torus, elliptic cone under a non-uniform scale: named errors (NURBS fallback; the rule signature
  has room for a NURBS result).

## Suggested next
Parameter shift for conics (closes rotation-then-scale), then the canonical-primitive + `transform_set`
refactor (the primitive builders shrink to unit shapes), then the NURBS fallback in the rule table.
