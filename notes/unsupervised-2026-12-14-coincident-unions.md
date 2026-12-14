# Unsupervised run: coincident unions in a rotated or mirrored frame

Run `agent/2026-12-14-coincident-unions`, 2026-12-14, Claude Code (jef's
plan). Goal: `notes/goal-2026-12-14-coincident-unions.md` (roadmap order
item 1). **Status: done**: every step landed and every check in the
Definition of done holds. 7 commits on the branch. Wall clock: about 45
minutes from the first commit, against a limit of 10 hours. No spend tracking
(per the goal).

## What was done

| Step | Commit | What |
|---|---|---|
| 1 | `9cc79ca` | `_oracle` in `tests/test_boolean_transform.py` narrowed to the 3 by-design messages; new `tests/test_coincident_unions_transformed.py` with the minimal cases as strict xfails |
| 2 | `812ab72` | rotated frame: mesher loop closing, snapping to an orphan vertex |
| 3 | `f951e25` | mirrored primitives: orientation of merged coplanar pieces |
| 4.1 | `8b90518` | "open result" message tested in Rust; Python skip narrowed |
| 4.2 | `ecfea55` | `spec/python-api.md` §6 (`Mesh.refine` / `Mesh.quality`) |
| 5 | `a41b81d` | `notes/remaining-work.md`, `backlog.md`, `AGENTS.md` Status |
| close | (this commit) | changelog, todo, this summary, goal copy |

### Step 1: the narrowed oracle

`_oracle` returns `None` only for a `ValueError` whose message has one of the
following: "non-uniform scale of a sphere makes an ellipsoid, which is not
supported", "non-uniform scale of a revolved solid makes an ellipsoid or an
elliptic torus", or "sheared cuboid transform". Any other exception, panics
included, propagates. On the base kernel, `test_boolean_transform.py` gave
**12 oracle skips**, as expected: `box-inside-a-ball` and `revolve-with-a-cut`
under `scale-x`, `scale-z`, `scale-xyz` and `rotate-then-scale-x`, plus
`lshape`, `box-minus-box`, `three-boxes` and `select-largest` under
`rotate-then-scale-x`. `revolve-with-a-cut` under `rotate-then-scale-x` raises
"sheared cuboid transform" from its box, not the revolve message. The 11
`select-closest` and 8 named-error skips were unchanged. **6 failures**, the
expected six. The same oracle is also used by `test_rotate_then_stretch_a_boolean_result`:
its only oracle errors are `revolve-with-a-cut`'s "sheared cuboid transform",
which is on the list, so nothing there changed.

The minimal cases (`tests/test_coincident_unions_transformed.py`) are: a box
rotated about (1, 2, 3) by 0.9 rad, unioned with itself (the smallest failing
case: even an identical copy failed); two rotated boxes side by side; the
rotated L; the rotated stack of three boxes, in both nestings (a different
cause, so reduced separately); and the union of two mirrored boxes.

### Step 2: the rotated frame (two causes)

1. **`lshape` / `rotate-oblique`: "face loop 0 has a zero-length edge".** The
   b-rep was sound. In the mesher, `dedupe_loop` decided whether a loop's last
   point closes onto its first with `same_uv`, whose tolerance is 1e-9 × the two
   points' own largest coordinate. A cap face's corner at its plane chart's
   origin came back from the last pcurve as (-1.9e-17, -2.0e-17), so the
   tolerance was about 1e-26, the duplicate stayed, and validation saw a
   zero-length edge. The closing check now uses the loop's per-axis tolerances,
   1e-11 of the loop's extent, as the dedup just before it does
   (`src/mesher.rs`). The other uv image of a pole is still kept as a corner (a
   unit test checks this).
2. **`three-boxes` / `rotate-translate`: "open result".** It reduces to
   `A ∪ (B ∪ C)` (or `(A ∪ B) ∪ C` with a translation), with all three sharing
   the x = 0 wall. The first union welds C's corner onto B's but leaves the
   welded-away vertex in the arena, 4e-16 from the live one. The second union
   merges the wall again, and `snap_vertex` took the *nearest* vertex within
   snap. In the rotated frame that was the orphan, so the merged wall's edges
   ran through a vertex its neighbour wall didn't use. `patch::snap_vertex`,
   which `boolean.rs` now shares, prefers a vertex an edge uses and then the
   nearest one. The use check runs only when there are two or more candidates.

No tolerance, transform or input was changed. No spec decision was needed
(both are implementation defects under the existing rules).

### Step 3: mirrored primitives

A reflected primitive is compiled unmirrored, then mapped by a b-rep
reflection (`Context::transform_set`). That reverses every loop and flips each
face's sense, so every face ends up anti-aligned with its mapped surface. In
`merge_coplanar_group`, `coplanar::combine` returns outer loops
counter-clockwise in the chart of `fa`'s surface. `emit_patch_face` takes a
loop as outer only when its winding agrees with the source face's outward
normal. Before, only `fb`'s piece of an anti-aligned union was reversed. For
an anti-aligned `fa`, every merged loop became a hole, no merged face was
emitted, and the result was open. Now each piece that comes from `combine` is
reversed exactly when its own face's outward normal points against the chart's
normal. The anti-aligned-difference piece is `fa`'s own loops, already wound
the way the face runs, and is left alone.

