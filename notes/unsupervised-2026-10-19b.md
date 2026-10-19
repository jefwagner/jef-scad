# Unsupervised run, second leg — 2026-10-19

**Tier reached: 1.5 (accepted), with M5 partial.** M5.a (acceptance ledger) and
M5.b (selection, multi-solid) are green; M5.c (union/intersection with partially
overlapping coincident faces) is blocked and documented.

- Branch `agent/run-2026-10-19`, restart commit `aefc79b`, revised cap $11.00.
- Final spend: see the email line (about $4.59 at the last check; the cap was
  not approached).

## What works

- Tier 1 and 1.5 unchanged and green: the glyph-in-cuboid flush/poke cases, the
  dice STL path, and the viewers.
- Curved primitives through the Python API: `sphere(r)` is a subdivided
  icosahedron (0.86% volume error at r=5); `cylinder(r,h)` and `cone(r,h)` are
  64-gon extrusions/pyramids. Volumes for all three are within the 1% oracle.
- Cube minus cylinder, including the coincident top-cap case (cylinder driven
  through the top face), and cylinder cut into two solids by a mid block.
- Selection: `select_contains`, `select_largest`, `select_closest_to`; a probe
  outside every solid returns an empty Node.
- Clean `cargo fmt --check`, zero `cargo clippy` warnings, 52 Rust tests,
  57 Python tests, 2 expected failures.

## What does not work

- **Union and intersection of solids that share part of a face plane**
  (`tests/test_tier2.py::test_union_overlapping_cubes`,
  `::test_intersection_overlapping_cubes`, and the two `#[ignore]`d Rust tests).
  The shared patch has to be trimmed, which needs cuts that terminate on a face
  rim and, for difference, SSI segments that lie along a face boundary. The
  current clipper/arrangement does not consume those: candidates collapse to one
  cell or the result keeps orphan/duplicated edges and the watertight check
  rejects it. This is the one Tier 2 gate that is unmet.
- Analytic curved surfaces are not meshed or boolean-cut: `Surface::{Cylinder,
  Cone, Sphere}` exist with eval/derivatives, ray-cast and PIS support, but no
  builder or mesher path uses them for booleans. M5.d was not started.
- `revolve` is absent.

## Tests

- `cargo test`: 52 passed, 0 failed, 2 ignored.
- `pytest -v`: 57 passed, 2 xfailed (`strict=True`).
- `cargo fmt --check`: clean. `cargo clippy --all-targets`: no warnings.

## Surprises

- The spec's "cylinder r=5,h=20 − block z∈[-1,1]" assumes a centred cylinder;
  this kernel's extrusion puts the base at z=0, so the block must be moved to
  cut the middle. Corrected in the test, oracle unchanged.
- The mesh bounding box was inflated by vertices from geometry dropped by a
  boolean, because the mesher sampled every edge in the context. Fixed by
  sampling only edges used by the selected faces.
- The expensive part is not curved geometry at all — it is the coplanar
  arrangement. Decomposing union/intersection into differences (`a ∪ (b − a)`,
  `a − (a − b)`) does not dodge it, because `b − a` hits the same partial
  coincidence.

## Next steps

1. Finish the arrangement: accept SSI segments that lie on a face rim, add
   them as cuts to the face where they are interior, and split the rim at the
   chord endpoints so the two halves share a vertex. Then re-enable the two
   `#[ignore]`d difference/union tests and remove the `xfail` markers.
2. M5.d: native cylinder/cone builders and uv-grid curved meshing, so the
   curved results are analytic rather than faceted.
3. `revolve`, then M6 (torus, NURBS ellipsoid fallback, tangency, deflection
   sweep).

## Wiki proposal (not written, wiki is read-only this run)

A lab note would say: "jefscad2 reaches Tier 1.5 with a partial Tier 2; the
lesson is that coplanar/boundary-terminating arrangement, not curved surfaces,
is the dominant cost. Accepted tests are split into green, expected-fail, and
ignored, with the failing mechanism recorded in-tree."
