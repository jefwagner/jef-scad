# Scale sensitivity: small-part engraving booleans are fragile

Status: **resolved 2026-11-24** (see "Resolution" at the end); remaining gaps listed there  
Reported: while building the d8 `examples/dice-polytope.py` marimo notebook  
Related: `notes/dice-polytope-plan.md`, `notes/mesh-triangulation-slivers.md`,
`spec/boolean-ops.md`, `spec/meshing-export.md`, `src/boolean.rs`,
`src/mesher.rs`, `python/jefscad/dice.py`

## Symptom

A unit-scale octahedron with 8 engraved face labels fails to compile/mesh:

```text
RuntimeError: open result: edge 495 has 1 coedges
```

The traceback points at `d8.mesh()`, but `Node` operations are lazy. The failure
is actually in the engraving boolean, not in the mesher or STL export. The same
notebook works after scaling the octahedron by 10×.

Other errors seen from the same geometry, depending on text size/depth and which
faces are engraved:

- `boolean: cut pcurve leaves its face uv domain`
- `boolean: plane parallel to extrusion direction`
- `boolean: unsupported surface pair`
- `mesh edge N is on an open boundary`
- `mesh face N has zero area`
- `failed to triangulate face with holes`
- `edge EdgeId(N) endpoints do not match its vertices`

This is not one bug; it is a cluster of tolerance/arrangement failures that all
become reachable when the workpiece is small and the engraving tool is large
relative to the part.

## Minimal reproducer

The notebook’s original geometry:

```python
import jefscad as js
from jefscad import dice

points = [
    (0, 0, -1), (1, 0, 0), (-1, 0, 0),
    (0, 1, 0), (0, -1, 0), (0, 0, 1),
]
octahedron = js.convex_hull(points)

labels = {0: "1", 1: "5", 2: "3", 3: "7",
          4: "2", 5: "6", 6: "4", 7: "8"}

d8 = dice.engrave_labels(
    octahedron, labels, "tests/data/DejaVuSans.ttf",
    size=0.8,     # notebook value
    depth=1.0,    # default
)
d8.mesh()         # raises "open result: edge 495 has 1 coedges"
```

The same code with `points` multiplied by 10 works.

## Why the unit-scale geometry is hostile

For the octahedron with vertices at `±1`:

- Face inradius (centre-to-face distance) is `1/sqrt(3) ≈ 0.577`.
- The default `depth=1.0` makes every engraving tool extend past the centre and
  out the opposite side of the die. Tools from adjacent/opposite faces overlap
  and cut through side faces.
- A triangular face has local bbox height `≈1.225`, but its inradius is only
  `≈0.408`. `size=0.8` is roughly 2× the face inradius, so glyphs cross the
  face boundary.
- `_fitted_face_text` auto-sizing uses `min(face bbox width, face bbox height)`.
  On a triangle that is also larger than the inscribed usable area, so auto-fit
  is not a safe fallback here.

So the notebook triggers both “text too large for the face” and “cut too deep for
the part” at once. The Boolean then has to handle tools that pass through
multiple faces and overlap each other, which is exactly the fragile case.

## Evidence

### Simple square on each octahedron face

A `0.3 × 0.3` square, `depth=0.2`, engraved with `dice.engrave_on_face`:

- unit scale: works on 4 of 8 faces, fails on the other 4;
- 2× scale: all 8 work;
- 10× scale: all 8 work.

### Full 8-label engraving

At unit scale, all tested combinations failed:

| size | depth range tested | result |
|---|---|---|
| `0.2 … 0.8` | `0.02 … 0.2` | all failed |

At 20× and 50× scale, with sizes and depths also scaled:

