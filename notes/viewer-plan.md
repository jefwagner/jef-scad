# Mesh viewer: WebGL primary, canvas fallback

Status: active  
Branch: `viewer-webgl`  
Related: `spec/python-api.md`, `spec/meshing-export.md`,
`notes/mesh-dcel-plan.md`, `notes/run-status.md`, `notes/design-decisions.md`

## Goal

Make `MeshViewer` stable and responsive for large meshes, and render only real
feature edges by default.

Primary problems to fix:

1. Some camera angles show through triangles or flicker because the current
   renderer is a CPU painter's algorithm with average-depth sorting.
2. The Steinmetz mesh is nearly unresponsive because every mouse move rebuilds
   and redraws tens of thousands of polygons in JavaScript.

Baseline mesh sizes:

| Mesh | Vertices | Triangles |
|---|---:|---:|
| cube | 8 | 12 |
| engraved die | 30 | 56 |
| sphere | 1,986 | 3,968 |
| Steinmetz | 30,134 | 60,264 |

The Steinmetz case is the performance gate.

## Recorded baseline

Measured against the current pre-WebGL viewer path:

| Mesh | Vertices | Triangles | Mesh time | `_mesh_payload` time | Current JSON size |
|---|---:|---:|---:|---:|---:|
| cube | 8 | 12 | 0.5 ms | <0.1 ms | 0.3 KB |
| engraved die | 30 | 56 | 156.8 ms | 0.1 ms | 1.5 KB |
| sphere | 1,986 | 3,968 | 38.3 ms | 7.3 ms | 172.3 KB |
| Steinmetz | 30,134 | 60,264 | 613.7 ms | 121.2 ms | 2,840.3 KB |

Notes:

- `_mesh_payload` currently performs three separate DCEL→indexed conversions
  (`vertices`, `triangles`, `normals`). The payload time includes that waste.
- JSON size is the compact current dict serialization. MessagePack is not yet a
  dependency, so its payload size is not measured.
- Current renderer redraws synchronously on every `mousemove`, rebuilds the
  bbox/projections/normals/depth objects, sorts by average depth, and strokes
  every triangle edge while wireframe is on.
- Reported baseline failures: Steinmetz drag/zoom is nearly unresponsive, and
  some camera angles show through triangles or flicker.

The Steinmetz mesh is confirmed as the performance gate.

## Decisions

- WebGL is the primary renderer when available.
- The 2D canvas renderer remains as an offline fallback.
- No three.js, CDN, network access, or runtime dependency download.
- Mesh payloads use MessagePack, with compact JSON as fallback.
- DCEL feature edges are sent from Rust/Python; authored meshes do not compute
  viewer features from dihedral angle.
- Feature-only wireframe is the default.
- Full triangle wireframe remains available as a debug mode.
- Camera interaction must not rebuild geometry or re-read the payload.

This changes the earlier "no WebGL requirement" decision. The new requirement is
"no WebGL dependency or network requirement; WebGL is used when available, with
an offline canvas fallback."

## Root causes in the current viewer

`python/jefscad/viewers.py` currently:

- re-reads the full `_mesh` payload on every redraw;
- recomputes the bounding box, projections, face normals, and depth keys;
- creates one JS object per triangle;
- sorts all triangles by average depth;
- fills every triangle and strokes every triangle edge when wireframe is on;
- redraws synchronously from every `mousemove`.

Average-depth painter sorting cannot reliably order arbitrary triangles. It
also cannot guarantee occlusion for long thin triangles or nearly coplanar
faces. Backface culling and better sort keys help, but only a per-pixel depth
buffer fixes it robustly.

The Python payload path also calls `mesh.vertices`, `mesh.triangles`, and
`mesh.normals` separately, each of which currently converts the DCEL to indexed
data. The Steinmetz mesh is therefore converted three times before the widget is
constructed.

## Architecture

### Payload

One Python-to-JS payload, produced once per mesh:

```text
version
vertices:      flat float array [x,y,z, ...]
triangles:     flat uint array  [i0,i1,i2, ...]
face_normals:  flat float array [nx,ny,nz, ...] (one per triangle)
feature_edges: flat uint array  [a0,b0, a1,b1, ...]
bbox_min, bbox_max
```

