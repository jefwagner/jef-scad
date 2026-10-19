# Unsupervised run 4 — 2026-10-19 (M5.c, patch identity)

**Tier: 2 per `spec/acceptance.md` §8.** M5.a–M5.c acceptance is green: the
coplanar-group pass resolves coincident planar patches by outline algebra through
the §7.4 identity table. One newly added case (kissing-cube *union*) is not met
and is reported as an open gap.

- Branch `agent/run-2026-10-19`, start `45daa49`, final spend **$5.0383** of
  $9.50.
- Commits: `064b64a` (patch table), `39b6584` (crossings), `bd05bdf` (wiring).

## What landed

- `src/patch.rs`: `SurfaceMap` (plane now, `u_period` reserved), `SurfaceTable`
  with `vertex`/`segment`/`add_member_edge`/`commit`; four unit tests covering
  interning, unordered segments, crossing splits, and commit id maps.
- `coplanar::combine` returns `Region { loops, crossings }`.
- `boolean.rs`: straight-line coincident pairs go through the group pass;
  curved-boundary pairs and nested regions keep the legacy keep/drop rule.

## Results

- Overlapping cubes: union `1500`, intersection `500`, difference `500` — exact,
  watertight, manifold.
- Flush pocket (contained outline) and contained-outline union: green.
- `cargo test`: 64 passed, 0 failed, **0 ignored**.
- `pytest`: 62 passed, 1 xfailed. `cargo fmt` clean, clippy warning-free.

## Open gaps (recorded in notes/design-decisions.md)

1. **Kissing-cube union** — two cubes abutting along an edge: the contact face is
   dropped correctly, but the coplanar side faces are *neighbouring*, not
   overlapping, so no group covers them and the crease edge is not shared.
   `xfail(strict=True)`. Kissing intersection (empty) works.
2. **Nested regions** (an island inside a hole, e.g. the `A` glyph counter) fall
   back to the legacy rule; the group pass needs even-odd loop assignment.
3. **Diagonal overlap** (offset in all three axes) still fails on
   boundary-terminating SSI; out of scope for the spec's acceptance cases.

## Surprises

- The identity table worked on the first real attempt once two global details
  were fixed: split vertices must snap (but only when a straight-line group
  exists, or the curved paths regress), and splitters must reuse an existing
  edge between the same vertices because each group owns its own table.
- The flush glyph regression was not caused by snapping at all: the glyph's
  region has three loops (outer, hole, island), which is why the depth rule is
  the next thing to implement.

## Next steps

Even-odd loop assignment (fixes nested regions *and* the kissing-union crease by
letting abutting neighbours join a group), then the §7.4 curved extension
(surface uv map, seam windows, polyline sampling with exact provenance).

## Wiki proposal (not written; wiki read-only)

The identity-table pattern — decide vertex/edge identity up front in a table
keyed on geometry and provenance, never repair afterwards — is the transferable
lesson; the second is that "coincident" needs to cover *abutting* coplanar
neighbours, not just overlapping ones.
