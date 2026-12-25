# Unsupervised run: flush unions and font letters, 2026-12-24

**The release can go ahead, as far as these two faults go.** A sloped part on a flush union now works, in any
order: a rib in the corner of two united boxes, on it, through it or cut from it. On 3000 random flat-faced
models of that kind, **17,993 of 18,000 results are right and none is wrong without an error**. Before, 10,400 were
right, and 7, from two models, were wrong with no error.

What still fails raises an error: seven results from six models. In four, two sloped tools are cut from a box
and one of them just reaches its outside from within; in one, an edge rests on a wall and is half covered; in
one, two tools pass 0.00001 apart. All are in `backlog.md` with their smallest case.

**The letters work.** Every character of DejaVu Sans from U+0021 to U+024F is a solid of the right volume, "a"
and "u" included, except 15 like "Ç", "ş" and "Ơ" whose mark overlaps the letter in the font. Those are now a
`ValueError` that says so.

**Two things you should know:**

1. **`export_step` wrote wrong files for those 15 letters until now,** with no error: the mark was cut away, not
   added. If you have exported one, make it again.
2. **One old test now skips, so I call the run `partial`.** The goal wants every old test to keep its result.
   `test_multi_tool_engraving_failure_has_operand_context` needs a model that fails, eight tools that meet
   inside an octahedron. It works now, with the right volume, and the test is written to skip then. The same
   message is still checked by its two neighbours. Nothing else is missing.

Goal: `goal-2026-12-24-flush-unions.md`. Branch: `agent/2026-12-24-flush-unions`, off `dev` at `e6e5966`.

## Results

| Check | Base | Now |
|---|---|---|
| random flush models, 18,000 results | 10,400 right, 7 silently wrong | 17,993 right, 0 silently wrong |
| the least right operation; the least right base | 53%; 23% | 99.8%; 99.9% |
| the rib in all six orders, the T, the box corner, turned too | fail | right |
| `first_try_survey.py`, first and turned | 588 of 588, 764 of 764 | the same |
| `shared_edge_sweep.py` | 6397 of 6400 | the same |
| `cargo test --release` | 283 passed | 294 passed |
| `pytest` | 4022 passed, 23 skipped | 4090 passed, 24 skipped; 13 min 23 s |
| `pytest -m grid` | 8387 passed, 1 xfailed | the same, cell by cell; 7 min 14 s |
| the fast set | 1512 passed, 1 skipped | 1560 passed, 2 skipped; 92 s |
| clippy, `cargo fmt --check`, `mypy.stubtest` | clean | clean |
| the docs site | builds | builds with `-W`; its examples pass |
| `tests/` | | new files only |
| the version, `Cargo.lock`, `uv.lock` | | unchanged |
| the PR | | #43; its CI passes on all five platforms |

## What was wrong

- **The rib.** To ask whether a point is inside a solid, the kernel counts how often a ray crosses it. Where the
  two boxes' ends are level, the union has one face, which keeps the surface of one box's wall. The ray
  stopped at that wall's own size, not at the face's outline, and missed the crossing. The backlog had
  guessed that the faces are kept apart; they aren't.
- **Seven smaller causes** came up behind it, found by the random models: short cuts that were missed, edges
  laid on top of each other, faces merged that shouldn't be. Three also hit models with no flush union, such as
  a pocket whose edge just reaches a plate's front. They are in `flush-unions.md`.
- **"a".** A side of its hole points at a corner of its outline, and the mesher cut through another corner on
  the way. A triangle with a triangular hole shows it.
- **"u".** The font holds a single point beside the outline. It is left out when a font is read; a path
  you draw with such a contour is still refused.

No rule looks at a shape, a size, a position, an order or a character. A result has the faces, edges and vertices
it had before. No existing tolerance changed; the new ones are listed in `flush-unions.md`.

## Worth knowing

- One commit, `f11501a`, has Rust tests that don't compile; the next one fixes them.
- jef's computer crashed about ten minutes in. Nothing was lost, and the base was measured again.
- A hand-drawn path with a repeated point passes `finish()` and then can't be meshed. Older than this run;
  in `backlog.md`.
- 39 other fonts: 136 more characters work than before and none fewer. In them, plain letters and digits all work,
  but for the "N" of a font of mathematical symbols.
- The comment at the top of `.github/workflows/docs.yml` still calls it a draft. I can't change that file.

- Both worktrees and the scratch files of this run are deleted. `goal.md` in the main checkout is yours to
  delete; a copy is in `notes/`.

## Next steps

- Review and merge the PR, then the release (R8b).
- Uniting 2D outlines would bring the 15 letters, and is the entry I'd take first.

## For the catalog

- jef-scad: sloped parts on boxes that line up flush work, in any order; before, they mostly failed.
- Every letter of DejaVu Sans up to U+024F can be engraved or raised, but for 15 with an overlapping mark.
- Next: the first release on PyPI (R8b).
