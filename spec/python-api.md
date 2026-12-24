# Python API

The Python layer is the authoring surface. The Rust core does the work; the
Python package is a thin wrapper plus the Tier 1.5 viewers.

All angles are **radians** everywhere: in the Python API, the Rust core, and
stored b-rep values. No degree conversion is performed at any boundary. Points
are `tuple[float, float, float]`. All lengths are model units (millimetres in
the dice example).

A **path argument** (`path` of the exporters and readers, `font_path`, and `font` in
`jef_scad.dice`) accepts a `str` or an `os.PathLike[str]`, such as `pathlib.Path`; both
name the same file. Anything else, `bytes` included, raises `TypeError`.

## 1. Module surface

```python
import math

import jef_scad as js

# Primitives
js.cuboid(dx, dy, dz) -> Node          # spans (0,0,0)..(dx,dy,dz)
js.sphere(radius) -> Node              # centered at the origin
js.cylinder(radius, height) -> Node    # base at the origin, axis +z, to (0,0,height)
js.cone(radius, height) -> Node        # base at z=0, apex at (0,0,height), axis +z
js.convex_hull(points) -> Node         # the hull of a sequence of 3D points
js.extrude(path, height) -> Node       # profile in xy, extrudes +z
js.revolve(path, angle_rad=math.tau) -> Node  # profile drawn as (x, y) = (r, z), revolves about z
# revolve: one closed contour with r >= 0 made of lines and circular arcs (a profile that
# crosses the axis, has holes, or has Bezier/elliptical segments raises ValueError naming it).
# angle_rad < tau adds two planar end caps.
js.pyramid(path, height) -> Node       # base in xy, apex at z=height above the mean of its vertices
# Convention: linear dimensions run 0 -> L; circular dimensions are centred on
# the axis. So extrusions put the path base at z=0 and grow to z=height, while
# cylinders, cones and spheres are centred in the two lateral directions.

# TTF outline -> normalized, optionally scaled-to-fit and centered (§3)
js.font_glyph(font_path, character, target_size=None, margin=0.0) -> Path2D
js.font_text(font_path, text, target_size=None, margin=0.0) -> Path2D

# Booleans
js.union(*nodes) -> Node
js.intersection(*nodes) -> Node
js.difference(base, *subtractors) -> Node

# Selection
js.select_largest(node) -> Node
js.select_closest_to(node, point) -> Node
js.select_contains(node, point) -> Node

# Types and I/O
js.Color
js.Node
js.Path2D
js.Mesh
js.read_stl(path) -> Mesh       # parse binary/ASCII STL (tests + viewers)
js.read_obj(path) -> Mesh       # parse the OBJ subset we write (optional)
js.__version__                  # str
```

### Authoring model

`Node` and `Path2D` are **immutable handles** into a hidden, append-only
authoring arena. There is no user-visible `Context` in Tier 1. Every constructor,
transform, boolean, and builder call allocates a new entry and returns a **new
handle**; the receiver is unchanged. Compilation and meshing are pure functions
of the handle and their parameters.

```python
a = js.cuboid(20, 20, 20)
b = a.translate(0, 0, 5)   # a is unchanged; b is a new Node handle
r = js.difference(a, b)    # a and b remain usable
```

This is chosen for marimo/Jupyter reactivity: a cell that binds a new variable
(`b = a.translate(...)`) gives the notebook a changed value to track, while `a`
stays stable. See `architecture.md` §11 for the arena and lifetime model.

## 2. Node methods

```python
node.translate(dx, dy, dz) -> Node
node.rotate_x(angle_rad) -> Node
node.rotate_y(angle_rad) -> Node
node.rotate_z(angle_rad) -> Node
node.rotate(axis, angle_rad) -> Node     # axis is a 3-vector
node.scale(sx, sy, sz) -> Node           # also accepts scale(s)
node.color(color) -> Node
node.mesh(linear_deflection=None, angular_deflection=None, delaunay=False) -> Mesh
# angular_deflection is in radians.
node.export_stl(path, binary=True) -> None
node.export_obj(path) -> None
node.export_step(path, units="mm", name=None) -> None   # AP242 B-rep, not a mesh
node.faces() -> list[dict]              # one per face of the compiled result
node.num_solids() -> int
node.contains(point) -> bool            # PIS: Inside or OnBoundary
```

- Transforms compose in call order: `n.translate(...).rotate_z(...)` rotates the
  translated result.
