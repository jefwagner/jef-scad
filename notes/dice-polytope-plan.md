# Dice + convex-polytope helper plan

> **Superseded in part, 2026-12-13:** the workflow is built; its closing lessons
> on triangulation and slivers are superseded. See `notes/state-2026-12.md`,
> item 2.

Status: proposed (pair mode). Goal is a marimo notebook that can

1. build a die from an arbitrary convex hull of points,
2. load a font and assign short strings to faces,
3. preview a face outline and glyph in the same `Path2DViewer`,
4. engrave all assigned glyphs and export a watertight mesh.

Sketch of the target notebook flow:

```python
import jefscad as js
from jefscad import dice

pts = [...]                       # any 3D point cloud
blank = js.convex_hull(pts)
# optionally blank = blank.scale(...).translate(...)

faces = blank.faces()             # inspectable face list
labels = {0: "20", 1: "8", 2: ["6.", "9."], ...}

die = dice.engrave_labels(
    blank, labels,
    font="tests/data/DejaVuSans.ttf",
    depth=1.0, margin=0.15,
)

preview = dice.face_preview(blank, 2, labels[2], font="...")  # Path2D
MeshViewer(die.mesh()).display()
```

## Design

### 1. `js.convex_hull(points) -> Node` (Rust)

New `src/hull.rs`, called from `compiler.rs`.

- Input: at least 4 points, not all coplanar; duplicate/coincident points are
  removed within a relative tolerance.
- Compute outward-oriented polygonal facets. For the point counts a die needs
  (< a few hundred), support-plane enumeration is simple and robust:
  enumerate non-collinear triples, keep only supporting planes, group coplanar
  triples by plane, then take the 2D convex hull of the points on each facet.
  Revisit with an incremental/quickhull algorithm if the notebook needs larger
  clouds.
- Build ordinary planar b-rep faces: shared vertices/edges, one CCW outer loop
  per facet, `Surface::Plane`, `FaceSense::Aligned`, `EdgeClass::Feature`.
  Each edge is shared by exactly two facets.
- A hull is a normal `Node`, so existing translate/rotate/scale/boolean/mesh
  work unchanged.
- Errors: `<4` points, all coplanar, degenerate input -> `ValueError`.

Tests: tetrahedron and cube volumes, quad facet merging, interior/coplanar
extra points ignored, duplicate points, invalid inputs, transformed hulls,
watertight/manifold mesh.

### 2. `Node.faces()` (Rust binding)

Returns a list of dicts for the compiled node's solid set:

```python
{
  "index": int,            # deterministic b-rep face order
  "solid": int,            # which solid in the set
  "surface": "plane",      # surface taxonomy name
  "normal": (x, y, z),     # outward unit normal
  "center": (x, y, z),     # area centroid of the outer loop
  "loops": [               # outer first, then holes; world polylines
      [(x, y, z), ...],
  ],
}
```

`loops` samples curved edges; for hull faces every edge is a line, so the
points are exact vertices. This is a read-only introspection method, like
`mesh()`/`contains()`. It compiles the CSG, so helpers call it once.

### 3. Python face-frame helpers (`python/jefscad/dice.py`)

`FaceFrame` (dataclass) wraps one face:

- `origin`: face centroid, `u`: screen-right axis, `v`: screen-up axis,
  `n`: outward normal, with `u x v = n`.
- Orientation default: project world `+z` onto the face to define `v` (up); if
  the face is horizontal use world `+y`. `u = v x n`. The caller can pass an
  explicit `up=(...)` or an in-plane rotation angle to spin the text on the
  face.
- `to_local(point)` and `to_world(point)` (plain projections).
- `localize(node)` / `place(node, local_origin=(0,0,0))` use the existing
  `Node.rotate(axis, angle).translate(...)` API; the helper computes the
  axis-angle form of the frame rotation. No new Rust transform primitive is
  required.
- `outline() -> Path2D`: project the outer (and later inner) loops into local
  `(x, y)` coordinates. Only planar faces; non-planar faces raise `ValueError`
  for now.
- `bounds()` in local coordinates, for fitting text.

`dice.face_frame(face)` accepts a `Node.faces()` dict (or index plus a node via
a small `dice.faces(node)` wrapper). `dice.face_outline(...)` is the shorthand.

### 4. Path helpers (Rust `Path2D` methods)

Small additions used by text layout and previews:

- `path.appended(other) -> Path2D`: concatenate closed contour sets.
- `path.translated(dx, dy) -> Path2D` and `path.scaled(s) -> Path2D`.

`face_preview` returns `outline.appended(glyph_path)`. In the existing
even-odd SVG viewer this draws the face filled with the glyph cut out, which is
enough to verify placement and orientation.

### 5. Text paths: `js.font_text(font, text, target_size=None, margin=0.0)`

New font helper alongside `font_glyph`:

- Lay out a short string with real glyph advances from `ttf-parser`; no kerning
  in the first pass unless it is trivial to add.
- Supports `\n` for stacked lines (used for faces with two labels such as
  `["6.", "9."]`); each line is centered and the block is centered/scaled by
  the existing `prepare_glyph` logic.
