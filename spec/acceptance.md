# Acceptance

Acceptance is black-box wherever possible: build a model through the Python API,
mesh it, and check geometry with independent oracles. Do not accept “it compiled”
or “the file is non-empty” as evidence.

## 1. Test tiers

| Tier | Location | Rule |
|---|---|---|
| (a) unit | inline `#[cfg(test)] mod test` in Rust | may be rewritten as internals change |
| (b) acceptance | `tests/` Python, public API only | once committed, **do not weaken, skip, or delete**; add tests, fix code |

If a tier (b) test is genuinely wrong, record why in
`notes/design-decisions.md` and change it in a separate commit with the old and
new expectation explained. Never regenerate an expectation to match a bug.

## 2. Oracles

Every geometric acceptance test uses at least one of:

- **Watertightness:** rebuild undirected edge incidence from the triangle index
  list; every edge must have exactly two incident triangles.
- **Manifold orientation:** every edge’s two triangles traverse it in opposite
  directions; signed volume positive.
- **Volume:** divergence theorem on the triangle mesh, compared with an analytic
  value. Relative tolerance: 1% for curved/font meshes, 0.1% for planar-only
  meshes, unless a test states otherwise.
- **Bounding box:** exact analytic min/max within `1e-6 * ref_scale`.
- **Containment:** `select_contains` (or PIS) probes at known inside/outside
  points, including points inside cavities.
- **Round-trip:** write STL/OBJ, re-read, re-run watertight/volume checks.
- **Topology counts:** number of solids, shells, or faces where the contract is
  discrete (`num_solids()`).

Never use the kernel’s own mesher output as the only oracle for the kernel’s
geometry. The mesh is the artifact; the checks re-derive incidence and volume
independently from the triangle list.

## 3. M0 — harness

- `cargo test` runs and reports at least one passing unit test.
- `pytest -v` runs and reports at least one passing test after
  `maturin develop --features extension-module`.
- `python -c "import jef_scad; print(jef_scad.__all__)"` works.
- `anywidget` is installed and importable.
- `tests/data/DejaVuSans.ttf` exists with a license note.

## 4. M1 — geometry, extrusion, mesh, export

### Rust unit tests

- `linalg`: translation/rotation/scaling compose correctly; inverse round-trips.
- `geom`: `eval`/`dt` for line, arc, quadratic, cubic; bezier endpoints and
  derivatives; arc at `t0/t1`; bbox containment.
- `path`: persistent builder returns a new handle per call and leaves the
  receiver unchanged; rejects an open contour on `start_contour`; `finish`
  rejects an open contour and zero area; signed area is correct for
  line+quadratic with collinear chord endpoints; winding classification.
- `brep`: ids and side-tables; `rebuild_indices` populates every table in
  insertion order; `validate()` passes on a cuboid and an extrusion.
- `mesher`: cube mesh watertight; prism; annulus (square with square hole).
- `export`: STL binary/ASCII and OBJ write, read, and round-trip.

### Python acceptance (`tests/test_primitives.py`, `tests/test_mesh.py`)

Path2D value-semantics check:

```python
p0 = js.Path2D()
p1 = p0.start_contour(0, 0)
p2 = p1.line_to(10, 0)
p3 = p2.line_to(10, 10)
p4 = p3.line_to(0, 10)
assert p0.contours() == []
assert len(p1.contours()) == 1
assert p1.contours()[0]["closed"] is False   # p1’s contour is still open
assert len(p2.contours()[0]["segments"]) == 1
with pytest.raises(RuntimeError):
    p1.start_contour(0, 0)            # previous contour still open
with pytest.raises(RuntimeError):
    p2.area()                         # still open
p5 = p4.close().finish()
assert p5.area() == 100.0
assert p4.contours()[0]["closed"] is False   # close() returned a new handle
```

A paired Node check: `b = a.translate(...)` leaves `a` unchanged, and both remain
usable in a later boolean.

```python
m = js.cuboid(20, 20, 20).mesh()
assert m.is_watertight()
assert abs(m.volume() - 8000) < 1e-6 * 8000
```

- Cube 20³: volume 8000, watertight, bbox `(0,0,0)..(20,20,20)`. Linear
  dimensions run `0 -> L`; circular dimensions are centred on the axis.
- Extruded 10×10 square, height 5: volume 500, watertight.
- Extruded square with a centered 4×4 hole, height 5: volume
  `(100-16)*5 = 420`, watertight, and the mesh has a genuine hole (a ray through
  the hole hits no cap; use `select_contains` on a point in the hole if PIS is
  available, otherwise assert `num_solids()==1` and volume).
