# Remaining work

Status: active roadmap  
Last updated: 2026-12-12 (absorbed into jefscad; no code change since 2026-11-26)  
Baseline: `cargo test` 222 passed / 2 ignored; `pytest` 2448 collected, 0
failures, 22 xfailed, 42 skipped, ~5 min (the 2026-11-26 gap close-out run).

See `notes/coverage/` for the feature/surface/intersection coverage matrices
(what exists, what is tested, what is missing).

This file is the single running inventory of work not yet finished. Update it
when an item lands: tick the item, move it to the completed section, and record
any decision that changes later work. Keep detailed design history in the
per-topic notes and link to it rather than duplicating it here.

Suggested definitions:

- **Done** — implemented, tested, and reflected in the public API/docs.
- **Partial** — some cases work, but the stated scope is not complete.
- **Deferred** — understood, not scheduled; the reason is recorded.
- **Open decision** — needs a product/design choice before implementation.

## Suggested order

1. ~~`Node` debug/tree output~~ (done 2026-11-01).
2. ~~MeshViewer QOL: camera, limits, lighting~~ (done 2026-11-01).
3. ~~Color metadata through b-rep → mesh → viewer~~ (done 2026-11-01).
4. **Polytope dice robust enough to print — the MVP.** The workflow exists
   (`convex_hull`, `jefscad.dice`, `examples/dice-polytope.py`); open from
   that run (`notes/design-decisions.md`, "Dice-polytope helper run"):
   multi-island engraving is order-sensitive (the one-difference workaround
   holds), small text on oblique faces can leave sliver faces, and planar
   caps need a robust constrained triangulation rather than bridging
   fallbacks.
5. SSI completeness: a non-manifold-edge policy for solids touching along an
   edge, extrusion-vs-curved, plane–cone non-ellipse sections, coincident
   curved faces, degeneracy coverage (track 4).
6. Surface breadth: the constrained NURBS fallback, general `Revolution`
   for Bézier / elliptical profiles (track 5).
7. STEP export beyond the first slice (done 2026-11-26): a real CAD-kernel
   read, numeric intersection curves, the Tier 3 surfaces (track 6).
8. Full rustdoc/Sphinx/ReadTheDocs/stubs (track 7).

The crate rename (`jefscad2` → `jefscad`) is in `backlog.md`, not here.

Items 5 and 6 are coupled. Item 7's Tier 3 surfaces follow item 6 because
STEP maps the surface taxonomy. Documentation is last, except for incremental doc comments and
type stubs during development.

---

## 1. Diagnostics: `Node` debug and pretty print — DONE 2026-11-01

Current state: implemented on `agent/run-2026-11-01-node-debug`.

- [x] **One-line debug expression** — `repr(node)` prints a complete,
      copy-pasteable lowercase Python expression:
      `union(cone(radius=2, height=5).translate(1, 0, 0).rotate((0, 1, 0), 0.5), cuboid(dx=10, dy=10, dz=10).scale(2))`.
- [x] **Tree pretty print** — `str(node)` shows a Unicode box-drawing hierarchy;
      transforms are chains attached to their node, not tree levels.
- [x] **Path2D diagnostics** — `repr(path)` is a builder-chain expression;
      `str(path)` is a contour/segment/bounds summary.
- [x] **Large payloads** — `str` truncates long transform chains, hull point
      lists, and boolean child lists with `... (+N more)`; `repr` is complete.

Resolved decisions:

- `__repr__` is the debug expression; `__str__` is the tree. No extra public
  `tree()`/`debug_repr()` methods.
- Transforms are collapsed into per-node chains, not shown as tree levels.
- The expression uses lowercase Python API spelling so it is valid copy-paste
  Python (`eval(repr(node), vars(jefscad))`).
- The AST stores transform commands; `Mat4` is constructed only when compiling
  to the b-rep. Floats use `ryu`; tree connectors are UTF-8 Unicode.

Dependencies: none. Completed before the color/MeshViewer tracks.

---

## 2. Node colors carried into meshes and the viewer — DONE 2026-11-01

Current state: implemented on `agent/run-2026-11-01-colors`.

- [x] Opaque `Color` type with `space`, `components`, `rgb`, `rgb01`, and `hex`
      accessors. sRGB hex/RGB, OKLab, and OKLCh authoring/display; the internal
      tagged component vector is extensible to OKHSV/OKHLS/CMYK/CMYKW.
