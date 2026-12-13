# Remaining work

Status: active roadmap  
Last updated: 2026-12-13, rewritten from the evaluation `notes/state-2026-12.md`
(brief `brief-2026-12-12-rename-and-evaluate`). Each status below cites the
report item that holds its evidence, as "(state N)".  
Baseline: `cargo test` 222 passed / 2 ignored; `pytest` 2402 passed, 42 skipped,
29 xfailed, 1 xpassed (~4 min).

See `notes/coverage/` for the coverage matrices (what exists, what is tested,
what is missing) and `backlog.md` for the bugs found by the evaluation, each
with a minimal case. The per-track checklists this file carried until
2026-12-12 are in git history (`git show 73c6f62:notes/remaining-work.md`) and
in the dated run notes.

This file is the single running inventory of work not yet finished. Update it
when an item lands: move it to the completed section with its evidence, and
record any decision that changes later work. An item is done only on evidence
from the code: a named test that passes, or a probe.

Definitions:

- **Done** — implemented, tested, and reflected in the public API/docs.
- **Partial** — some cases work, but the stated scope is not complete.
- **Deferred** — understood, not scheduled; the reason is recorded.
- **Open decision** — needs a product/design choice before implementation.


## Suggested order

Agreed with jef, 2026-12-13. Items 1–3 together are "print-ready dice".

1. **Three small, exact bugs** (`backlog.md`), each pinned by a test: cubic
   Bézier signed area (`tests/test_path_area.py`, strict xfails); a repeated
   glyph nested as a hole, "11" (`test_repeated_glyph_splits_into_two_components`,
   strict xfail); the mesher panic on a sphere minus a box in a rotated frame.
2. **Multi-digit dice labels — the MVP blocker:** the boolean between parallel
   extrusions with curved walls (S-EX-EX for glyph walls), including "plane
   parallel to extrusion direction" for quad/cubic profiles (S-PL-EXP). Done
   when the strict xfails `test_d12_oblique_engraves`, `test_d100_regular_engraves`
   and `test_union_of_the_glyph_tools_of_a_two_digit_label` flip (state 2).
3. **Mesh quality for printing:** caps mesh with minimum angles near 0°
   (state 2). Try `Mesh.refine`; agree a threshold and pin it in a test; decide
   whether a real d4 (three numbers per face) is in scope.
4. **Coincident unions in a rotated or mirrored frame** (state 1d, bugs 2–3;
   `backlog.md`), next to the dice path; with jef's approval, make the transform
   test's oracle stop swallowing panics and give `test_boolean_errors` a new
   failing input.
5. **A non-manifold-edge policy:** the 8 pinched-cylinder and touching-wedge
   xfails (state 1c).
6. **Tangency and degeneracy:** tangent-to-seam, cone apex and tangent-ellipse
   xfails, and the two extreme-scale xfails (state 1c).
7. **Extrusion × quadric** (sphere, cone, cylinder): a named error today
   (state 3).
8. **Surface breadth:** the general `Revolution` surface, then the constrained
   NURBS fallback (also ellipsoid, elliptic cone, STEP import) (state 4).
9. **STEP beyond the first slice:** a manual CAD-kernel read (jef, on the host;
   any time), then the Tier 3 surfaces and `Mesh` export (state 4).
10. **Documentation:** README quickstart (with LICENSE and DEVELOPMENT,
    `backlog.md`), `.pyi` stubs, rustdoc, Sphinx / ReadTheDocs (state 4).


## Open work

### Dice MVP

- **Partial — single-glyph dice work; multi-digit labels do not** (state 2).
  d4, d6, d8, d10 and d12 regular engrave into closed, consistently oriented
  single solids with the expected volume, on regular and sheared blanks, at the
  auto-fit and a small explicit size, in any order
  (`tests/test_dice_standard_set.py`). Multi-digit labels fail on 3 of 6
  die/blank pairs at auto size and 5 of 6 at the small size, for two separate
  reasons: no boolean between parallel curved extrusions (order item 2), and a
  repeated glyph nested as a hole (order item 1).
- **Open — mesh quality** (state 2). Every die's caps mesh closed and manifold,
  but the smallest triangle angle is 0.000–0.021° (default mesh) and 0.15–1.6°
  (`mesh(delaunay=True)`). `Mesh.refine` not yet tried; no threshold agreed.
- **Open decision — a real d4** carries three numbers per face; the probe used
  one (state 2).
- The earlier claim that multi-island engraving is sensitive to the order of
  the cuts is not reproduced: success depends on the glyph pairs in a label,
  not the order (state 2).

### Kernel bugs found by the evaluation

All in `backlog.md` with a minimal case: cubic Bézier signed area (state 5);
"11" nesting (state 2); a mesher panic, unions of mirrored primitives, and
coincident unions in a rotated frame (state 1d); the transform test's oracle
swallowing panics and `test_boolean_errors` without a failing input (state 1d).

### Booleans: surface–surface intersections (track 4)

- **Open — extrusion × cylinder / cone / sphere:** "boolean: unsupported surface
  pair" for curved glyph walls and elliptical walls alike (state 3;
  `notes/probes-2026-12/ssi_probe.py`,
  `test_ellipse_pairs::test_unsupported_pair_is_a_clear_error`).