- `scale` with non-uniform factors is exact. A cuboid stays planar; a
  cylinder or extrusion becomes the extrusion of its scaled profile (a circle becomes an
  ellipse); a sphere, cone or ring torus becomes an ellipsoid, elliptic cone or elliptic
  torus (`geometry.md` §3.8), under any rotation and scale, and a convex hull
  stays a hull. A rotation followed by a scale that shears a cuboid or pyramid, or makes a
  cylinder, extrusion or rectangle-profile revolve oblique (its direction no longer
  perpendicular to its profile plane), raises `ValueError` saying so; see `geometry.md` §5. A reflection (a negative scale factor) is exact for every primitive.
- A transform of a **boolean or select result** maps the compiled b-rep (`geometry.md`
  §5): `union(a, b).rotate_z(0.4).translate(...)`, `difference(...).scale(-1, 1, 1)`
  work, and a selection chooses its solid in its own frame whatever the placement. The
  result equals the same part built at its place. Rotations, translations, uniform scales
  and reflections are always exact. A non-uniform scale maps each face that is left in the result by the
  rules above and in `geometry.md` §5; a face with no exact image raises `ValueError` naming
  the surface or the reason. A pattern of placements compiles the part once.
- `export_step` writes the compiled b-rep as an ISO 10303-21 AP242 file with exact surfaces
  and curves (`meshing-export.md` §6.4): a cuboid is six planes, a cylinder two cylindrical
  half faces and two planes, an extruded glyph planes and B-spline-swept walls. `units`
  (`"mm"` by default, `"cm"`, `"m"`, `"in"`) only labels the numbers, it never scales them;
  anything else raises `ValueError`. `name` is the product name (printable ASCII, default
  `"jef-scad"`). An empty result raises `RuntimeError`, as `mesh()` and the mesh exporters
  do, and nothing is written: an existing file stays as it was. A cavity that touches the outside
  along all of its edges raises it too (`meshing-export.md` §6.4). Face colors are written as styled items. A numeric curved-curved
  intersection curve (for example an edge of two crossing cylinders) has no closed form; it
  is written as an `INTERSECTION_CURVE` naming its two surfaces, with a B-spline fitted
  within half the file's declared uncertainty. An edge the fit can't follow within that
  tolerance raises `ValueError` naming it and why.
- `mesh` compiles the CSG DAG and meshes the result. It raises `RuntimeError` if
  a boolean cannot be completed. With `delaunay=True`, the returned mesh is
  legalized into a constrained surface-Delaunay triangulation (flips only,
  locked b-rep boundaries, refreshed corner normals). It changes edge
  connectivity but not the vertex set; the default is `False` so `mesh()` stays
  a direct b-rep triangulation.
- A file that can't be read or written raises `RuntimeError` naming its path, in every
  exporter, reader and font function.
- `faces()` compiles and describes each face, for picking a face to work on
  (`jef_scad.dice`). Each dict has `index`, `solid` (which solid it belongs to), `surface`
  (its kind, such as `"plane"`), `center` (a point), `normal` (the outward unit normal
  there), and `loops` (each a list of 3D points, the outer loop first). It is read-only.
- `num_solids()` compiles and returns the number of solids in the result (0, 1,
  or more). It does not mesh.
- Compilation is memoized. Nodes are immutable handles over an append-only
  arena, so the compiled b-rep of a node never changes; `faces()`, `mesh()`,
  `num_solids()`, `contains()` and the exporters share one compile per node (and
  per accumulated transform). There is no observable behaviour change: results
  are identical with or without a cache hit, and every returned `Mesh` or
  face list is independent of later calls. The cache holds the most recent 256
  compiled nodes (oldest evicted first); failures are not cached and report the
  same error each time. Different `mesh()` parameters are never cached
  together.
- `contains(point)` runs PIS and returns true for `Inside` or `OnBoundary`. It
  is the thin user-facing PIS wrapper (the selection operator uses the same
  primitive).
- `color(color)` returns a new handle to the same operation with color metadata
  set. The original handle is unchanged. Applying color again replaces the
  metadata. Child face colors survive booleans; a color on the boolean/select
  result overrides every face in that result.

### 2.1 Diagnostics

`repr(node)` and `str(node)` are the only diagnostics; there is no `tree()` or
`debug_repr()` method. They map directly to Rust `Debug` and `Display`
formatting.