- [x] `Face.color` and `MeshFace.color`, propagated through `import_context`,
      face splitting, boolean reassembly, coincident-face merging, refinement,
      and legalization.
- [x] `Node.color(Color)` as node-entry metadata, not a separate AST node.
      Boolean/select result colors override child colors.
- [x] `Mesh.face_colors` per-triangle accessor.
- [x] Viewer payload v3 with a per-triangle RGBA color array; WebGL and canvas
      fallbacks both render explicit colors and preserve the default blue for
      uncolored faces.
- [x] Tests for inheritance through union/intersection/difference, transforms,
      selection, overrides, coincidence, refinement, and viewer payloads.

Resolved decisions:

- Per-face color with authoring helpers layered on top.
- Strict left/first-operand color for coincident faces, including `None`.
- `Color` objects use accessors; raw hex/numeric values are not accepted by
  `Node.color`.
- Default blue is preserved for uncolored faces; alpha is out of scope.

Dependencies: viewer payload changes overlap track 3. Colors are independent of
SSI/surface work.

---

## 3. MeshViewer QOL — DONE 2026-11-01

Current state: implemented on `agent/run-2026-11-01-viewer-qol`.

- [x] **Initial camera** — true isometric default with `+z` up:
      `yaw=-π/4`, `pitch=atan(1/√2)`, `zoom=1`.
- [x] **Initial zoom / fit** — projected-bounds fit with canvas aspect ratio and
      margin; visible Fit button; double-click reset.
- [x] **Camera persistence** — per-widget `camera` dict trait
      (`yaw`, `pitch`, `zoom`), constructor `camera=`, automatic trait updates
      on pointer-up/wheel-end/Fit/reset, and `get_camera()`.
- [x] **Marimo persistence pattern** — documented and demonstrated in
      `examples/mesh-viewer-camera.py` with `mo.state` and a save button.
- [x] **Angle limits** — pitch elevation `[-π/2, +π/2]` reaches top and bottom
      views; yaw is unbounded/periodic; zoom clamps to `[0.1, 10]`.
- [x] **Camera-relative lighting** — view-space headlight/upper-left by default,
      optional world-fixed `lighting="world"`.
- [x] Mesh updates auto-fit only before the first user interaction; afterward
      they preserve the camera.

Resolved decisions:

- Camera persistence is per notebook via explicit `camera=`/`mo.state`, not
  automatic across cell re-runs.
- Each `MeshViewer` owns its own camera; there is no global camera store.
- The orbit camera uses elevation semantics, not the old x-rotation pitch.

Dependencies: per-face color and payload v3 landed in track 2; this track
builds on that shader/payload path.

---

## 4. Remaining surface–surface intersections for booleans

Current dispatch supports:

- plane–plane;
- plane–extrusion (line/quadratic/cubic profiles);
- plane–cylinder, plane–cone, plane–sphere;
- curved–curved numeric SSI for cylinder/cone/sphere pairs;
- a numeric fallback for degenerate plane–cylinder cases.

Known missing or weak areas:

- Extrusion vs non-planar faces: extrusion × cylinder/cone/sphere,
  extrusion × extrusion, and curved-profile extrusions.
- Plane–cone parabola/hyperbola sections are unsupported; the numeric SSI path
  is the intended fallback.
- Coincident curved faces and partial curved coincidence are limited or
  unsupported.
- Torus/revolution/NURBS pairs once those surfaces exist.
- Tangent, seam-crossing, pole, multi-branch, and near-degenerate numeric cases.
- No curved–curved polyline fallback is permitted by the spec; degeneracies must
  return a clean error rather than a chord chain.

Capture this as an SSI support matrix:

| Surface A | Surface B | Status | Tests |
|---|---|---|---|
| plane | plane | done | existing |
| plane | extrusion | done (line/quad/cubic/arc) | existing, `tests/test_plane_arc_extrusion.py` |
| plane | cylinder/cone/sphere | done (ellipse cases) | existing |
| cylinder/cone/sphere | cylinder/cone/sphere | partial numeric | Steinmetz/bicylinder |
| plane | cone (parabola/hyperbola) | missing | — |
| extrusion | cylinder/cone/sphere | missing | — |
| extrusion | extrusion (non-planar) | missing | — |
| any | torus/revolution/NURBS | missing | — |
| coincident curved | coincident curved | partial/unsupported | — |

