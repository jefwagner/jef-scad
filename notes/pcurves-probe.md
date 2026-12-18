# STEP pcurves: the probe (2026-12-18, step 1)

Goal `goal-2026-12-18-step-pcurves`, decision 3: before writing the exporter, write
pcurves for G-5's lens by the smallest means that works, read it back through OCP, and
find out whether OCP uses them. If it ignores or rebuilds them, the run stops.

**Result: OCP uses written pcurves, and with them the lens reads back within 1.0e-9 of
its closed form (was 2.8e-5). The stop rule doesn't hold.**

## Method

The lens is `sphere:sphere:intersection:overlap:none`: two spheres of radius 0.5, one
moved by (0.31, 0.23, 0.17), closed form `pi (4r + d)(2r - d)^2 / 12` = 0.2119761378.
jefscad writes it as 8 faces (each sphere's cap is split at its seam meridian and
equator) and 16 edges, all `CIRCLE`s, on two `SPHERICAL_SURFACE`s.

The smallest means was a post-processor, not the exporter: `probes-2026-12/pcurve_probe.py`
reads jefscad's file and rewrites every `EDGE_CURVE`'s curve as
`SURFACE_CURVE('', circle, (PCURVE, PCURVE), .CURVE_3D.)`. Each `PCURVE` is a cubic
B-spline in the sphere's ISO 10303-42 `(u, v)`, interpolating N equally spaced samples
of the circle in the circle's own parameter, over the range a reader finds from the
vertices (the start in `[0, 2 pi)`). It is the same form OCP's own writer uses for the
lens (`pcurve_lens.py` writes that file: `SURFACE_CURVE(..., .PCURVE_S1.)`, B-spline
pcurves whose knots lie in the circle's parameter range). `pcurve_used.py` lists, for every
edge on every face of the shape OCP reads, the type and pole count of the pcurve OCP
holds: a pcurve of N poles is the one written; a 25-pole B-spline or a line is OCP's own
projection.

## Measurements

OCP's volume (`BRepGProp.VolumeProperties`, 1e-10), relative to the closed form, and the
pcurves OCP holds (32 edge uses):

| file | written pcurve's worst 3D deviation | OCP's volume | OCP's pcurves |
|---|---|---|---|
| jefscad's, no pcurves | — | −2.814e-5 | 17 B-splines of 25 poles, 15 lines (its projections) |
| N = 9 | 8.0e-3 | −2.818e-5 | 26 written, 6 rebuilt (25 poles) |
| N = 17 | 2.9e-3 | −2.812e-5 | — |
| N = 40 | 4.7e-4 | −2.815e-5 | 28 written, 4 rebuilt |
| N = 200 | 1.8e-6 | **−1.02e-9** | **all 32 written** (200 poles) |
| N = 200, each edge's two pcurves swapped | 1.8e-6 | −1.02e-9 | all 32 written |

The declared uncertainty of the file is 1.77e-6; OCP's edge tolerances stay at its floor,
1e-7. All reads are valid (`BRepCheck_Analyzer`), one solid.

## What it shows

- **OCP uses the written pcurves** when they are accurate, and the lens's volume is then
  exact to 1e-9. The G-5 error is OCP's projected pcurves near sphere A's pole (the cut
  circle passes 0.0128 from it), as the backlog guessed.
- **OCP checks each pcurve and rebuilds the ones that don't fit its edge.** A coarse fit
  is partly replaced by OCP's own projection, and then the volume is as wrong as with no
  pcurves. So the exporter's fit has to be tight; the goal's bar (within half the declared
  uncertainty, here 8.9e-7) is under the 1.8e-6 that OCP accepted everywhere.
- **The order of an edge's two pcurves doesn't matter to OCP**, even when both lie on one
  surface entity (the edges between two quarter faces of one sphere, including the seam
  meridian, where one side is at `u = 0` and the other at `u = 2 pi`): OCP matches a
  pcurve to its face by geometry. So the exporter can keep one surface entity per kernel
  surface (`test_step_uncertainty.py` counts them).