The first version reversed that piece too, and the full suite caught it:
`test_revolve.py::test_cutter_touching_both_caps_changes_nothing`, 3 scales,
because a partial revolve's end cap is anti-aligned. It was fixed before the
commit. Everything else that decides aligned vs anti-aligned, loop direction or
face sense already goes through the face's sense: the pair relation
(`outward_normal`), `split_face_candidates` (`outer_sign`), `component_volume`,
the curved-pair rules (`outward_normal_at`) and point-in-polygon (parity, so
winding doesn't matter).

New tests: mirrored boxes sharing a face anti-aligned; a mirrored box unioned
with its unmirrored twin; the L under mirror then oblique rotation, oblique
rotation then mirror, and a z-mirror then oblique rotation; a difference and
an intersection of mirrored boxes.

### Step 4

- **Decision 4: the Rust unit test plus a narrowed skip.** No input was found
  that fails with "open result" *by design*. The candidates that do fail are a
  2×2×1 slab minus two tools, leaving two quadrants that touch along an edge
  ("edge has 4 coedges"); a cylinder minus an internally tangent cylinder; and
  a box minus a wedge that touches it. All of them are non-manifold or
  tangency results, which roadmap items 1 and 2 may resolve, so they would go
  stale. Unions of boxes touching along an edge or at a vertex already succeed,
  as two solids. `test_open_result_names_edge_location_and_faces` keeps its
  input and assertions and is skipped with that reason. The format is checked
  by Rust `an_open_result_names_the_edge_its_location_and_its_faces`: a box's
  shell with its top face left out, through `reassemble()`.
- **Decision 5:** `spec/python-api.md` §6 now shows
  `quality(sharp_corner=None)` and `refine(..., min_angle=5π/36, ...,
  split_brep_edges=False)`, with notes on radians, the `sharp_corner` keys and
  `split_brep_edges` needing a mesh from a `Node`. `rg -n 'min_angle_deg' spec/`
  finds nothing.

## Test results (final, at the head of the branch)

| Check | Result |
|---|---|
| `cargo test` | 242 passed / 2 ignored (base 236: +6 new) |
| `cargo clippy --all-targets -- -D warnings` | clean |
| `cargo fmt --check` | clean |
| `maturin develop`, then `pytest` | 2554 passed, 0 failed, 32 skipped, 22 xfailed, 1 xpassed (base: 2536 / 38 / 22 / 1) |
| xfail / xpass list | identical to the base (compared test by test) |
| `test_boolean_transform.py` | the 6 cases pass against their in-place oracle; oracle skips: the 12 by-design cases only |
| `git diff 0fa7682 -- tests/` | `_oracle` (decision 3), the skip mark on the "open result" test (decision 4), and one new file |
| Dice probe (`dice_probe.py one`, 32 runs, refined) | all 32 OK; closed, manifold, 1 solid; volume error, refined min angle and target (π/9 or floor) identical to `notes/dice-2026-12-print-ready.md`. Re-run after steps 2 and 3. |

## What was learned

- Rotation rounding exposes every tolerance that is relative to a point's own
  coordinates: near a chart's origin it becomes about 1e-26. Tolerances must
  follow the feature (the loop, the face), not the point.
- Booleans leave welded-away vertices in the arena. Any later lookup by
  position (`snap_vertex`) has to prefer live vertices, or a chained boolean in
  a rotated frame picks the orphan.
- After a reflection, every face is anti-aligned with its surface. Code that
  assumes "aligned unless it's B's piece of an anti-aligned union" breaks only
  on mirrored inputs. Only the coplanar merge made that assumption.

## Current state and next steps

The six bug cases pass, and the transform test fails on any unexpected kernel
error. Next on the roadmap: **a non-manifold-edge policy** (the 8
pinched-cylinder and touching-wedge xfails). It also decides whether an
"open result" input exists by design. Not touched: orphan vertices are still
left in the arena (harmless now that snapping prefers live ones; compacting
the context after a boolean would remove the class of bug outright).

`~/wiki` does not mention mirrored or rotated coincident unions, so there is
nothing to reconcile.

## For the catalog

- jefscad 2026-12-14: coincident unions of boxes built in a rotated or
  mirrored frame fixed (three causes: a coordinate-relative tolerance in the
  mesher, snapping to welded-away orphan vertices, merged-face winding for
  faces anti-aligned with their surface). The transform test's oracle now
  fails on kernel errors instead of skipping.
- Lesson (general, b-rep kernels): after a boolean that welds vertices, orphan
  vertices stay in an append-only arena. Position lookups must prefer live
  entities, or a chained boolean picks the orphan, and only under rounding
  (rotated frames).
- Lesson: an error-message test needs an input that fails *by design*; if none
  exists, test the message on the error in a unit test, so it can't go stale
  when bugs are fixed.