| relative size | relative depth | result |
|---|---|---|
| auto (`size=None`) | `0.02 … 0.2 × scale` | fail |
| `0.3 × scale` | `0.02 … 0.2 × scale` | fail (`mesh face N has zero area`) |
| `0.4 × scale` | `0.02 … 0.2 × scale` | **all 8 labels OK** |
| `0.5 × scale` | `0.02 … 0.2 × scale` | **all 8 labels OK** |
| `0.6 × scale` | `0.02 … 0.2 × scale` | mixed, often zero-area face |
| `0.8 × scale` | shallow depth | OK |
| `0.8 × scale` | `0.2 × scale` | fail (`cut pcurve leaves face uv domain`) |

`0.4 × scale` is essentially the face inradius for this octahedron, which is a
useful sanity check: text should be sized against the inscribed area, not the
bbox.

### Working notebook setting used for now

The d8 notebook was reworked at 10× scale. A known-good 20× variant is:

```python
points = [(x * 20, y * 20, z * 20) for x, y, z in points]
d8 = dice.engrave_labels(
    octahedron, labels, font,
    size=8.0,     # ~0.4 × scale, about the face inradius
    depth=1.0,    # shallow cut
)
```

This masks the issue but does not fix it. Unit-scale authoring should work.

## Kernel-side causes to investigate

These are the concrete places where scale assumptions leak in. Line numbers will
drift; search the constants.

1. **Absolute-ish thresholds in boolean/mesher decisions.**
   - `src/boolean.rs`: `pair_overlap_area(...) > 1e-9`,
     `snap = 1e-6 * scene_scale`, several `1e-9` point/parameter dedup radii,
     `1e-12`/`1e-14` degeneracy tests.
   - `src/mesh.rs`: triangle area threshold `1e-14`.
   - `src/mesher.rs`: hole bridging / ear clipping has retry modes but no
     scale-aware fallback; small pockets fall into
     `failed to triangulate face with holes`.
   These should be derived from the model/scene bbox diagonal consistently, not
   hard-coded absolute values.

2. **Disjoint tool solids are not handled cheaply.**
   `engrave_labels` unions all per-face text tools into one subtractor. When the
   tools are spatially disjoint, the Boolean should be able to concatenate
   components without running full surface–surface intersection across unrelated
   face pairs. Instead, two disjoint text tools can fail to union:
   `boolean: cut pcurve leaves its face uv domain`. Similarly, a difference with
   two disjoint subtractors fails where each subtractor alone succeeds.
   - A bbox-disjoint fast path for union and difference (partition by connected
     bbox overlap, process independently, reassemble) would both fix this class
     and speed up multi-face engraving.

3. **Multi-solid reassembly is all-or-nothing.**
   The `reassemble` check requires every edge to have exactly two coedges over
   the whole result. A failure in one tool/cut invalidates the whole die. It
   would be valuable to isolate per-component failures and keep the successful
   components, at least in diagnostics, or to fail with the offending face/tool
   rather than an edge id.

4. **Text fitting is not shape-aware.**
   `python/jefscad/dice.py` fits text to the face bbox. For triangles this
   permits text that does not fit inside the face. A future fit should use the
   face’s inscribed circle / distance-to-boundary, or test containment of the
   glyph outline against the face outline.

5. **No validation guard for impossible cuts.**
   `depth` greater than the local part thickness is accepted silently. A
   debug/validation check could warn when a placed tool exits the solid through a
   non-target face.

## Proposed future work / acceptance

Add scale-parametrized regression coverage before changing tolerances:

1. Engrave a square and a full set of labels on the octahedron at scales
   `1, 2, 10, 20, 100`. All must produce the same topology and volume scaled by
   `s^3`.
2. Repeat the same test in all 8 face orientations, not just the cube’s
   axis-aligned faces. The current face-frame/engraving tests mostly use cube
   faces, which is why this escaped.
3. Add unit tests for union/difference of two spatially disjoint text tools.
   These should be topological no-ops apart from combining components.
4. Audit every hard-coded epsilon in `src/boolean.rs`, `src/mesher.rs`,
   `src/mesh.rs`, and `src/tolerance.rs` for scale awareness.
5. Implement the bbox-disjoint fast path for union/difference and re-run the
   full engraving matrix at unit scale.
