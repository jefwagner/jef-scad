# Font ingestion and the dice application

The first application is a 3D-printable D&D die face: a cuboid with a font glyph
engraved into one face. This exercises the whole stack — font outline →
`Path2D` → extrusion → boolean difference → mesh → STL.

## 1. Font parsing

Use `ttf-parser` in `src/font.rs`. Tier 1 supports TrueType (`.ttf`) outlines;
CFF/cubic (`.otf`) is Tier 3 and may return `Unsupported`.

### 1.1 API

```rust
pub fn glyph_path(font_path: &Path, character: char) -> Result<PathData, JefScadError>;
```

Steps:

1. Read the file, `ttf_parser::Face::parse(&data, 0)`.
2. `let gid = face.glyph_index(character).ok_or(InvalidInput("glyph not found"))?`.
3. `let mut builder = PathBuilder::new(); face.outline_glyph(gid, &mut builder)?;`.
4. Convert font units to model units:
   - `scale = 1.0 / face.units_per_em() as f64` (normalize em to 1.0);
   - the dice script rescales to the die face, so the exact unit is not
     important, but the outline must be uniformly scaled.
5. Close every contour: `OutlineBuilder::close()` ends the current contour; if
   the last emitted point is not the start, add a line to the start before
   closing.
6. Leave out what draws nothing: a closed contour that is one point (an anchor for accents, "u" in
   DejaVu Sans), lies on one straight line, or runs back along itself, and a line from a point to
   itself ("a" in DejaVu Serif Italic). This holds for fonts only: `Path2D.finish()` still refuses a
   contour without area that a user draws. A figure eight, whose halves cancel, is not left out.
7. Return the `PathData`; do not normalize winding here (the dice layer does it,
   or a shared `normalize_winding` helper can be used by both).

### 1.2 `OutlineBuilder` mapping

| Font event | `Path2D` call |
|---|---|
| `move_to(x, y)` | close previous contour if open; `start_contour(x, y)` |
| `line_to(x, y)` | `line_to(x, y)` |
| `quad_to(cx, cy, x, y)` | `quad_to(cx, cy, x, y)` |
| `curve_to(c1x, c1y, c2x, c2y, x, y)` | `cubic_to(...)` (Tier 3 for CFF; Tier 1 TTF should not emit this) |
| `close()` | `close()` |

`ttf-parser` emits coordinates in font units with **y up**. The model’s profile
plane is also y up (extrusion +z), so no axis flip is required. If a different
convention is chosen, document it in `notes/design-decisions.md` and apply it
consistently in both the path and the viewer.

Because `Path2D` is persistent, the outline builder must thread the current
handle through every event: `path = path.line_to(...)`, `path = path.quad_to(...)`,
and `path = path.close()` before the next `move_to`. Never rely on in-place
mutation; the builder is mapping font events onto immutable handles.

### 1.3 Winding normalization

Fonts disagree on contour orientation (TrueType outer contours are commonly
clockwise in y-up units; CFF commonly counter-clockwise). Do **not** assume.

`normalize_winding(path: &PathData) -> PathData` (shared helper):

1. Compute each contour’s signed area (exact Green’s-theorem integral, including
   line/quadratic/cubic/arc terms — a chord-only shoelace is wrong for beziers).
2. Determine nesting depth of each contour with a point-in-contour test: take a
   point on the contour, offset slightly inward/outward, or use a representative
   point and count how many other contours contain it.
3. Even depth → **outer**; force CCW.
4. Odd depth → **hole**; force CW.
5. Return a new `PathData` with the same geometry and normalized orientation.

The signed-area integral MUST be exact for quadratic beziers (the dice case) and
correct for cubics. Add a regression test with a line+quadratic contour whose
chord endpoints are collinear; a chord-only shoelace reports zero area there.

### 1.4 Glyph preparation for the die face

`prepare_glyph(path, target_size, margin)`:

1. Normalize winding.
2. Compute the path bounding box.
3. Uniformly scale so `max(width, height) = target_size * (1 - 2*margin)`.
4. Translate the bbox center to the origin.
5. Return the prepared path and its model-unit footprint area.