- [ ] Add the support matrix and keep it current.
- [x] Plane-bounded tools against cylinder / sphere / cone — done 2026-11-25
      (`agent/plane-curved-ssi`): 23-case matrix plus scaled and end-to-end tests
      (`tests/test_plane_curved.py`); exact-conic clipping, apex lines, flush
      equator, planar-wall pcurves. Open: plane through a cone's apex and the
      cone seam at large scale (DCEL node vs uv segment at the apex).
- [x] Curved–curved leftovers — done 2026-11-25 (`agent/curved-curved`): ball with a
      hole (any axis, blind, oblique), bar with a parallel bore, cone bores,
      symmetric sphere pairs; sphere–sphere, parallel cylinders analytic. Open:
      a section tangent to a sphere's equator or seam, a tool through the cone's
      apex (`tests/test_curved_curved.py`).
- [ ] Close the extrusion-vs-curved and extrusion-vs-extrusion cases (planar walls
      done; curved profiles remain).
- [x] Arc profile segments in the extrusion builder and plane SSI — done 2026-11-25
      (`agent/arc-extrusion`): stadium/D/ring/rounded-rectangle extrusions build,
      plane × arc wall via the plane–cylinder conic and `ProjectSurface::ArcWall`;
      strip meshing for partial-height walls; matrices at three scales. Open: a
      touching union with a curved outline (`boss-on-top`), arc wall × any curved
      surface, `d-hole-at-edge` at 1e-3.
- [x] Coverage matrices (`notes/coverage/`) and the probe pass (`tests/test_probes.py`)
      — 2026-11-25. Biggest probe findings: coincident curved surfaces fail
      (identical sphere/cylinder/cone), tangent cylinders fail, cone–cylinder
      parallel axes (3 coedges).
- [x] Coincident faces — done 2026-11-25 (`agent/coincident-faces`): touching and
      contained coplanar faces with curved outlines (boss on a plate, stacked
      cylinders), coincident quadrics (identical, coaxial equal-radius), tangent
      contact, the straight partial-overlap union; spec §7.6. Open: partial overlap
      of two *curved* coplanar outlines (boss over the plate edge), pinched results
      of internally tangent cylinders (difference, union).
- [x] Partial overlap of coplanar faces — done 2026-11-26 (`agent/coincident-partial`):
      flush/partial overlaps of straight outlines (L/T shapes minus flush cutters, steps,
      pockets, chained unions) and of curved outlines (boss, stadium, disc over a plate edge)
      by a per-cell §7.1 rule, vertex/edge welding of shared corners, cut lines split at
      boundary vertices; the partial-tube flush xfail is fixed. Open: a disc whose centre is on
      the plate's wall (a-b, intersection), the disc/plate-edge case at 1e-3, sphere/torus
      sweeps cut by a plane through the axis (`tests/test_coincident_partial.py`).
- [ ] Add numeric fallback for plane–cone non-ellipse sections.
- [ ] Define and test coincident curved-face semantics.
- [ ] Expand degeneracy coverage: tangency, poles, seams, multiple branches.
- [x] Revisit the open `notes/scale-sensitivity-booleans.md` failures as part of
      this track — resolved 2026-11-24 on `scale-robust-booleans`: units bug in
      `edge_face_intersections`, relative tolerances on the planar path,
      bbox-connected group partitioning, richer boolean errors, shape-aware text
      fit and `EngravingWarning`. See that note's "Resolution" and
      `notes/tolerance-audit.md`.
- [x] Curved-SSI scale audit — done 2026-11-25 (`agent/anisotropic-uv`): six
      curved configurations pass from 1e-6 to 1e6 (`tests/test_scale_curved.py`),
      after fixing mixed-unit thresholds in `numeric.rs`, `geom.rs`
      (`roots_quadratic`, `NumericPcurve2`) and `boolean.rs`. One xfail cell:
      truncated Steinmetz at 1e-6. Remaining absolute thresholds not reached by
      any case are listed in `notes/tolerance-audit.md`.