- Add a single Rust/Python conversion path (no repeated `to_indexed()` calls).
- Encode with MessagePack into a `bytes` traitlet.
- JS decodes with a vendored/inlined minimal MessagePack decoder supporting the
  subset used here: maps, arrays, ints, floats, strings, and bin.
- If MessagePack encoding is unavailable, fall back to a compact JSON string
  traitlet.
- Keep the payload deterministic for tests.

### WebGL renderer

Single canvas, WebGL 1 or WebGL 2 from the browser; no external library.

- Static GPU buffers created once from the decoded payload:
  - triangle positions (face-expanded or indexed),
  - per-face normals,
  - feature-edge line segments.
- Flat shading from per-face normals.
- GPU depth test for correct occlusion.
- Feature edges drawn as a line overlay with depth bias/polygon offset to avoid
  z-fighting.
- Camera updates only change uniforms:
  - yaw, pitch, zoom,
  - model/view/projection matrices,
  - light direction.
- Input is coalesced through `requestAnimationFrame`; at most one redraw per
  frame.
- Wireframe toggle:
  - default: feature edges only;
  - debug: full triangle wireframe.
- If WebGL context creation fails, use the canvas fallback.

### Canvas fallback

Keep the existing 2D renderer for small meshes and environments without WebGL.

- Precompute and cache all static scene data.
- Coalesce redraws with `requestAnimationFrame`.
- Backface-cull closed-mesh triangles using projected winding.
- Sort by a better depth key (far depth/centroid, deterministic tie-break).
- Draw only feature edges by default.
- Keep full triangle wireframe as debug mode.
- Document that large meshes are slow in this path.

### Feature edges

- Add a Python-visible payload path that includes `MeshEdge.feature` from the
  DCEL.
- Feature edges are vertex-ID pairs, resolved to positions in JS.
- For imported meshes without b-rep provenance, use the existing fallback rule
  (dihedral threshold or explicit data if added later).
- Add `feature_angle` as a radian-valued viewer parameter for the fallback path.

## Work breakdown

### V0 — baseline and acceptance

- [x] Record cube, dice, sphere, and Steinmetz payload sizes and counts.
- [x] Add a manual checklist for stability, occlusion, and responsiveness.
- [x] Confirm the Steinmetz mesh is the performance gate.

Baseline manual checklist (record environment and results when comparing
before/after):

1. Display cube, dice, sphere, and Steinmetz meshes in marimo/Jupyter.
2. Orbit each mesh through at least front, side, top, and one oblique view.
   Record any angle where triangles show through or flicker.
3. Drag and zoom the Steinmetz mesh; record whether the interaction is usable.
4. Toggle wireframe; record triangulation clutter and frame responsiveness.
5. Record browser/front end and machine details with the result.

The target checklist for the finished viewer is in V4.

### V1 — payload and static scene preparation

- [x] Add `msgpack` to the Python dependency list and devcontainer setup script.
- [x] Add a single Python/Rust conversion that returns vertices, triangles,
  face normals, feature edges, and bbox in one pass.
- [x] Add MessagePack encode/decode path with compact JSON fallback.
- [x] Vendor/inline a minimal JS MessagePack decoder.
- [x] Cache decoded buffers in JS; never rebuild them on camera movement.
- [x] Add payload tests: counts, feature-edge pairs, bbox, and deterministic
  encoding.

V1 measurements with the new payload:

| Mesh | Payload build | MessagePack encode | MessagePack size | Feature edges |
|---|---:|---:|---:|---:|
| cube | 0.1 ms | <0.1 ms | 0.7 KB | 12 |
| engraved die | 0.1 ms | <0.1 ms | 2.6 KB | 45 |
| sphere | 4.7 ms | 0.8 ms | 189.5 KB | 0 |
| Steinmetz | 79.5 ms | 14.3 ms | 2,863.3 KB | 128 |

The payload now includes face normals and feature edges, so its size is not
directly comparable to the old JSON payload size.

### V2 — WebGL renderer