- STL round-trip: binary and ASCII; re-read volume and watertightness match.
- OBJ round-trip: parse faces, volume matches.

## 5. M2 — planar boolean

### Rust unit tests

- `predicates`: signs for known points; `Zero` only for exactly collinear/
  coplanar.
- `tolerance`: `fuzzy_eq` relative/floor/angular semantics.
- `pip2d`: inside/outside/on-boundary for a square, square with square hole,
  square with two holes; ray degeneracy retry; bezier contour crossing.
- `dcel`: cycle enumeration on a hand-built square, two disjoint squares, square
  with a hole; orientation and hole assignment.
- `boolean`: plane–plane SSI line; SSI clipped to both face domains; edge split
  at a vertex; coincident-plane rules (aligned/anti-aligned).
- PIS: cube interior/exterior/on-boundary; a point inside a cavity is outside.

### Python acceptance (`tests/test_boolean_planar.py`)

**Cube − axis-aligned box.**
`cube = cuboid(20,20,20)`; `box = cuboid(5,5,10).translate(7.5,7.5,15)` (box spans
`z=0..10`, overlapping the cube’s top half). Removed volume = `5*5*5 = 125`.
Result volume `7875 ± 0.1%`, watertight, one solid.

**Cube − rotated box.**
Same box rotated by π/6 rad about z before translating. The rotated square stays
inside the 20×20 top face. Removed volume 125; result 7875, watertight.

**Containment probes.**
A point in the hole `(10,10,17.5)` is outside the result; a point in the
material `(9,9,0)` is inside; a point in the untouched lower half `(0,0,5)` is
inside.

**Coincident rules (unit-level).**
Difference with anti-aligned touching faces leaves the base unchanged; difference
with aligned faces removes the shared patch. These may be Rust tests if the
Python surface exposes the case.

## 6. M3 — ruled boolean, font, dice (Tier 1)

### Rust unit tests

- Plane–extrusion SSI: isoplanar case is the profile at a fixed height; general
  `n·dir ≠ 0` case is the affine image of the profile (test a quadratic).
- Clip an SSI loop to the top face and to the ruled faces; endpoints at the
  vertical edges are found by edge–face intersection.
- Split a ruled face along an isoline; both sub-faces node-consistent.
- PIS ray–extrusion: cube and a glyph prism; inside/outside/on-boundary.
- Coincident aligned flush cap: shared patch removed, hole loop preserved.
- Font: outline events for `A` produce two contours; `O` two; `B` three; `H` one.
- Winding normalization: outer CCW, holes CW; area exact for quadratic.

### Python acceptance (`tests/test_font.py`, `tests/test_boolean_glyph.py`)

```python
path = js.font_glyph("tests/data/DejaVuSans.ttf", "A", target_size=20, margin=0.15)
assert len(path.contours()) == 2
assert path.area() > 0
```

For each glyph in `["A", "O", "B", "H"]`, and each mode in `["flush",
"poke"]`:

- `result = js.difference(js.cuboid(20,20,20), engraving); m = result.mesh()`.
- `m.is_watertight()` and `m.is_manifold()`.
- `num_solids() == 1`.
- `abs(m.volume() - (8000 - area*depth)) < 0.01 * expected`, where `area` is
  `path.area()` for the prepared glyph (same `target_size`/`margin` as the dice)
  and `depth=1.0`.
- `select_contains(result, point_in_groove).num_solids() == 0`.
- `select_contains(result, (9,9,0)).num_solids() == 1`.
- STL round-trip: re-read, watertight, volume matches.

`examples/dice.py --font tests/data/DejaVuSans.ttf --char A --out /tmp/a.stl`
must exit 0, print the expected-volume line, and produce a watertight STL.

**Tier 1 is met only when all of M1–M3 acceptance is green, including both flush
and poke-through.**

## 7. M4 — viewers (Tier 1.5)

`tests/test_viewers.py`:

- `Path2DViewer(path)` constructs; `_path` payload is non-empty and JSON
  serializable; contains the same contour count as the path.
- `MeshViewer(mesh)` constructs; `_mesh` payload has `len(vertices) ==
  len(mesh.vertices)` and `len(triangles) == len(mesh.triangles)`.
- Importing `jef_scad.viewers` does not require a browser or network.
- The JS asset/string is non-empty.

Manual checklist (recorded in `notes/run-status.md`, not automated):

1. In Jupyter, display `Path2DViewer` for a glyph with a hole; the hole is
   visibly a hole.
2. Display `MeshViewer` for the dice; orbit and zoom work; wireframe toggle
   works; no network access is needed.