The glyph is placed at the center of the die’s top face (the top face is the xy
plane at `z = +size/2`).

## 2. The dice application

`examples/dice.py`:

```bash
uv run python examples/dice.py \
    --font tests/data/DejaVuSans.ttf \
    --char A \
    --out /tmp/die-A.stl \
    [--size 20] [--depth 1.0] [--margin 0.15] \
    [--poke-through] [--linear-deflection 0.05] [--angular-deflection 15]
```

### 2.1 Construction

1. `die_size = size` (mm), `depth = depth` (mm), `margin` fraction.
2. `cube = cuboid(size, size, size)` (centered at origin; top at `z = size/2`).
3. `glyph = font.glyph_path(font, char)`; `prepare_glyph(glyph, size, margin)`.
   The Python binding exposes the combined convenience call
   `js.font_glyph(font, char, target_size=size, margin=margin)`.
4. Build the engraving solid:
   - **flush (default):** `extrude(glyph, depth)` then translate to
     `z = size/2 - depth`. The glyph top cap is exactly coincident with the cube
     top face. This is the clean-engraving case and exercises Phase 4.5.
   - **poke-through (`--poke-through`):** `extrude(glyph, depth + 2.0)` then
     translate to `z = size/2 - depth`. The top cap is 2 mm above the cube, so
     there is no coincidence; this is the de-risking path.
5. `result = difference(cube, engraving)`.
6. `mesh = result.mesh(linear_deflection=..., angular_deflection=...)`.
7. Validate `mesh.is_watertight()` and `mesh.is_manifold()`.
8. `mesh.export_stl(out)`.

The glyph is extruded along +z. The die’s top face normal is +z; the engraving
solid’s top cap outward normal is +z as well, so the flush case is the
**aligned** difference rule in `boolean-ops.md` §7.

### 2.2 Output summary

Print a short report to stdout:

```
glyph: 'A' from <font>
contours: 2 (1 outer, 1 hole)
glyph area: <area> mm^2
die: 20 x 20 x 20 mm, engraving depth 1.0 mm
volume: <measured> mm^3 (expected <cube - area*depth>)
watertight: yes
wrote: /tmp/die-A.stl
```

The expected volume for both flush and poke-through is
`size³ - footprint_area * depth`, within the mesh tolerance. For flush, the
subtractor’s volume above the cube is zero; for poke-through it is outside the
cube and does not count.

### 2.3 Acceptance glyphs

Use `A` as the primary test glyph (one hole). Also test `O` (one hole, curved
quadratic outline), `B` (two holes), and a glyph with no hole (`H`). Multi-outer
glyphs such as `i` are Tier 2 (multiple outer contours); Tier 1 MAY raise
`Unsupported` for them.

## 3. Failure modes to report, not paper over

- Glyph outline empty or `.notdef` → `InvalidInput`.
- Open contour after outline parsing → `InvalidInput`.
- Self-intersecting glyph outline → `Unsupported` (do not attempt repair).
- Winding that cannot be normalized because the nesting test is ambiguous
  (overlapping contours) → `Unsupported`.
- Boolean produces a non-watertight mesh → `Topology`, with the count of open
  edges. Do not export.
- Coincident flush case leaves a zero-thickness sliver → `Topology`; fall back
  is not automatic. Report it and use `--poke-through` for a diagnostic run.

## 4. Tier 1 definition of done for the dice

- `A`, `O`, `B`, `H` each produce a watertight STL.
- Measured volume matches `size³ - footprint_area*depth` within 1% (mesh
  deflection) for both flush and poke-through.
- `select_contains(result, point_in_groove).num_solids() == 0` (the groove is
  outside the solid), and a point in the die material returns 1 solid.
- The top face of the result has an inner loop matching the glyph outline; this
  is asserted through the mesh (a watertight hole) and through `num_solids() == 1`.
- STL re-parses and passes the manifold/watertight checks.