- `repr(node)` is a complete one-line Python expression using the lowercase
  authoring API. It is valid as `eval(repr(node), vars(jef_scad))`, preserves
  transform call order, and is never truncated. Color metadata appears as a
  `.color(Color...)` call at the node that carries it. For example:
  `union(sphere(radius=0.5).translate(0.0, 0.0, 0.5), cylinder(radius=0.5, height=0.0))`.
- `str(node)` is a UTF-8 Unicode box-drawing tree. Transforms are shown as a
  `trans:` chain attached to their node, not as tree levels. Long transform
  chains, `convex_hull` point lists, and boolean child lists are truncated in
  the tree with `... (+N more)`; `repr` remains complete.
- Formatting reads the authoring AST only. It does not compile or mesh, and it
  works even for nodes whose geometry would be unsupported (for example a
  stretched sphere).
- Floats use shortest round-trip `ryu` formatting; `-0.0` is printed as `0.0`.
- A colored node’s tree block includes a `color:` line. The color is node
  metadata, not a separate tree level.

### 2.2 `Color`

`Color` is an opaque immutable value type. Do not depend on its internal
representation; use its accessors:

```python
js.Color(r, g, b)                       # 8-bit sRGB
js.Color.from_hex("#RRGGBB")
js.Color.from_oklab(l, a, b)
js.Color.from_oklch(l, c, h_rad)        # hue in radians

color.space() -> str                    # "srgb" | "oklab" | "oklch"
color.components() -> list[float]       # original space components
color.rgb() -> tuple[int, int, int]     # display sRGB, clamped
color.rgb01() -> tuple[float, float, float]
color.hex() -> str                      # canonical display "#rrggbb"
```

`repr(color)` is a canonical constructor expression that round-trips through
`eval`. The internal representation is a tagged component vector, not a fixed
RGB triple, so additional spaces can be added later without changing `Face`,
`Mesh`, or the viewer APIs. OKHSV, OKHLS, CMYK, and CMYKW are not authorable in
this tier.

When two coincident faces merge, the left/first operand’s color wins, including
the uncolored/`None` case. Uncolored faces use the viewer’s default blue.

## 3. `Path2D` — persistent contour-set builder

A `Path2D` is an immutable handle to a contour set in the same hidden authoring
arena as `Node` (see `architecture.md` §11). It is a contour set: one outer
contour plus zero or more holes, or multiple outers (multi-outer extrusion is
Tier 2; Tier 1 may raise `Unsupported`).

Every builder call returns a **new** `Path2D`; the receiver is unchanged. This
is the same value semantics as `Node`, chosen so marimo sees each step as a new
variable.

```python
p = (js.Path2D()
     .start_contour(0.0, 0.0)
     .line_to(10.0, 0.0)
     .quad_to(12.0, 2.0, 10.0, 6.0)
     .line_to(0.0, 6.0)
     .close()
     .finish())
```

```python
p0 = js.Path2D()
p1 = p0.start_contour(0.0, 0.0)   # p0 is still empty
p2 = p1.line_to(10.0, 0.0)        # p1 still has one open contour
```

Builder rules:

- `js.Path2D()` returns an empty path.
- `start_contour(x, y) -> Path2D`: returns a new path with a new open contour.
  If the receiver’s last contour is still open, raise
  `RuntimeError("previous contour is not closed")`.
- `line_to(x, y) -> Path2D`, `arc_to(cx, cy, r, start_rad, end_rad) -> Path2D`,
  `quad_to(cx, cy, x, y) -> Path2D`,
  `cubic_to(c1x, c1y, c2x, c2y, x, y) -> Path2D` append a segment to the open
  contour and return a new path. With no open contour, raise
  `RuntimeError("no open contour")`.
- `ellipse_arc_to(cx, cy, rx, ry, rotation, start_rad, end_rad) -> Path2D` appends an
  elliptical arc `center + R(rotation) (rx cos t, ry sin t)`, `t` from `start_rad` to
  `end_rad` (eccentric anomaly; the same sweep rule as `arc_to`; a clockwise sweep draws
  a hole). The current point must equal the arc's start within tolerance.
- `arc_to` sweeps CCW from `start_rad` to `end_rad`; `end_rad - start_rad` must
  be in `(0, 2π]` radians. The current point must already equal the arc’s start
  within tolerance, or raise `ValueError`.
