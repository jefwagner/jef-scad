# Tolerance audit (scale robustness)

Status: Step 2 of the 2026-11-24 scale-robust-booleans run. Line numbers are
approximate (they drift); search for the constants.

## Headline finding

The unit-scale engraving failures in `notes/scale-sensitivity-booleans.md` were
**not** primarily a tolerance problem. The dominant cause was a units bug in
`boolean.rs::edge_face_intersections`: crossings were projected with the
*plane-frame* uv (`project_to_plane`, world units) and then classified against
`brep::face_uv_contours`, which are in the face's *natural* uv. For a
line-extrusion (planar ruled) tool wall the natural `u` is the normalized
segment parameter in `[0, 1]`, so a crossing of a workpiece edge with the wall
*plane*, far outside the wall, tested as "inside" whenever its world distance
along the wall was below 1. The workpiece's own edges were split with spurious
vertices, which broke the mesher. Results depended on the exact geometry and
scale (e.g. octahedron at s = 0.5, 1.0, 1.2, 1.5 failed on different faces;
s >= 2 happened to pass). Fixed by using `project_to_surface`.

How it was found: exact power-of-two scaling must give identical behaviour for
any purely relative tolerance. It did not (s = 1 failed, s = 2 passed), which
pointed at a mixed-units comparison rather than an epsilon.
`tests/test_scale_robust.py::test_untouched_octahedron_faces_gain_no_vertices`
pins it (fails with the bug at 2 of 4 scales).

## Changes made

| Where | Was | Now | Why |
|---|---|---|---|
| `boolean.rs` `edge_face_intersections` | plane-frame uv vs natural-uv contours | `project_to_surface` | units mismatch (above) |
| `tolerance.rs` | — | `MIN_SCALE = 1e-30` | single floor that only prevents a zero length scale |
| `.max(1.0)` length-scale floors in `boolean.rs` (scene scale, face bbox), `pis.rs`, `pip2d.rs`, `mesher.rs` (span, extrusion eps, uv scale, pcurve tol), `brep.rs` (edge endpoints, loop eps, pcurve consistency), `path.rs` (nesting diag, arc start), `refine.rs` | implicit "model is ~1 unit" | `MIN_SCALE`, or the magnitude of the coordinates involved | tolerances stayed absolute for models below 1 unit |
| `brep.rs` pcurve consistency | `1e-7 * r + 1e-12` absolute term | `1e-7 * r`, r includes coordinate magnitude | absolute term; message now reports face, t, error, tolerance |
| `boolean.rs` `pair_overlap_area(..) > 1e-9` (2 sites) | absolute area | `positive_overlap_area`: `1e-9 * (smaller face diagonal)^2` | area contact vs edge/point contact is a relative notion |
| `boolean.rs` `bbox_contains` margin `1e-9` | absolute | `1e-9 * diagonal` | |
| `boolean.rs` `face_loops_uv` point dedup `1e-9` | absolute | `1e-9 * face diagonal` | |
| `mesh.rs` triangle "zero area" `cross <= 1e-14` | absolute | `<= 1e-18 * longest_edge^2` | see note below |
| `python/jefscad/dice.py` `_MIN_TOOL_OVERCUT = 1e-3` | absolute overcut | `1e-3 * depth` | 100% of a 1e-3-sized die, 0.001% of a 1e3 one; at 1e3 it caused a pcurve-consistency error exactly equal to the overcut |

Note on the `mesh.rs` check: a relative `1e-14` was tried first and failed
existing tests (`test_engrave_one_face_volume`, 1e4 labels). The old absolute
`1e-14` never fired on large models, so nearly-collinear **sliver triangles
(relative area ~1e-16) already exist in valid meshes at normal scale**. The
check is now strictly "genuinely zero area". Those slivers are a mesher quality
matter (see `notes/mesh-triangulation-slivers.md`), not changed here.

## Left as is, deliberately (dimensionless or already relative)

- `tolerance::Tolerance { eps_rel: 1e-10, abs_floor: 1e-12 }` and `dist()`:
  relative with a floor that is far below any physical length. Call sites were
  the problem, not the type.
- `snap = 1e-6 * scene_scale`, `bbox_overlap(.., 1e-9 * scene_scale)`,
  `1e-9 * edge_len` / `1e-9 * span` split dedup (parameter-space, relative).
- Cosine/dot thresholds against unit normals (`1e-12`, `1e-9 * la * lb`):
  dimensionless.
