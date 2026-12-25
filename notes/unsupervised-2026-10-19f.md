# Unsupervised run 6 — 2026-10-19 (exact surfaces: convention only)

**Tier: 2 retained; the exact-surface transition has not started.** Only Step 1
of the approved goal landed: the
coordinate convention. Steps 2–4 (exact cylinder/cone/sphere builders, curved
meshing, curved-surface tests) were not completed — the session's context ran out
mid-way through the cylinder builder and the half-written code was reverted.

- Branch `agent/run-2026-10-19`, start `b151ec2`, final spend **$5.4857** of
  $11.00. Stopped on context, not budget.

## What landed

- Convention: **linear dimensions run `0 → L`, circular dimensions are centred on
  the axis.** `cuboid(w,d,h)` spans `(0,0,0)..(w,d,h)`; extrusion/cone bases stay
  at `z=0`; spheres stay centred at the origin.
- `build_cuboid` moved to `0..L`; every affected Rust test, Python test, probe,
  glyph placement and `examples/dice.py` re-baselined.
- Spec: `python-api.md` states the convention; `acceptance.md` states the new cube
  bbox and probe points.

## What did not land

- Exact `build_cylinder` / `build_cone` / `build_sphere`, the removal of the
  tessellated builders, curved meshing (§4.3 standard patch grid), and the
  curved-surface PIS/raycast tests.
- The §8 curved acceptance tests therefore still run on the tessellated
  primitives, i.e. the *old* compromise is still in place. Nothing was deleted or
  weakened.

## Tests

- `cargo test` 64 passed, 0 failed, 0 ignored.
- `pytest` 66 passed, 0 xfailed.
- fmt clean; clippy warning-free.

## Findings worth carrying forward

- A hemisphere face's `uv` domain is a rectangle whose pole side collapses: the
  loop is the equator plus a **degenerate pole edge** (constant 3D curve,
  full-`u` pcurve). The generic ear-clipping path degenerates on that zero-area
  uv polygon, so the §4.3 *standard patch grid* must be implemented together with
  the sphere builder, not after it.
- Cylinder and cone are straightforward by contrast: their half-face boundaries
  are straight lines in `(u,v)`, so the existing triangulation path can mesh them
  as soon as the builders exist.
- Step 1 was almost entirely mechanical re-baselining (about 25 test edits); the
  kernel change itself was a handful of lines.

## Next steps (run 7)

1. `build_cylinder_exact` + `build_cone_exact` (2 lateral half-faces + caps;
   half-arc rims; seam edges), plus the Python bindings replacing the 64-gon
   wrappers, and the §8 curved tests converted to strict `xfail`.
2. §4.3 step 0: standard patch grid per face type (this unblocks the sphere).
3. `build_sphere_exact` (two hemispheres with degenerate pole edges) + pole
   meshing, then the curved-surface PIS/raycast test suite.

## Wiki proposal (not written; wiki read-only)

A note would say: the convention change was cheap and mechanical, but the sphere
pole forces meshing and builder design to move together — a b-rep edge that is
geometrically a point produces a degenerate uv domain that the generic path
cannot triangulate, so "exact surface first, meshing later" holds only while the
face's parameter domain is non-degenerate.