- `close() -> Path2D` closes the open contour with a straight line back to its
  start if it is not already there; it returns a new path. With no
  open contour, raise `RuntimeError("no open contour")`.
- `finish() -> Path2D` validates that every contour is closed and has non-zero
  signed area. It returns the same handle (validation only, no new allocation).
  `extrude`/`revolve` call `finish()` internally; an unclosed or zero-area path
  raises `ValueError`.
- `reverse(contour_index) -> Path2D` returns a new path with that contour’s
  orientation reversed (MAY; useful for author-created paths).
- `translated(dx, dy)`, `scaled(s)` (uniform, about the origin) and `appended(other)`
  (this path's contours, then `other`'s) return a new path.
- `components() -> list[Path2D]` splits a path into one path per outer contour, each with
  its own holes. `extrude` each one to build a multi-outer shape such as a word.
- `area()` returns the sum of signed contour areas. It raises
  `RuntimeError("path has open contours")` if any contour is open; an empty path
  returns `0.0`.
- `bounds()` returns `((umin, vmin), (umax, vmax))`; an empty path raises
  `ValueError("empty path")`.
- `contours()` returns a read-only list of dicts with keys `segments` (segment
  type names), `closed` (bool), and `signed_area` (float), for tests and viewers;
  it is not a mutation API.
- `to_payload()` is the geometry `Path2DViewer` draws (§8.1).
- `js.font_glyph(font_path, character, target_size=None, margin=0.0)` parses a TTF glyph,
  normalizes winding (CCW outers / CW holes), and, when `target_size` is given,
  uniformly scales so `max(width,height) = target_size*(1-2*margin)` and centers
  the bbox at the origin. With `target_size=None`, the em is normalized to 1.0.
  It returns a new `Path2D` handle. `path.area()` is then the model-scale
  footprint area, as used by the dice acceptance tests.
- `js.font_text(font_path, text, target_size=None, margin=0.0)` lays out a string by the
  font's horizontal advances, sized the same way over the whole block. A newline starts a
  new line below, and each line is centered.
- Winding: the builder does not silently reorder contours. `extrude` classifies
  nesting: outer contours must be CCW and holes CW; a mismatch raises
  `ValueError("contour winding does not match nesting")`.
- Contours must be apart, or one inside another. Two that overlap raise
  `ValueError("contours 0 and 1 overlap: …")` where the solid is first needed (`mesh`, an export,
  a boolean), from `extrude` and `revolve`; `components()` raises it when it can't tell whose a
  contour is. They overlap when one has points clearly inside and points clearly outside the other,
  farther than the chords of the sampled curves are from the curves, so contours that touch pass.

The font pipeline produces a `Path2D` already normalized to CCW outers / CW
holes. Author-created paths follow the same convention.

### 3.1 Diagnostics

- `repr(path)` is a complete `Path2D()` builder-chain expression, including
  `.close()` for closed contours, and is valid as
  `eval(repr(path), vars(jef_scad))`.
- `str(path)` is a summary:
  `Path2D(contours=N, segments=M, closed=True|False, bounds=...)`; an empty path
  reports `bounds=None`.

## 4. Boolean semantics

- `union(a, b, ...)` requires at least one node; one node is returned unchanged.
- `intersection(a, b, ...)` of disjoint solids returns an empty `Node`
  (`num_solids() == 0`, `mesh()` raises `RuntimeError("mesh is empty")`).
- `difference(base, a, b, ...)` subtracts all listed solids from `base`; zero
  subtractors returns `base`.
- A boolean result may contain multiple solids. `mesh()` meshes all of them into
  one `Mesh` (disconnected components are allowed).
- `union`/`intersection` of nodes with multiple solids operates per solid pair
  (all combinations); the result is the union/intersection of the pairwise
  results.

## 5. Selection semantics

- `select_largest(node)`: the solid with the largest absolute volume, measured
  from a coarse triangulation (sufficient for ranking). Ties: lowest solid index.
- `select_closest_to(node, point)`: the solid whose bounding box is closest to
  the point; ties by lowest index. This is a pragmatic Tier 2 definition, not an
  exact distance-to-boundary query.
- `select_contains(node, point)`: the unique solid for which PIS returns
  `Inside` or `OnBoundary`. Zero solids → empty `Node` (not an error). More than
  one → `RuntimeError("point lies in multiple solids")`.
- Selection evaluates to 0 or 1 solid.

## 6. `Mesh`