- `TANGENT_ANGLE_EPS`, `angular_deflection`: angles.
- `mesher.rs` linear deflection `bbox.diagonal() * 1e-3`: relative. (The
  absolute `1e-3` in `MeshParams::default()` is only used by Rust tests.)
- Periodic-u comparisons (`1e-9 * 2π`): angles.

## Still absolute or unit-assuming (open)

- `boolean.rs`: `(0.004 * scale).max(1e-4)` marching step (curved SSI path, two
  sites); `1e-12`/`1e-14`/`1e-15` degeneracy tests on uv-space areas and
  coefficients (`add_cut_segment`, ellipse/cone sections, region-area checks);
  `ts.dedup_by(.. <= 1e-12)`; `> 1e-12` polyline point dedup.
- `numeric.rs` (curved SSI marching): `scale = p.length().max(1.0)` in about
  seven places. Relative to coordinate magnitude, but floored at 1.
- `geom.rs` / `raycast.rs`: polynomial-root normalizations floored at 1.0.
- `quality.rs:151`, `linalg.rs`: relative with a `1.0` floor.
- Anisotropic natural-uv tolerances: extrusion faces have `u` in `[0, 1]` and
  `v` in model units, but `pip2d`/`brep` use one isotropic eps from the uv
  bounding-box diagonal. This is the likely cause of the remaining failure
  below.

These were left because they sit on the curved-SSI path (track 4's other half)
and the planar/engraving matrix does not reach them. Changing them without
curved-boundary tests risks regressions.

## Practical scale range after this run

Octahedron with 8 square engravings / 8 glyph labels, validated watertight and
volume-scaling as `s^3`:

| s | squares | labels |
|---|---|---|
| <= 1e-8 | `open result` error (**no longer silent**; the tool itself now meshes) | not tried |
| 1e-7 .. 1e4 | ok | 1e-4 .. 1e5 ok (smaller not tried) |
| 1e5 | `cut pcurve leaves its face uv domain` (xfail, documented) | ok |

Update (`compile-cache` run): the 1e-8 case returned the uncut solid because the
tool solid itself was junk: a 3e-9-wide extrusion could not be meshed (absolute
`1e-16` uv-area floor in `mesher.rs::ear_clip`), and several region/point
thresholds in `boolean.rs` (`1e-15` uv area in `split_face_candidates` and
`component_volume`, `1e-12` duplicate-point distance in `points_of`) were
absolute. They now scale down for loops smaller than one uv unit
(`uv_area_eps`), which moved the working range from 1e-6 to 1e-7. Below that
the boolean still fails (two attempts used; stall rule), but a difference whose
tool has a vertex strictly inside the minuend can no longer return the uncut
solid silently (`ensure_not_silent_noop`).

## Curved-surface scale sweep (anisotropic-uv run, Step 4; measurement only)

`tests/test_scale_curved.py`: configurations that pass at unit scale in
`test_curved.py` / `test_tier2.py`, with every length multiplied by `s`. Cell =
ok, or the observed failure (xfail with that reason).

| case (curved surface pair) | 1e-4 | 1e-3 | 1e-2 | 1 | 1e2 | 1e3 | 1e4 |
|---|---|---|---|---|---|---|---|
| cube − cylinder, cap flush (plane/cyl, analytic) | ok | ok | ok | ok | ok | ok | ok |
| cube − cylinder, interior | ok | ok | ok | ok | ok | ok | ok |
| cylinder cut in two (plane/cyl) | ok | ok | ok | ok | ok | ok | ok |
| Steinmetz bicylinder (cyl/cyl numeric SSI) | mesh is empty | sample on boundary | sample on boundary | ok | ok | pcurve inconsistent | pcurve inconsistent |
| truncated Steinmetz | volume 1.1% off | volume 1.1% off | volume 1.1% off | ok | open result (4 coedges) | pcurve inconsistent | pcurve inconsistent |
| sphere ∩ sphere lens (sphere/sphere numeric SSI) | ok | triangulate | triangulate | ok | ok | ok | ok |

Reading: **analytic plane-vs-cylinder booleans are fully scale-robust**; every
failure is on the numeric SSI path (`numeric.rs`, marching step `(0.004 *
scale).max(1e-4)`, `1e-12`..`1e-15` tests) and shows the absolute-threshold
signature (failures that appear/disappear non-monotonically with scale, or only
at one end). The marching-step floor of `1e-4` is a 100% step at s = 1e-4 and
explains the small-scale cells; the large-scale pcurve errors look like an
absolute `1e-?` check against a fixed-sample polyline.