- [x] Squares/labels scale range — done 2026-11-25: per-axis uv tolerances in
      `pip2d::classify_sampled`; squares 1e-10 .. 1e10, labels 1e-8 .. 1e8.
- [x] Silent no-op difference — now an error (`ensure_not_silent_noop`,
      2026-11-24 `compile-cache`).
- [x] Flush (zero-overcut) tool caps — fixed 2026-11-24 (`compile-cache`):
      cuts along a face's own boundary are ignored.
- [x] Compile caching — done 2026-11-24 (`compile-cache`): per-node memoization;
      full pytest 3m28s -> 1m20s.

The hard part is not only computing the intersection curve; it is feeding open
and closed numeric cuts through face splitting, classification, and shell
reassembly without breaking watertightness.

---

## 5. Remaining surface types

Current `Surface` enum: `Plane`, `Extrusion`, `Cylinder`, `Cone`, `Sphere`.

Missing or partial from the spec:

- ~~Torus~~ — done 2026-11-26 (ring torus; STEP mapping, horn/spindle open).
- ~~`js.revolve` for lines and circular arcs~~ — done 2026-11-26; Bézier / elliptical
  profiles need the general `Revolution` surface (Tier 3).
- **Rational NURBS fallback** — for non-uniformly scaled arcs/cones/spheres and
  the general Tier 3 constrained-NURBS fallback.
- ~~Arc profile segments in extrusions~~ — done 2026-11-25 (planes only).
- ~~Elliptic cylinder via extrusion of an ellipse~~ — done 2026-11-26.
- **Non-uniform transform substitution** — cylinder/extrusion done 2026-11-26;
  cone/sphere/revolution → NURBS fallback or new quadric still open.
- Elliptical walls against sphere / cone / crossing-axis cylinder; tangent box face on an ellipse end (xfail); scaling a boolean result.

- [x] Torus end-to-end — 2026-11-26.
- [x] `js.revolve` (lines and circular arcs, as analytic faces) — 2026-11-26.
- [ ] General `Revolution` surface for Bézier / elliptical profiles.
- [x] Arc profile extrusions (planar tools) — 2026-11-25.
- [x] Elliptic extrusion from non-uniformly scaled cylinders — 2026-11-26.
- [ ] Implement the constrained rational NURBS fallback.
- [ ] For each new surface, add its SSI matrix rows in track 4.

Open decision: priority between true NURBS fallback and narrower analytic
surfaces. True NURBS is the largest item in this track and should not block
torus/revolution if those have independent value.

Dependencies: track 4 depends on these surfaces for full coverage; implement each
surface end-to-end (mesh/raycast/PIS) before adding its boolean cases.

---

## 6. STEP export — first slice DONE 2026-11-26 (`agent/step-export`)

`Node.export_step` writes AP242 B-reps with exact surfaces (see `spec/meshing-export.md` §6.4,
`notes/step-validation.md`). Open: STEP import; an exact form for numeric intersection curves (they
give a named error today: a B-spline interpolation would be an approximation); a read by a real CAD
kernel (the in-repo reader is the only check; the OCP gate could not run here); `Mesh` export.
The original scope notes follow.

Out of scope in the original run; now a planned feature.

Scope questions to settle first:

- STEP flavor: AP214 or AP242.
- Units: likely millimetres.
- Export from a b-rep `Node` only, or also a faceted `Mesh`?
- Include face colors via styled items if track 2 has landed.
- Import is not in scope; export only.

Minimum first slice:

- Header and units.
- Cartesian points/directions/vectors.
- Lines, circles, ellipses, and relevant B-spline curves.
- Plane, cylindrical, conical, spherical, and extrusion surfaces.
- Advanced faces, edge curves, oriented edges, closed shells, manifold solid
  brep.
- Structural tests plus a manual FreeCAD/other CAD import gate.

Then expand to torus, revolution, and NURBS surfaces.

- [x] Decide flavor, units, and entry point: AP242, `units="mm"` default
      (mm/cm/m/in), from a `Node`. A faceted `Mesh` entry point is still open.
- [x] Implement the entity writer and entity-ID allocation.
- [x] Support the current surface/curve taxonomy (plane, cylinder, cone,
      sphere, torus, extrusion); numeric SSI curves give a named error.