- **Partial — extrusion × extrusion (non-planar):** parallel elliptical walls work
  (`test_ellipse_pairs`, 3 scales); curved glyph walls do not — the dice
  blocker (state 2, 3).
- **Partial — curved × curved (numeric):** everyday positions pass at three
  scales; open are a section tangent to a sphere's seam and a tool through or
  near a cone apex (state 1c, 3).
- **Open — non-manifold-edge policy:** internally tangent cylinders (pinched
  cap) and sweep wedges touching along the axis (state 1c).
- **Partial — degeneracy coverage:** many tangent / pole / seam cases pass; 20
  of the 22 original xfails are this family, plus truncated Steinmetz at 1e-6
  and a cap loop at scale 1000 (state 1c, 3).
- **Partial — torus / revolution pairs:** coaxial revolved pairs and planes ⟂ or ∋
  the axis work; a tilted plane against a torus is a named error; a cone
  meridian through a torus profile vertex is an xfail; non-coaxial pairs not
  established (state 3, 4).

### Surfaces (track 5)

- **Open — general `Revolution` surface** for Bézier / elliptical profiles
  (named errors today) (state 4).
- **Open, not started — constrained rational NURBS fallback** (the only mention
  in `src/` is a comment); it would also give ellipsoids, elliptic cones and
  horn/spindle tori (named errors today) (state 4).
- **Open decision** (kept from before): priority between the NURBS fallback and
  narrower analytic surfaces (state 4).

### STEP (track 6)

- **Open — a documented manual CAD-kernel read.** No CAD kernel is in the
  container; needs jef on the host (state 4).
- **Open — Tier 3 surfaces, `Mesh` export.** **Deferred — STEP import**, behind
  the NURBS fallback (`backlog.md`) (state 4).

### Documentation (track 7)

- **Open — everything** (state 4): rustdoc (658 `missing_docs` warnings, no
  lint), `.pyi` stubs, Sphinx and ReadTheDocs, a README quickstart (with
  LICENSE and DEVELOPMENT, `backlog.md`). Open decision (kept): republish the
  spec through Sphinx or only link it. Schedule after the API settles; keep doc
  comments and stubs incremental before then.


## Completed

Found done by the evaluation (2026-12-13), with evidence:

- **Plane–plane, plane–extrusion (line, quad, cubic, arc), plane–cylinder /
  cone / sphere** — at three scales, no xfails (state 3).
- **Plane–cone parabola / hyperbola** — numeric SSI;
  `test_plane_curved[cone-parallel-hyperbola]` at 1, 1e-3, 1e3 (state 3).
- **Coincident curved faces** — identical and coaxial quadrics, stacked
  cylinders, partial overlap of curved coplanar outlines; spec
  `boolean-ops.md` §7.6; `test_coincident`, `test_coincident_partial` (state 1a,
  3). Pinched results stay open (non-manifold policy).
- **Torus, `js.revolve` of lines and arcs** — `test_revolve` at 1e-6..1e6
  (state 4).
- **Non-uniform scale of cylinders and extrusions** — `test_non_uniform_scale`;
  spheres, cones and oblique maps are named errors (state 4).
- **STEP export (AP242)** — `tests/test_step_export.py`, 118 tests, a 32-part
  corpus at three scales; numeric curves a named error (state 4).
- **Single-glyph polytope dice** — `tests/test_dice_standard_set.py` (state 2).
- **Transform of a boolean or select result** — partial: mapping a result works
  (`test_boolean_transform`); building in a rotated or mirrored frame has the
  bugs above (state 1d, 6).

Earlier (not re-evaluated; their tests pass in the baseline):

- Scale-robust booleans (2026-11-24, branch `scale-robust-booleans`) — fixed the
  uv units bug behind the unit-scale d8 failures; relative tolerances on the
  planar/extrusion path (`tolerance::MIN_SCALE`, no more `.max(1.0)` floors
  there); bbox-connected group partitioning in `boolean()`; boolean errors that
  name the operation, group, operand extents and open-edge location;
  shape-aware auto text size and `EngravingWarning`; scale suite
  `tests/test_scale_robust.py` (1e-6..1e4), `tests/test_unit_scale_d8.py`,
  `tests/test_dice_fit.py`, `tests/test_boolean_errors.py`;
  `notes/tolerance-audit.md`.
- MeshViewer camera and lighting QOL (2026-11-01) — orbit elevation camera,
  projected-bounds fit, per-widget camera trait/get_camera, camera-relative
  lighting, and `examples/mesh-viewer-camera.py`.
- Per-face color through b-rep, mesh, and viewers (2026-11-01) — opaque
  `Color` API, node-entry color metadata, boolean/coincident propagation,
  `Mesh.face_colors`, viewer v3 colors; `tests/test_color.py`.
- `Node`/`Path2D` diagnostics (2026-11-01) — `repr` expressions, Unicode tree
  `str`, transform-command AST storage, `ryu` floats; `tests/test_node_debug.py`.
- `mesh-dcel-plan.md` — internal half-edge mesh plus b-rep `EdgeClass`.
- `viewer-plan.md` — WebGL-primary mesh viewer with canvas fallback.
- `mesh-triangulation-slivers.md` — shading and planar cap-sliver cleanup.
  Superseded in part: slivers remain on every die's caps (state 2, 4).
