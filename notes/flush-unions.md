# Flush unions and font letters: the causes

Run `agent/2026-12-24-flush-unions` (`goal-2026-12-24-flush-unions.md`). The base's results are in
`flush-unions-base.md`.

**A rib in the corner of two united boxes failed because of how a point is found to be inside a solid.**
The merged side of an L made of two boxes is one face, on the surface of one box's wall. The kernel counts
how often a ray from the point crosses the solid. At that face it stopped at the size of the one box's
wall, not at the face's outline, and so missed the crossing: points above the floor, beside the wall,
counted as inside. The rib's faces there were thrown away, and the result had holes. Usually that gave
"open result"; in 2 of 3000 random models it gave a wrong volume without an error.

The number of faces wasn't it: the union of the two boxes has 8, as an L drawn as one profile has. No face,
edge or vertex of a result had to change (decision 3 of the goal wasn't needed).

## In the boolean

Each is a rule, not a case: none looks at a shape, a size, a position or an order.

| # | Cause | Smallest case | Rule |
|---|---|---|---|
| 1 | A ray stopped at the stored size of a straight wall | the rib | A straight wall is a plane; only the face's outline bounds it (`raycast.rs`) |
| 2 | Level faces that only share a border were merged whole, though one ran into the other solid | `union(cuboid(3, 4, 1), cuboid(2, 1, 0.5)` at (2, 1, 0.75)`, cuboid(3, 4, 1)` at (3, 0, 0)`)`, boxes only | Then both stay and are cut (`boolean_core`) |
| 3 | The outline algebra looked beside each edge at a fixed distance, past another outline that ran closer | a hole 0.0003 to 0.006 from a wall's foot | It looks nearer than the next edge (`coplanar.rs`) |
| 4 | A short cut whose ends are corners was missed: an edge that ends on a line doesn't cross it | a hull that leaves a box by its lower edge | Ends count (`edge_crossings_of_line`) |
| 5 | A short cut along a face's own edge was taken for a line that only touches the border | a wedge's edge that leaves a hull after 0.0075 | It is kept (`clip_line_to_faces`) |
| 6 | A piece of a long cut lay on an operand's edge as a second edge | a wedge's lower edge on a floor, in line with a wall | It is that edge (`use_operand_edges_for_cuts`) |
| 7 | A cut that hangs in a face was a hole of area -1e-17 | `cuboid(6, 4, 1)` minus a wedge whose edge rests on its front | A walk along each edge and back encloses nothing (`split_face_candidates`) |
| 8 | "Difference had no effect" for a tool that only touches a side | a wedge whose edge is on the L's wall | The check knows a point on a side (`ensure_not_silent_noop`) |

2, 7 and 8 also hit models without a flush union.

## In the mesher

- **The letter "a".** A hole is joined to the outline by a cut. When a side of the hole points at a corner of
  the outline, the shortest cut ran through another corner of the hole, and a triangle was lost. Such a cut is
  now taken only if there is no other. A triangle with a triangular hole shows it, six corners in all.
- **A wall with a corner half way up a side** was meshed as a strip that skipped it: "open boundary".

## In the font reader

- A contour that draws nothing is left out ("u" has an anchor of one point), and so is a line from a point to
  itself ("a" in DejaVu Serif Italic).
- Overlapping outlines ("Ç") are a `ValueError` that says so. **Until now `export_step` wrote such a letter without
  an error, and the file was wrong:** the mark was taken for a hole, so its area was taken away, not added.
  OCP called five of the six tried (ÇçęşŲ) valid, and "ơ" invalid.

## Numbers in the code

No existing constant changed. New ones:

| Where | Value | Why |
|---|---|---|
| `passes_through_a_vertex` | 1e-12 of the cut's length | rounding of a point on a line; it only ranks cuts |
| `clearance` | half the distance to the next edge | any fraction below 1 would do; 1e-9 on the ends of an edge, for rounding |
| `along_edge` | 1e-9 of the line's length | the same 1e-9 as the border's band in `classify_sampled` |
| `drop_strays`, `draws_nothing` | 1e-9 em | font units are 1/16384 em or more |
| `validate_apart` | 0.5% of the outline | the most that 32 chords can be off a curve |

## The random models

`tests/flush_union_sweep.py`: eight bases of one to three boxes that line up, one to three sloped convex parts,
half at round numbers and half turned; six results each. The truth is a sum over intersections of convex
parts, clipped plane by plane, without a boolean; it agrees with OCP to 3e-12 on 96 models.

    python tests/flush_union_sweep.py --count 375 --workers 10

| | Base | Now |
|---|---|---|
| **all** | **10400 of 18000**, 7 wrong without an error | **17993 of 18000**, 0 |
| union, base first | 1611 of 3000, 2 wrong | 2999 of 3000 |
| union, base last | 2012 of 3000 | 2999 of 3000 |
| union, shuffled | 1979 of 3000, 1 wrong | 3000 of 3000 |
| base - parts | 1586 of 3000, 2 wrong | 2995 of 3000 |
| parts - base | 1606 of 3000 | 3000 of 3000 |
| intersection | 1606 of 3000, 2 wrong | 3000 of 3000 |
| *one box* | 2243 of 2250 | 2249 of 2250 |
| *floor and wall* | 1136 of 2250, 3 wrong | 2249 of 2250 |
| *not flush* | 2228 of 2250 | 2248 of 2250 |
| *stacked* | 749 of 2250 | 2250 of 2250 |
| *end to end* | 1415 of 2250 | 2250 of 2250 |
| *wall on floor* | 802 of 2250, 4 wrong | 2250 of 2250 |
| *T* | 1311 of 2250 | 2250 of 2250 |
| *box corner* | 516 of 2250 | 2247 of 2250 |

The first six rows are operations, the others bases. The seven that fail raise an error: `one box` 136,
`floor and wall` 178, `not flush` 0 and `box corner` 255 (base - parts: two tools, one of which just reaches
the outside from within), `not flush` 10 (two tools 1.4e-5 apart) and `box corner` 275 (two orders of the
union: an edge that rests on a wall, half covered). They are in `backlog.md`.

## Fonts

Every character from U+0021 to U+024F, each outline extruded and meshed, at size 10.

- **DejaVu Sans** (`tests/test_font_letters.py`): 510 of 525 are right. The other 15 (ÇçęŞşŲƠơƯưǪǫǬǭȩ) are drawn as
  overlapping outlines. All letters and digits of ASCII engrave.
- **40 fonts of matplotlib**, once, by hand. Without `LastResortHE-Regular`, whose glyphs are placeholders and
  can't be meshed before or after: 8670 characters, of which 8485 are right (8349
  before), 162 are the overlap error, and 23 fail: 8 can't be read, 12 have outlines that barely overlap or
  touch, or an edge very near a curve, and 3 are thin brackets whose default mesh is 3% off. No
  character that worked before is refused.