- [x] Add colors (styled items, one per distinct face color).
- [x] Structural tests (`tests/step_reader.py`, 28 parts × 3 scales).
- [ ] A documented manual CAD-import check (no CAD kernel has read the files).
- [ ] Expand to the Tier 3 surfaces.

Main risk: validation without a CAD-kernel dependency. Plan for an internal
structural oracle and a manual import check rather than silently claiming CAD
interoperability.

---

## 7. Full Rustdoc and Sphinx/ReadTheDocs documentation

Current state: Rust has partial doc comments; there are no `.pyi` stubs, no
Sphinx config, and no ReadTheDocs config.

- [ ] Rustdoc: document every public item; enable `#![warn(missing_docs)]`; add
      examples/doctests; gate on `cargo doc --no-deps`.
- [ ] Python: generate `.pyi` stubs and keep them in sync with the Rust/PyO3
      signatures.
- [ ] Sphinx: `docs/conf.py`, autodoc/autosummary, API reference, quickstart,
      examples, and either include or link the normative `spec/` pages.
- [ ] ReadTheDocs: `.readthedocs.yaml`, requirements, `sphinx-build -W`, hosted
      project configuration.
- [ ] Add a short README quickstart.

Open decision: whether the normative spec is republished through Sphinx or only
linked. Keep the spec as the source of truth either way.

Dependencies: schedule after the API stabilizes (colors, camera arguments,
export entry points). Maintain doc comments and stubs incrementally before then.

---

## Other known gaps and deferred issues

- **Completed:** `mesh-triangulation-slivers.md` — per-corner normals and the
  planar cap-sliver cleanup are complete.
- **Done (2026-11-24):** `scale-sensitivity-booleans.md` — unit-scale engraving
  now works (the dominant cause was a plane-frame vs natural-uv units mismatch,
  not an epsilon). Remaining items are listed under track 4 above.
- **Done 2026-11-26:** transform of a boolean or select result (`agent/boolean-transform`): the
  rule table in `geom.rs` + `Context::transform_set`; reflections of primitives too; the conic
  parameter shift for a rotation followed by a non-uniform scale (`agent/gap-closeout`). Open:
  ellipsoid / elliptic cone / torus under non-uniform scale (NURBS fallback, Tier 3), a
  curved-curved intersection curve on an elliptic wall, a sheared cylinder axis.
- **Open:** revolve of Bézier / elliptical profiles; tilted planes against a torus; a cone meridian through a torus profile vertex; two wedges of a sweep that touch along the axis (cone / sphere at 1.83 pi cut by `x<0`: a non-manifold edge); the disc-on-wall, sphere/torus sweep and cone cases are fixed 2026-11-26.
- **Open:** no generated Python type stubs yet.

## Completed / historical

- Scale-robust booleans (2026-11-24, branch `scale-robust-booleans`) — fixed the
  uv units bug behind the unit-scale d8 failures; relative tolerances on the
  planar/extrusion path (`tolerance::MIN_SCALE`, no more `.max(1.0)` floors
  there); bbox-connected group partitioning in `boolean()`; boolean errors that
  name the operation, group, operand extents and open-edge location;
  shape-aware auto text size and `EngravingWarning`; scale suite
  `tests/test_scale_robust.py` (1e-6..1e4), `tests/test_unit_scale_d8.py`,
  `tests/test_dice_fit.py`, `tests/test_boolean_errors.py`;
  `notes/tolerance-audit.md`.
- MeshViewer camera and lighting QOL (2026-11-01) — orbit elevation camera,
  projected-bounds fit, per-widget camera trait/get_camera, camera-relative
  lighting, and `examples/mesh-viewer-camera.py`.
- Per-face color through b-rep, mesh, and viewers (2026-11-01) — opaque
  `Color` API, node-entry color metadata, boolean/coincident propagation,
  `Mesh.face_colors`, viewer v3 colors; `tests/test_color.py`.
- `Node`/`Path2D` diagnostics (2026-11-01) — `repr` expressions, Unicode tree
  `str`, transform-command AST storage, `ryu` floats; `tests/test_node_debug.py`.
- `mesh-dcel-plan.md` — internal half-edge mesh plus b-rep `EdgeClass`.
- `viewer-plan.md` — WebGL-primary mesh viewer with canvas fallback.
- `mesh-triangulation-slivers.md` — shading and planar cap-sliver cleanup.
