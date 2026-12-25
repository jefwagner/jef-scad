# Unsupervised run: multi-digit dice labels (roadmap items 1–2)

Goal: `notes/goal-2026-12-13-multi-digit-labels.md` (approved by jef in
control, 2026-12-13). Branch `agent/2026-12-13-multi-digit-labels` from `dev`
at `e99878b`. Agent: Claude Code (Opus 5.5) on jef's plan, no spend tracking.

**Status: done.** All three steps are complete. Every strict xfail the goal
named is unmarked and passes, and step 2 did not stall. 9 commits. The wall
clock ran from 22:15 UTC (first commit) to about 23:10 UTC, under an hour.

## What was done

### Step 1: three small exact bugs (one commit each, plus two follow-ups)

1. **Cubic Bézier signed area** (`1884874`). `cubic_power` returned its
   power-basis coefficients highest power first, while `poly_derivative`
   and the integration loop read them lowest first. Fixed the order (its
   only caller). There is a Rust unit test against the closed form. The two
   strict xfails in `tests/test_path_area.py` are unmarked. A clippy
   follow-up is `e8b6f75`.
2. **"11" nested as a hole** (`1db5a3f`). **The hypothesis is confirmed,
   with a refinement**, from a diagnostic probe. Each "1" starts on a
   vertical edge, so `representative_point`'s nudge is purely horizontal
   and the ray runs exactly at the twin's matching vertex height. That alone
   is harmless, because the half-open crossing rule is exact on a closed
   polyline. But `point_in_contour_approx` re-evaluated each segment's own
   start, and after translation and scaling adjacent segments disagreed by
   an ulp (6.9e-18 at size 0.3). The polyline was open exactly where the ray
   passed. The fix closes the sampled polyline by construction. Tests:
   - Rust unit tests: a 1-ulp joint gap; "11", "111", "1111" and "88" at six
     sizes.
   - `tests/test_repeated_glyphs.py`: "11", "111", "1111" at 0.05, 0.1, 0.3
     and 1.0.
   - `test_repeated_glyph_splits_into_two_components` is unmarked.
   - `test_d20_regular_engraves` passed with step 1 alone; it is unmarked
     in `622d968`.
3. **Mesher panic** (`6083005`). The structured-patch path indexed both side
   columns at `n_v` before checking their lengths. It panicked at every
   nonzero angle tried. **The root cause is in the mesher, not upstream.**
   The rotated b-rep has the same seven faces, of the same types, as the
   unrotated one, which always meshed. New test
   `tests/test_rotated_sphere_minus_box.py` runs at 0.7, 0.3 and 2.0 rad:
   closed, manifold, volume within 1% (actual: 0.37%, faceting). Side effect:
   the four `sphere-minus-box` oracle skips in `test_boolean_transform` now
   run and pass (skips 42 → 38).

### Step 2: booleans between parallel curved extrusions

- **`166d4a8` — the SSI.** Two surfaces swept along one direction meet only
  in rulings through the 2D crossings of their cross-sections. Projection
  along the direction is affine, so the sections are exact: a Bézier, a
  conic by conjugate semi-diameters, or a line. `src/section2d.rs` finds the
  crossings. Line or conic against anything uses implicit sign changes,
  bisected. Bézier against Bézier uses hull subdivision plus Newton.
  Tangency is contact, and overlap is a named error.
  `boolean::parallel_ruled_cuts` lifts and clips each ruling. It is
  dispatched for parallel extrusion/cylinder pairs, and from
  `plane_extrusion_cuts` when the plane contains the direction, which
  replaces the "plane parallel to extrusion direction" error. This alone
  unmarks `test_d100_regular_engraves`, `test_d12_oblique_engraves` and
  `test_union_of_the_glyph_tools_of_a_two_digit_label`. The glyphs never
  touch, so the pair only had to answer "no crossing".