```python
mesh.vertices  -> list[tuple[float, float, float]]
mesh.triangles -> list[tuple[int, int, int]]     # 0-based, CCW from outside
mesh.normals   -> list[tuple[float, float, float]] | None
mesh.corner_normals -> list[tuple[float, float, float]] | None
mesh.face_colors -> list[Color | None]   # one per triangle
mesh.quality(sharp_corner=None) -> dict
mesh.legalize(max_passes=64, max_flips=1_000_000, planar_only=True) -> dict
mesh.refine(target_size=None, min_angle=5π/36, max_radius_edge=2.0,
            max_insertions=100_000, allow_boundary_split=False,
            legalize_first=True, planar_only=True,
            legalize_curved=False, split_brep_edges=False) -> dict
mesh.volume() -> float
mesh.signed_volume() -> float            # negative if the mesh is inside out
mesh.is_watertight() -> bool
mesh.is_manifold() -> bool
mesh.bounds() -> ((xmin,ymin,zmin), (xmax,ymax,zmax))
mesh.export_stl(path, binary=True) -> None
mesh.export_obj(path) -> None
mesh.to_viewer_payload() -> dict         # what MeshViewer draws (§8.2)
```

- `vertices`/`triangles` are copies or read-only views; mutating them must not
  affect the kernel model.
- `corner_normals` are per-face-vertex normals, three per triangle in triangle
  order; `None` if a mesh has no populated corner normals.
- `face_colors` is one `Color` or `None` per triangle, in triangle order.
- `quality()` reports triangle and mesh-wide quality metrics; angles are in
  radians. With `sharp_corner=θ` (radians) it also reports
  `min_angle_away_from_sharp_corners` (the smallest angle over the triangles not
  incident to an input b-rep vertex whose angle in that triangle's face is below
  θ), `sharp_corner_triangles` (the triangles left out) and `sharp_corners` (the
  corners below θ). `legalize()` and `refine()` mutate the mesh in place and
  return stats dictionaries. `refine()`'s `min_angle` is in radians (the default
  5π/36 is 25°). Refinement requires the b-rep context retained by meshes
  created from a `Node` when it is surface-aware (non-planar) or when
  `split_brep_edges=True` (Ruppert refinement of the whole mesh that splits a
  b-rep edge on both of its faces at once); imported meshes reject those modes.
- `volume()` uses the divergence theorem on the triangle mesh.
- `is_watertight()` rebuilds edge incidence from `triangles` (not from the
  mesher’s DCEL) so it can catch mesher bugs.
- Export functions write the same formats as the Rust `export` module.
- `read_stl`/`read_obj` parse the formats this project writes. `read_stl` is
  required for the round-trip acceptance tests and for `MeshViewer`; `read_obj`
  is optional but SHOULD be implemented.

## 7. Errors

| Rust | Python |
|---|---|
| `InvalidInput`, `Unsupported` | `ValueError` |
| `Degenerate`, `Topology`, `Io` | `RuntimeError` |

Messages are preserved verbatim. No custom exception classes are required in
Tier 1; Tier 2 MAY add a `JefScadError` base class while keeping the two builtin
mappings.

## 8. Viewers (Tier 1.5)