3. In marimo, `mo.ui.anywidget(MeshViewer(mesh))` renders and responds.

## 8. M5 — curved surfaces and general CSG (Tier 2)

### Rust unit tests

- Ray–plane, ray–cylinder, ray–cone, ray–sphere; hits, misses, tangencies.
- PIS on a cylinder, sphere, and cone; on-boundary at the surface; inside/outside.
- Plane–cylinder SSI: circle for a plane perpendicular to the axis; ellipse for a
  tilted plane.
- Curved-face splitting and mesh refinement: a cylinder’s lateral surface meshes
  watertight and within deflection.
- Multi-solid reassembly: two disjoint shells from one difference.

### Python acceptance (`tests/test_curved.py`)

- Sphere `r=5`: volume `4/3π125 ≈ 523.60`, watertight.
- Cylinder `r=3,h=10`: volume `90π ≈ 282.74`, watertight.
- Cone `r=3,h=10`: volume `30π ≈ 94.25`, watertight.
- Cube 20³ − cylinder `r=3`, overlapping the top 5 mm: removed `45π ≈ 141.37`;
  result `7858.63 ± 1%`, watertight.
- Cylinder `r=5,h=20` − block `z∈[-1,1]`: `num_solids() == 2`; sum of volumes
  `450π ≈ 1413.72 ± 1%`; each component watertight.
- Selection: `select_contains` picks the component containing the probe;
  `select_largest` picks the larger; disjoint `select_contains` returns empty.
- Union of two overlapping cubes: volume less than the sum, equal to the union
  computed analytically; watertight.
- Intersection of two overlapping cubes: expected overlap volume; watertight.

### Contact cases

Two 10³ cubes at the origin and translated, per `boolean-ops.md` §7.5. Contact
dimension decides the rule, so these four cases together pin the boundary
between `§7.1` and `§7.5`:

| Offset | Contact | Union | Intersection | Difference |
|---|---|---|---|---|
| `(10, 0, 0)` | face (dim 2) | one solid, volume 2000, watertight | empty | volume 1000 |
| `(10, 10, 0)` | curve (dim 1) | `num_solids() == 2`, 2000 total, each watertight | empty | volume 1000, minuend faces intact |
| `(10, 10, 10)` | point (dim 0) | `num_solids() == 2`, 2000 total, each watertight | empty | volume 1000, minuend faces intact |
| `(5, 0, 0)` | volume (dim 3) | 1500 ± 0.1% | 500 ± 0.1% | 500 ± 0.1% |

For the two `num_solids() == 2` rows, the components must not share a b-rep edge
or vertex: coincident geometry across solids that stay separate is not unified
(`boolean-ops.md` §7.4). `select_contains` must pick the component containing the
probe.

### Nested regions

A coincident patch whose footprint has an island inside a hole (the planar
analogue of a glyph counter: square outer, square hole, smaller square inside the
hole) resolves to two faces — the outer-with-hole and the island. Volume and
solid count match the analytic value and the mesh is watertight. This pins the
containment-depth rule that assigns loops to outers and holes.

## 9. M6 — Tier 3

- Torus volume `2π²Rr²` within 1%.
- Constrained NURBS fallback for one non-uniform-scaled surface (e.g. sphere →
  ellipsoid): mesh watertight, volume within 1% of the analytic ellipsoid.
- Tangency case (two cubes touching at a face, union) produces a clean join or a
  documented `Unsupported`; no sliver.
- Deflection sweep: halving the deflection reduces the volume error on a sphere;
  the b-rep is unchanged (`num_solids` and topology counts stable).
- Regression corpus: every earlier acceptance case still green.

## 10. Commands and reporting

At every milestone:

```bash
cargo fmt --check
cargo clippy
cargo test
maturin develop --features extension-module
pytest -v
```

Record in `notes/run-status.md`: milestone, commit, spend, test counts (passed/
failed/ignored), and the acceptance checks that are green. At the end, run the
full suite once more and put the exact counts and failures in the email and the
committed summary.

## 11. Tier declaration

Use the lowest tier with an unmet criterion:

- **Tier 1:** M0–M3 green, including glyph `A/O/B/H` × flush/poke, dice STL.
- **Tier 1.5:** Tier 1 plus M4 automated + manual checklist.
- **Tier 2:** Tier 1.5 plus M5 green.
- **Tier 3:** Tier 2 plus M6 green.

If a later-tier feature exists but an earlier criterion fails, declare the
earlier tier. Partial features are reported as “present but not accepted,” with
the failing test named.