6. Make `dice` text fitting use inscribed-area/containment logic and add a
   warning for over-deep cuts.

Definition of done: the original unit-scale octahedron notebook, with a
reasonable inradius-based `size` and a depth less than the part thickness,
produces a watertight manifold for all 8 labels without scaling the points.


## Resolution (2026-11-24, branch `scale-robust-booleans`)

The diagnosis above (hard-coded tolerances) was only partly right. The failures
were dominated by a **units bug**: `edge_face_intersections` classified edge
crossings against a face's *natural* uv contours using *plane-frame* uv. For
the line-extrusion walls of a small tool, the natural `u` is the normalized
segment parameter in `[0, 1]`, so crossings of the workpiece's own edges with
the wall *planes*, far outside the walls, tested as inside whenever their world
distance was below 1. The workpiece edges were split with spurious vertices and
meshing failed. Larger models happened to dodge it (s=2, 3 passed; s=0.5, 1, 1.2,
1.5 failed on different faces). Full write-up: `notes/tolerance-audit.md`.

What changed (all on `scale-robust-booleans`):

| Item in "Kernel-side causes" | Outcome |
|---|---|
| 1. absolute thresholds | The real cause was the uv units mismatch (fixed). Also made relative: `.max(1.0)` length floors, overlap-area threshold, bbox-containment margin, loop point dedup, mesh zero-area check, `dice` overcut (was an absolute `1e-3`). Remaining absolute ones are on the curved-SSI path; listed in the audit. |
| 2. disjoint tools | `boolean()` partitions solids into bbox-connected groups; only groups with both operands run the pipeline. 8-tool union 2.1 s -> 0.1 s. |
| 3. all-or-nothing reassembly | Still all-or-nothing, but errors now give edge endpoints, the faces using it, the operation, the group and operand extents. |
| 4. text fitting | Auto size is `min(bbox rule, largest block that fits the face outline)`; square faces unchanged. |
| 5. impossible cuts | `EngravingWarning` for oversized `size` and for `depth` beyond the part thickness (planar parts, `engrave_labels`). |

Before/after, 8 engraved square tools on an octahedron (`s` = vertex distance):

| s | before | after |
|---|---|---|
| 1.0 | `open result` / mesh errors on 4 of 8 faces individually; all 8 together fail | ok |
| 2.0 – 100 | ok (single faces: some failed up to 20) | ok |

Full 8-label engraving (`dice.engrave_labels`, auto-fit, shallow depth):
fails at s<=2 before; now ok for s from 1e-4 to 1e5, volume exactly `s^3`
scaled. The notebook was moved back to the unit-scale octahedron.

Still open (documented, not fixed):

- Squares at s=1e5: `cut pcurve leaves its face uv domain` (xfail test).
- Squares at s<=1e-7: `open result` (1e-7) and, worse, a **silent** uncut
  result at 1e-8.
- Multi-tool engraving still takes seconds (compile of the 8-tool difference is
  ~3 s; `Node.faces()`/`mesh()` recompile each call and are not cached).
- Reassembly is still all-or-nothing (better messages only).
- Flush (zero-overcut) tool caps (`dice.extrude_on_face(.., overcut=0)`, its
  default) fail on some faces, depending on orientation and scale (cube s=1
  faces 1, 2; s=10 faces 0, 2; octahedron s=10 faces 0-3, 5, 7). The cap and die
  face *are* detected as coincident and overlapping (`planes_coincident` and
  `faces_overlap` both true; normals differ by rotation roundoff ~6e-17), so the
  failure is later, in the coplanar patch handling (phase 4.5), which ends in
  `open result`. Relative bbox margin in `faces_overlap` was tried and made no
  difference. `engrave_*` avoid it with a small relative overcut. Pinned by the
  xfail `test_flush_tool_cap_on_cube_faces`.
- `dice` thickness warning is not applied to `engrave_on_face`, to avoid an
  extra compile of the node.