- `target_size`/`margin` have the same meaning as `font_glyph`: the largest
  block dimension becomes `target_size * (1 - 2*margin)`.
- Returns one `Path2D`; `area()` is the total footprint area.

Tests: `"6."` produces the expected contour count (6 + period), `"12"` has
two glyphs, bounds obey `target_size`, and whitespace/missing glyphs raise.

### 6. Engraving on arbitrary faces

`dice.engrave_on_face(node, face, path, depth=1.0, overcut=0.0) -> Node`:

- Build local `extrude(path, depth + overcut)`.
- Place it with `frame.place(local_origin=(0, 0, -depth))`; local `+z` maps to
  the face normal, so the top is flush with the face (`overcut=0`) or protrudes
  `overcut` outside it.
- Return `difference(node, placed)`.
- Multi-island paths are split with `Path2D.components()`; their placed
  extrusions are unioned into one subtractor.

`dice.engrave_labels(node, labels, font, ...) -> Node`:

- `labels` accepts either `{face_index: text_or_list_of_texts}` or a sequence
  of `(face_index, text)` pairs. Indices are zero-based. A list of texts is
  stacked as separate lines.
- Compute all face frames first, split every label into single-outer
  components, union all component tools into one multi-solid tool, and do one
  `difference`. A tiny internal overcut keeps the tool caps off the die face;
  the visible groove remains `depth` deep.
- Text size defaults to `min(local face width, local face height)`; a `size=`
  override and per-label `margin` are available.
- Text up defaults to local `+y` (which came from world `+z`, or `+y` for
  horizontal faces). An explicit per-face rotation is available to spin a
  label.
- `dice.face_preview(node, face_index, text, font, ...) -> Path2D` reuses the
  same fitting/frame code.

Tests: one-face and all-face engraving on a hull cube/irregular hull;
expected volume `V - sum(area_i * depth)`; watertight/manifold; all labels
strictly inside their face outline; preview path contains face + glyph
contours.

### 7. Example / notebook

Added as `examples/dice-polytope.py` (marimo), with an end-to-end acceptance
test in `tests/test_dice_polytope_workflow.py`. Notebook cells:

1. point-cloud editor -> `convex_hull` -> `MeshViewer`
2. font path, label mapping, and depth/margin controls
3. per-face `Path2DViewer` preview with face index/normal
4. final engraved `MeshViewer` + STL export

## Implementation checklist

1. [x] `src/hull.rs`, `convex_hull` binding, Rust + Python hull tests.
2. [x] `Node.faces()` and Python `FaceFrame` / `face_outline` tests.
3. [x] `Path2D.appended/translated/scaled`.
4. [x] `font_text` and tests (`"A"`, `"6."`, `"12"`, multi-line).
5. [x] `extrude_on_face` + `engrave_on_face`; one-face engraving test.
6. [x] `engrave_labels`, preview helper, full-die tests.
7. [x] Notebook/example and a small acceptance script.

Each step is separately testable; only step 5 touches the boolean risk area,
and it reuses the already-working flush difference path.

## Resolved decisions

1. **Face ordering** — labels are assigned by the zero-based `faces()` index;
   the mapping from face index to string/list is explicit. The notebook will
   display indices/normals so the mapping is visible. No automatic D&D
   numbering is assumed for now.
2. **Multiple labels on one face** — a list/tuple becomes stacked lines
   (`["6.", "9."]`); side-by-side layout can be added later if needed.
3. **Text upright direction** — default local `+y`, derived from world `+z`
   projected onto the face (world `+y` fallback for horizontal faces). An
   explicit `up=` or in-plane rotation is available.
4. **Convex-hull input size** — target up to roughly 100 input vertices;
   support-plane enumeration is comfortable there. Revisit the algorithm only
   if larger point clouds become interesting.
5. **Flush vs overcut default** — default `overcut=0` (flush engraving) because
   the existing dice path handles it; `overcut` remains a diagnostic fallback.

## Lessons learned

- The zero-based, explicit face-index mapping was the right contract: the
  notebook face table makes the mapping visible without inventing a D&D
  numbering scheme.
- Local `+y` from projected world `+z` is simple and predictable across regular
  and irregular hulls; axis-angle conversion from that frame needs dedicated
  90°/120°/180° and round-trip tests.
- Multi-character labels are fundamentally multi-island paths. Splitting with
  `Path2D.components()`, extruding each island, and subtracting one unioned
  multi-solid tool with a tiny internal overcut was much more reliable than
  sequential per-glyph differences.
- Flush multi-hole caps are the risk concentration. The mesher now retries
  hole-bridging orders and bridge modes, but a proper constrained triangulation
  remains the long-term fix.
- Test on both a cube and an oblique irregular hull. The cube validates
  orientation; the irregular hull exposes boolean and meshing sensitivity.
- Keep the notebook on auto-fit text sizes. Very small explicit sizes can
  expose sliver faces that the normal workflow avoids.
- `marimo check` plus a headless `marimo export html` is a cheap way to keep the
  example executable, not just syntactically valid.