- **`25e66cb` — three fixes on paths that walls which really cross go
  through.** None was needed for the dice. All showed up in the new
  acceptance tests:
  1. `plane_extrusion_cuts` put clipped endpoints at the outer edge of the
     tolerance band, not the middle that the spec requires ("cut pcurve
     leaves its face uv domain").
  2. `refine_to_boundary` ignored Bézier boundary edges. A conic section
     clipped against a glyph-like outline ended at the 16-chord polyline,
     2.7e-3 off the curve, which gave an open result.
  3. The mesher refined trimmed arc and ellipse walls but not quad or cubic
     ones. A Bézier wall with a hole kept ear clipping's chords across the
     wall. **That mesh was closed and manifold but 12% short in volume.**
- **Decision 5.** The spec covered only the conic case. **The choice is
  analytic, not the numeric marcher**, recorded in `notes/spec-decisions.md`.
  `spec/boolean-ops.md` §3.2 gains "Parallel ruled walls". The plane-parallel
  bullet, the arc-wall unsupported list and the `refine_to_boundary`
  sentence are updated in the same commits as the code.
- **Tests.** `section2d` unit tests (including 1e-3, 1 and 1e3), plus
  `tests/test_parallel_ruled_walls.py`:
  - five wall pairs: parabola×box planes, parabola×parabola, degree-elevated
    cubic×parabola, parabola×cylinder, parabola×arc wall;
  - each as difference, union and intersection, at 1e-3, 1 and 1e3, against
    exact or integrated areas;
  - two-glyph tool unions "10", "60", "00", "69" at three scales;
  - 57 tests in all.

  Coverage: the S-PL-EXP row is updated and a new S-EX-EX-RULED row added
  in `notes/coverage/03-surface-pairs.md`.
- **Dice probe** (mode `one`): **28 of 28 OK**, against 20 in the
  evaluation. The table is in `notes/dice-2026-12-multi-digit.md`.

### Step 3: docs (`670e5b7`)

`notes/remaining-work.md` (Completed, new order starting at mesh quality),
`backlog.md` (three bugs ticked) and the `AGENTS.md` Status.

## Test results (final)

| Check | Base `e99878b` | Now |
|---|---|---|
| `cargo test` | 222 passed / 2 ignored | 231 passed / 2 ignored |
| `cargo clippy --all-targets -- -D warnings` | clean | clean |
| `cargo fmt --check` | clean | clean |
| `pytest` (after `maturin develop`) | 2402 passed, 42 skipped, 29 xfailed, 1 xpassed | **2491 passed, 0 failed, 38 skipped, 22 xfailed, 1 xpassed** (5 min 22 s, at `25e66cb`; later commits are docs only) |
| strict xfail marks removed | | 7: two in `test_path_area.py`, "11", d20 regular, d100 regular, d12 oblique, the two-digit tool union |
| `git diff e99878b -- tests/` (existing files) | | only the 7 removed mark lines |
| `git diff e99878b -- python/` | | empty: no routing around the boolean |

Step 1 was also checked green on its own commits. A separate checkout at
`622d968` gave clippy and fmt clean, cargo 225 passed, and pytest 2431
passed, 0 failed.

The one xpass is the pre-existing, luck-dependent
`ell-tangent-top-0.001` (non-strict; state 1a). The evaluation's "29
xfailed" included `test_d20_regular_engraves` and the "11" test, so 29 − 7
removed = 22.

## What was learned

- **The dice blocker was not about crossing walls.** Glyph tools never
  touch. The boolean simply had no answer for a parallel curved pair whose
  boxes overlap. Real crossings (tested here with domes) exercise three more
  paths, which had been reached only by arc walls or not at all.
- **Classifying against a sampled outline leaks into geometry.** Any clip
  of an exact curve against a face with a Bézier boundary lands on the
  16-chord polyline, up to the chord's sag. That is ~4e-3 of a glyph
  segment. `refine_to_boundary` now repairs it for conic sections. Other
  clippers may still be exposed (see next steps).
- **A closed, manifold mesh can still be wrong.** The 12%-short union passed
  both checks. The acceptance tests compare volumes for that reason.
- Spend tracking does not apply (Claude Code on jef's plan).

## Current state and next steps

- **Print-ready dice now hinge on mesh quality alone** (order item 1). The
  smallest angles are unchanged in kind: 0.000–0.016° default, 0.104–1.6°
  Delaunay. The newly passing multi-digit dice are the worst Delaunay cases.
  A threshold must be agreed with jef first.
- Still open, out of scope:
  - extrusion walls whose directions *cross* (an "unsupported surface
    pair");
  - coincident curved walls (now a named error);
  - extrusion × sphere/cone.
- A candidate for later: `pip2d::classify_sampled` with 16 chords per
  curved boundary segment is the root of the sag issue. Raising the count,
  or classifying against the exact curve near the boundary, would make
  every clipper exact, not only the conic one.

## Incidents

- **The main checkout's venv was touched once.** The container sets
  `UV_PROJECT_ENVIRONMENT=/workspace/.venv`. The first `uv sync` in the
  worktree therefore synced `/workspace/.venv` and uninstalled its editable
  `jefscad`. No tracked file changed. The worktree then used its own venv,
  `worktree/.../.venv`, with the variable overridden. At the end of the run
  `maturin develop` was re-run in `/workspace` (on `dev`, `e99878b`) and
  reinstalled the main checkout's editable `jefscad`
  (`/workspace/python/jefscad`), so the main venv is as it was. Worth
  documenting in `AGENTS.md`: a worktree needs
  `UV_PROJECT_ENVIRONMENT=$PWD/.venv`.
- `~/wiki` was not consulted. The spec and code sufficed, so no
  disagreements are noted.

## For the catalog

- jefscad's polytope dice MVP: **all seven standard dice (d4–d20, d100),
  regular and sheared, engrave single- and multi-digit labels into correct
  solids**, as of 2026-12-13. Mesh quality (sliver caps) is the last item
  before print-ready.
- Technique: **parallel ruled surfaces intersect in 2D.** Extrusions with a
  common direction, cylinders, and planes containing it meet only in
  rulings. Projecting along the direction is affine, so it keeps Béziers
  and conics exact, and the SSI reduces to 2D curve crossings: an implicit
  sign scan, or hull subdivision plus Newton.
- Pitfall: **even-odd ray casting over a polyline sampled per segment** must
  chain the samples. Re-evaluating each segment's start leaves ulp gaps
  that flip parity when the ray runs level with a joint, which is
  guaranteed for translated copies of one glyph.
- Pitfall: **a closed, manifold mesh can be geometrically wrong.**
  Ear-clipped curved faces with holes had chords across the surface. Test
  volumes, not only topology.
- Container pitfall: `UV_PROJECT_ENVIRONMENT` points at the main
  checkout's venv, so `uv sync` in a git worktree acts on the main checkout.
