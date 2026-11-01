# Remaining work

Status: active roadmap  
Last updated: 2026-10-30  
Baseline: `cargo test` 177 passed / 2 ignored; `pytest` 126 passed.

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
2. MeshViewer QOL: camera, limits, lighting.
3. Color metadata through b-rep → mesh → viewer.
4. SSI completeness and tolerance robustness, including small-part booleans.
5. Surface breadth: torus, revolution, arc profiles, elliptic extrusions,
   NURBS fallback — each end-to-end before its SSI cases.
6. STEP export.
7. Full rustdoc/Sphinx/ReadTheDocs/stubs.

Items 4 and 5 are coupled. Item 6 should follow item 5 because STEP maps the
surface taxonomy. Documentation is last, except for incremental doc comments and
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

## 2. Node colors carried into meshes and the viewer

Current state: no color or appearance metadata exists on `Node`, `Face`,
`Mesh`, the viewer payload, or the renderers.

Proposed model:

- Add opaque per-face appearance metadata, e.g. `Face.color: Option<Color>`.
- `Node.color("#ff8800")` returns a new colored node. Compile-time color applies
  to every face produced by that node; applying it after a boolean overrides the
  whole result.
- Booleans inherit color from each parent face. A colored cone minus a colored
  box keeps distinct colors on surviving faces.
- The mesher copies face color to its triangles. The viewer payload carries a
  per-triangle/per-face color array. WebGL gets a color attribute; the canvas
  fallback uses the color as the fill.
- STEP export can later map face colors to `COLOUR_RGB` / styled items.

- [ ] Define a small `Color` type and accepted Python forms.
- [ ] Add appearance to `Face` and propagate through `import_context`, face
      splitting, coincident-face merging, and shell reassembly.
- [ ] Add `Node.color(...)` (and decide whether path colors are also needed).
- [ ] Propagate color through `Mesh` triangulation and refinement.
- [ ] Extend `to_viewer_payload` with colors; update both renderers.
- [ ] Add tests for color inheritance through union/intersection/difference and
      through a transform.

Open decisions:

- Per-face vs per-solid color. Per-face is recommended; a per-solid helper can
  be layered on top.
- Deterministic rule when coincident faces with different colors merge. A
  left/first-operand rule is simple and predictable.
- Accepted forms: start with `#RRGGBB` plus a 0–1 float tuple; add alpha only
  when the renderer supports it.
- Keep the current default blue when no color is specified.

Dependencies: viewer payload changes overlap track 3. Colors are independent of
SSI/surface work.

---

## 3. MeshViewer QOL

Current state: camera state is local JavaScript (`yaw=-0.6`, `pitch=0.5`,
`zoom=1.0`); double-click resets. Reloading the mesh payload inside one live
widget keeps the camera, but a marimo cell re-run creates a new widget and
starts from the defaults. Lighting is world-fixed, so shading changes while
orbiting.

- [ ] **Initial camera** — use a predictable isometric-like default.
- [ ] **Initial zoom / fit** — fit from projected bounds, canvas aspect ratio,
      and bbox with a margin. Recompute fit on reset; add a visible fit control.
- [ ] **Camera persistence** — expose `yaw`, `pitch`, `zoom`, or a `camera`
      dict as synced traitlets; accept a `camera=` constructor argument.
      Update traits on pointer-up/wheel-end, not every frame.
- [ ] **Marimo persistence pattern** — document using `mo.state` (or equivalent)
      to pass the camera back into a rebuilt viewer.
- [ ] **Angle limits** — clamp pitch near ±89°, wrap yaw, clamp zoom to a
      sensible range relative to the auto-fit distance.
- [ ] **Camera-relative lighting** — default to a headlight/upper-left light in
      view space so shading stays readable while orbiting; retain an optional
      world-fixed light.
- [ ] Decide whether a mesh update auto-refits only before the user interacts.

Open decision: is explicit `camera=`/`mo.state` persistence acceptable, or is
automatic persistence across arbitrary notebook re-runs required? Automatic
persistence needs an external state store because Python widget objects are
recreated.