- [x] Create a WebGL context inside `MeshViewer`.
- [x] Build static triangle and feature-line buffers once.
- [x] Implement flat shading and directional lighting.
- [x] Implement z-buffer occlusion.
- [x] Implement orbit, zoom, reset, and wireframe toggle.
- [x] Draw feature edges with depth bias.
- [x] Add full-triangle wireframe debug mode.
- [x] Fall back to canvas if WebGL is unavailable.

Wire controls: `w` toggles feature wires; `W` toggles the full-triangle debug
wireframe. Manual browser/marimo validation is still pending.

### V3 — canvas fallback improvements

- [x] Cache static geometry and bbox.
- [x] Use `requestAnimationFrame` input coalescing.
- [x] Backface-cull closed meshes.
- [x] Improve depth sorting.
- [x] Draw feature edges only by default.
- [x] Keep full wireframe as debug mode.

The payload now includes a cheap `closed` flag from the DCEL so the canvas
fallback only culls backfaces for closed meshes. The canvas uses `w` for feature
wires and `W` for the full debug wireframe, matching the WebGL path. Large-mesh
performance is still expected to be much worse than WebGL. `MeshViewer(...,
force_canvas=True)` forces the fallback for manual comparison.

### V4 — acceptance

- [x] `pytest` payload tests pass.
- [x] `node --check` accepts the viewer ES modules.
- [x] No network/fetch/import-from-URL paths.
- [x] Manual marimo checks:
  - cube: 12 feature edges, no face diagonals;
  - engraved die: glyph outline visible, no triangulation clutter;
  - sphere: smooth, no feature wires;
  - Steinmetz: responsive drag/zoom, no see-through from multiple angles;
  - wireframe debug toggle still works.

## Test strategy

- Python:
  - one conversion per payload;
  - expected feature-edge count for cube, cylinder, sphere, and Steinmetz;
  - MessagePack round-trip;
  - compact JSON fallback;
  - payload serializable/syncable by anywidget.
- JS:
  - `node --check` for renderer modules;
  - pure helper tests for camera/projection math where practical;
  - no network access.
- Manual:
  - WebGL cannot be exercised by node/`pytest`; the Steinmetz responsiveness
    and occlusion checks must be recorded manually.

## Risks and open questions

- MessagePack requires a JS decoder. If no suitable permissively licensed
  decoder is vendored, implement the small subset we emit.
- Binary payloads through anywidget need verification; compact JSON remains the
  fallback.
- WebGL availability differs across notebook front ends. Canvas fallback must
  still construct and render small meshes.
- Feature-edge rendering must avoid z-fighting with triangle fills.
- Full-triangle wireframe on 60k triangles is debug-only; do not use it as the
  default acceptance path.
- If WebGL is unavailable and the mesh is very large, the viewer may remain
  slow; document that limitation rather than pretending the fallback is
  equivalent.

## Progress log

- Plan captured on `viewer-webgl`; no implementation started.
- V0 baseline recorded: counts, mesh/payload timings, current JSON payload sizes,
  and the reported Steinmetz responsiveness/see-through failures. Steinmetz is
  confirmed as the performance gate.
- V1 complete: MessagePack payload plus compact JSON fallback, one-pass viewer
  payload from the DCEL, face normals, feature edges, bbox, inline JS MessagePack
  decoder, and static JS scene cache. Payload and decoder tests pass.
- V2 implemented: WebGL renderer with static triangle/feature buffers, GPU depth
  testing, flat shading, feature-line overlay, full-wire debug mode, and canvas
  fallback. Automated JS/Python tests pass; manual WebGL acceptance completed.
- V2 follow-up: `MeshViewer` now accepts a `Node` by meshing it on demand. The
  stale `notes/viewer-smoke.py` glyph placement was fixed so it builds the same
  centered top-face engraving as the dice example.
- V3 implemented: canvas fallback now uses cached scene data, rAF coalescing,
  closed-mesh backface culling, far-depth sorting with deterministic ties,
  feature-only default wires, and a full-wire debug mode. Automated tests pass;
  manual fallback validation completed.
- V4 complete: pytest, node syntax checks, static no-network audit, and manual
  marimo acceptance passed. The Q-die screenshots are stored in `notes/` as
  evidence for the deferred planar-triangulation cleanup pass.
