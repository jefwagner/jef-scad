# STEP export: what was checked, and how to check it in a CAD tool

`Node.export_step(path, units="mm", name=None)` (`src/step.rs`) writes an AP242 file
(`AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF { 1 0 10303 442 1 1 4 }`).

## Checked in this repository (2026-11-26)

`tests/step_reader.py` is an independent Part-21 parser and B-rep checker; `tests/test_step_export.py`
runs it on 28 corpus parts (every primitive, extruded line / arc / ellipse / Bézier outlines, a glyph,
revolves including a torus, partial sweeps and a groove, booleans with bores and voids, two solids, the
engraved die, a two-glyph die, a convex hull, mirrored / stretched / rotated parts), each at scales 1, 1e-3
and 1e3. The reader checks:

- references resolve, entity ids are unique, the schema and length unit (mm, cm, m, inch) are right;
- every edge loop is closed in 3D with the orientation flags applied (a bound with orientation `.F.`
  is walked backwards);
- every closed shell uses each edge exactly twice, once in each direction (a seam is two uses in one loop);
- the vertices and 24 samples of every edge lie on the edge's curve and on **both** faces' surfaces
  (point-on-surface functions for plane, cylinder, cone, sphere, torus and linear extrusion);
- each face's outward normal (the surface's natural normal `Su x Sv` times `same_sense`) agrees with its
  outer loop (the loop's vector area, counter-clockwise from outside, against the average surface normal);
  the reader rejects a face whose `same_sense` is flipped, an open shell, a vertex off its surface and a
  dangling reference (fixtures in the test file);
- agreement with the kernel: solid count, face count, per-kind counts of curved faces, bounding box (2% of the
  diagonal), and the exact planar volume by the divergence theorem for single planar solids.

## Pcurves (2026-12-18)

Since the run `agent/2026-12-18-step-pcurves`, every edge is written with a pcurve on each
face it bounds (`spec/meshing-export.md` §6.4, "Pcurves"). `tests/step_reader.py` reads them:
for every edge on every face, the surface evaluated on each of the edge's pcurves on that
face must lie within half the declared uncertainty of the 3D curve at the same parameter (a
numeric edge's at 17 samples per span of its B-spline). Where the surface on a pcurve is
already within the point-on-surface bound, the reader takes it as the proof and doesn't
project the point; elsewhere it projects as before, so the check is never weaker. That made
the reader fast on the B-spline surfaces: an elliptic torus alone 3.8 s -> 1.1 s, cut by a
tilted plane 128 s -> 3.1 s. `tests/test_step_pcurves.py` also checks that the reader reports
a pcurve moved by 0.01 (an exact one, a fitted one, a numeric edge's), and that OCP holds
the written pcurves (except on planes and at poles, where OCP builds its own).

OCP has been in the container since 2026-12-15 (`cadquery-ocp-novtk`), so the section below
on what was not checked is partly superseded: OCP reads the whole corpus and every grid cell
back (`notes/grid-2026-12.md`).

## Not checked here

- **No CAD kernel read these files.** `cadquery-ocp` installed in a throwaway virtualenv but could not
  be imported (`libGL.so.1` is missing and there is no root to install it); installing another package for an
  OpenCascade reader was declined by the sandbox. So the optional OCP gate did not run.
- Volumes of curved solids from the STEP faces were not recomputed independently; the loop-orientation check
  is a necessary condition, not a proof.
- Conventions that a real CAD reader may be stricter about: a `CONICAL_SURFACE` with radius 0 at its placement
  (the apex), `VERTEX_LOOP` bounds of a sphere pole cap, the orientation convention of `BREP_WITH_VOIDS`
  shells (written inside out with `ORIENTED_CLOSED_SHELL(.F.)`), and a degenerate-edge-free loop on a sphere.

## Manual gate (FreeCAD)

```bash
# 1. export from Python
python -c "import jef_scad as js; js.difference(js.cuboid(4,4,2), js.cylinder(radius=0.5, height=4).translate(2,2,-1)).export_step('/tmp/part.step')"

# 2. import, check validity and print volume, area and bounding box
freecadcmd -c "
import Part
s = Part.read('/tmp/part.step')
print('valid:', s.isValid(), 'closed:', s.isClosed())
print('solids:', len(s.Solids), 'faces:', len(s.Faces))
print('volume:', s.Volume, 'area:', s.Area)
print('bbox:', s.BoundBox)
"
```

Expected for that part: one valid solid, 8 faces (top, bottom, four walls, the bore's two halves), volume
`4*4*2 - pi*0.25*2 = 30.43`. Run it on the engraved die (`tests/test_step_export.py::engraved_die`) and on a
revolve with a torus face too; report any `isValid()` false or a wrong volume, which would be a convention
the in-repo reader is more lenient about.