Dependencies: color rendering in track 2 touches the same shader/payload path.
This track is otherwise independent.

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
- Arc-profile extrusion SSI is explicitly rejected.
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
| plane | extrusion | done (line/quad/cubic) | existing |
| plane | cylinder/cone/sphere | done (ellipse cases) | existing |
| cylinder/cone/sphere | cylinder/cone/sphere | partial numeric | Steinmetz/bicylinder |
| plane | cone (parabola/hyperbola) | missing | — |
| extrusion | cylinder/cone/sphere | missing | — |
| extrusion | extrusion (non-planar) | missing | — |
| any | torus/revolution/NURBS | missing | — |
| coincident curved | coincident curved | partial/unsupported | — |

- [ ] Add the support matrix and keep it current.
- [ ] Close the extrusion-vs-curved and extrusion-vs-extrusion cases.
- [ ] Support arc profile segments in extrusion SSI and in the extrusion builder.
- [ ] Add numeric fallback for plane–cone non-ellipse sections.
- [ ] Define and test coincident curved-face semantics.
- [ ] Expand degeneracy coverage: tangency, poles, seams, multiple branches.
- [ ] Revisit the open `notes/scale-sensitivity-booleans.md` failures as part of
      this track.

The hard part is not only computing the intersection curve; it is feeding open
and closed numeric cuts through face splitting, classification, and shell
reassembly without breaking watertightness.

---

## 5. Remaining surface types

Current `Surface` enum: `Plane`, `Extrusion`, `Cylinder`, `Cone`, `Sphere`.

Missing or partial from the spec:

- **Torus (Tier 3)** — eval/du/dv, `project_uv`, raycast, PIS, bbox, pcurves,
  meshing, transforms, primitive/API, STEP mapping.
- **Revolution (Tier 3)** — `js.revolve(path, angle_rad)` is specified but
  absent; needs the full surface, pcurves, raycast/PIS, mesher support, and
  transforms.
- **Rational NURBS fallback** — for non-uniformly scaled arcs/cones/spheres and
  the general Tier 3 constrained-NURBS fallback.
- **Arc profile segments in extrusions** — `Path2D.arc_to` exists, but the
  extrusion/boolean path rejects arcs.
- **Elliptic cylinder via extrusion of an ellipse** — needed for axis-preserving
  non-uniform cylinder scaling.
- **Non-uniform transform substitution** — cylinder → elliptic extrusion,
  cone/sphere/revolution → NURBS fallback, arc → rational NURBS.

- [ ] Complete torus end-to-end.
- [ ] Implement `js.revolve` and the revolution surface end-to-end.
- [ ] Support arc profile extrusions.
- [ ] Support elliptic extrusion from non-uniformly scaled cylinders.
- [ ] Implement the constrained rational NURBS fallback.
- [ ] For each new surface, add its SSI matrix rows in track 4.

Open decision: priority between true NURBS fallback and narrower analytic
surfaces. True NURBS is the largest item in this track and should not block
torus/revolution if those have independent value.

Dependencies: track 4 depends on these surfaces for full coverage; implement each
surface end-to-end (mesh/raycast/PIS) before adding its boolean cases.

---

## 6. STEP export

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

- [ ] Decide flavor, units, and `Node` vs `Mesh` entry points.
- [ ] Implement the entity writer and entity-ID allocation.
- [ ] Support the current surface/curve taxonomy.
- [ ] Add colors when track 2 is available.
- [ ] Add structural tests and a documented manual CAD-import check.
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
- **Open:** `scale-sensitivity-booleans.md` — unit-scale engraving booleans fail
  where 10×/20× work; hard-coded tolerances, disjoint-tool union/difference, and
  bbox-based text fitting are suspected. Fold into track 4.
- **Open:** transform of a boolean or select result is still explicitly
  unsupported.
- **Open:** `js.revolve` appears in `spec/python-api.md` but is not implemented.
- **Open:** no generated Python type stubs yet.

## Completed / historical

- `Node`/`Path2D` diagnostics (2026-11-01) — `repr` expressions, Unicode tree
  `str`, transform-command AST storage, `ryu` floats; `tests/test_node_debug.py`.
- `mesh-dcel-plan.md` — internal half-edge mesh plus b-rep `EdgeClass`.
- `viewer-plan.md` — WebGL-primary mesh viewer with canvas fallback.
- `mesh-triangulation-slivers.md` — shading and planar cap-sliver cleanup.