`python/jef_scad/viewers.py` provides two [anywidget](https://anywidget.dev)
widgets. They MUST work offline: no CDN, no network fetch. The JavaScript/ESM is
vendored as a Python string or a package data file.

```python
from jef_scad.viewers import Path2DViewer, MeshViewer

Path2DViewer(path, width=600, height=400)
MeshViewer(mesh, width=700, height=500, camera=None, lighting="camera")
```

### 8.1 `Path2DViewer`

- Renders contours as inline SVG inside the widget.
- Y axis points down in SVG; flip the model’s y so the drawing matches the
  authoring orientation (or label the axis; pick one and keep it consistent).
- Outer contours drawn solid, holes drawn with a contrasting fill using the
  even-odd fill rule; vertices/segment type optionally marked.
- Shows bounds and a small scale readout.
- Trait payload: `_path` = `{"contours": [{"segments": [...], "closed": true}],
  "bounds": ...}`. Segment dicts are `{"type": "line"|"arc"|"quad"|"cubic",
  ...}`; the JS renderer builds SVG path commands from them analytically
  (arcs as `A` commands, beziers as `Q`/`C`).

### 8.2 `MeshViewer`

- Uses WebGL when available and falls back to a 2D canvas renderer when it is
  not. No three.js, CDN, network access, or runtime dependency download.
- Camera is a standard orbit camera. `pitch` is elevation above the horizon:
  `0` is the horizon, `+π/2` looks from above (top view), and `-π/2` looks from
  below (bottom view). `yaw` is unbounded and periodic. `zoom` is a multiplier
  on the fitted scale and clamps to `[0.1, 10]`.
- `camera` is a per-widget synced dict:
  `{"yaw": radians, "pitch": radians, "zoom": float}`. The default is
  `{"yaw": -π/4, "pitch": atan(1/√2), "zoom": 1.0}`. Missing constructor keys
  use defaults; unknown keys and non-finite values raise `ValueError`.
- `viewer.get_camera()` returns a copy of the current camera dict. The frontend
  updates the trait automatically after orbit drag, wheel zoom, Fit, and reset.
  Camera state is never shared between widget instances.
- Fit uses projected bounds at the current yaw/pitch, canvas aspect ratio, and a
  margin. `zoom=1` means fitted. The visible Fit button keeps angles and
  recomputes the fit; double-click resets to the constructor/default camera.
  Mesh updates auto-fit only before the first user interaction.
- `lighting="camera"` (default) uses a headlight/upper-left light in view space;
  `lighting="world"` keeps the light fixed in world space.
- WebGL path:
  - static GPU buffers for triangle positions, per-face normals, and feature
    edges;
  - GPU depth test for correct occlusion;
  - flat shading from facet normals, camera-relative or world-fixed directional
    light;
  - orbit with mouse drag (yaw/pitch), wheel zoom, visible Fit button, and
    double-click reset;
  - feature-edge overlay with depth bias to avoid z-fighting;
  - wireframe toggle defaults to feature edges; full triangle wireframe is a
    debug mode;
  - camera changes update uniforms only, coalesced through
    `requestAnimationFrame`.
- Canvas fallback:
  - cached static geometry, backface culling, improved depth sorting, and rAF
    input coalescing;
  - same camera controls, fit, reset, and lighting rules;
  - large meshes may remain slow; that limitation is documented rather than
    presented as equivalent to WebGL.
- Feature edges come from the source DCEL `MeshEdge.feature` flags. For meshes
  without b-rep provenance, a radian-valued `feature_angle` fallback may be
  used.
- Trait payload: `_mesh_msgpack` bytes containing vertices, triangles,
  face normals, feature edges, bounds, and an optional flat RGBA `colors` array
  (one RGBA per triangle, alpha `0` = default blue, alpha `1` = explicit color),
  encoded with MessagePack. The payload version is 3. A compact
  JSON string trait is the fallback when MessagePack is unavailable. The
  payload is produced in one conversion pass; JS must not rebuild geometry on
  camera movement.
- The Python side accepts a `Mesh`, a `Node` (meshed on demand), the result
  of `read_stl`, or the path of an STL file; payload arrays are flat sequences rather than numpy arrays for
  anywidget portability.

### 8.3 Notebook and marimo smoke tests

- Jupyter: `display(Path2DViewer(p))` and `display(MeshViewer(m))` must produce a
  widget object with a non-empty payload and no import-time browser requirement.
- marimo: `mo.ui.anywidget(MeshViewer(m))` must construct; marimo’s anywidget
  support is the contract.
- Automated tests assert the widget trait payload is non-empty and serializable.
  Actual pixel rendering, WebGL availability, and large-mesh responsiveness are
  verified by the manual checklist in `acceptance.md`; do not add a
  headless-browser dependency.

## 9. Stubs and docs

- `python/jef_scad/_jef_scad.pyi` is the hand-written stub for the extension module, shipped
  with a `py.typed` marker in the wheel and the sdist. No stub generator is used.
- It lists every public name of `jef_scad._jef_scad` (§1–§6) with a typed signature that
  describes the API as it is, and each public class, method and function has a docstring
  of at least one line. Those docstrings are what editors and type checkers show.
- Tests keep it in step with the module: `tests/test_stubs.py` checks the names, the
  members and the docstrings (and, with mypy installed, `mypy.stubtest` checks the
  signatures). Change the stub in the same commit as the API.
- `help()` shows the module's own `__doc__`, which PyO3 takes from Rust `///` comments;
  most exports have none. Filling them in is deferred until a Rust crate is released on
  crates.io, with a way to keep them consistent with the stub (jef, 2026-12-19).
