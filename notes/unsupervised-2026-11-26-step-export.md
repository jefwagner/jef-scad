# Unsupervised run 2026-11-26 — STEP export

Branch `agent/step-export` (from `main` 1648b3c). Budget 6 steps / 14 commits / 3 h.

## What changed
`Node.export_step(path, units="mm", name=None)` writes an AP242 file with the exact b-rep: planes, cylinders, cones,
spheres, tori, linear extrusions (ellipse / Bezier profiles), lines, circles, ellipses and Bezier B-splines,
edges with `same_sense`, loops, advanced faces, closed shells, manifold solids and breps with voids, styled
items for face colors, the AP242 product structure. `units` labels the numbers (mm default, cm, m, in) and never
scales them. A numeric curved-curved intersection curve is a named error.

## Validation
`tests/step_reader.py` is an independent Part-21 parser and checker (closed loops, closed shells with each edge
used once per direction, vertices and edge samples on both surfaces, face orientation from the loop's vector
area, planar volume, agreement with the kernel). It accepts a hand-written unit cube and rejects an open shell,
a vertex off its surface, a dangling reference and a flipped face. 28 corpus parts at three scales pass.
**No CAD kernel read the files**: `cadquery-ocp` installed in a throwaway venv but could not load (`libGL.so.1`,
no root); installing another package to get an OpenCascade reader was refused by the sandbox. The manual
FreeCAD procedure is in `notes/step-validation.md`.

## Decisions
- AP242, mm default, `Node` only, named error for anything without an exact form (as agreed).
- `same_sense` per face from natural normals, not copied from the kernel's sense (a mirrored extrusion's arc wall
  has an inward natural normal; the kernel flips the sense, STEP's cylinder is always outward).
- Voids follow `BREP_WITH_VOIDS` (orientation `.F.`): the shell is written inside out.

## Open / stalls
- A read by a real CAD kernel (the point of the format) is still to do; likely first findings: the
  radius-0 `CONICAL_SURFACE` at the apex, `VERTEX_LOOP` pole caps, void-shell orientation.
- Numeric intersection curves (Steinmetz-type edges): an exact form does not exist; a B-spline interpolation would
  be an approximation, which the decision rules out.
- STEP import; `Mesh` export.

## Suggested next
Run `notes/step-validation.md` in FreeCAD and fix what it reports; then the conic parameter shift or closing the
disc-on-wall cases, or the NURBS fallback (which would also give numeric curves a STEP form).
