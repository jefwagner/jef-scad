> **Historical.** A log of jefscad2's runs, 2026-10-18 to 2026-11-26, kept as written; the "Run" header below is the first run's. Current status: the Project summary in `AGENTS.md` and `changelog.md`; open work: `notes/remaining-work.md`.

# Run status

- **Run:** unsupervised, 2026-10-18, branch `agent/run-2026-10-18`
- **Goal:** `goal.md` (approved), spend cap $24.00, freeze at $18, stop at $22/$24
- **Starting commit:** `5b6960f` (start of work)
- **Spend baseline:** $0.0130 before M0

## Milestones

| Milestone | State | Commit | Spend | Tests | Notes |
|---|---|---|---|---|---|
| Preflight | done | `5b6960f` | $0.0130 | — | devcontainer, tools, font, branch confirmed |
| M0 skeleton | done | `cf67226` | $0.0290 | cargo 1/1, pytest 1/1 | `cargo check/clippy/fmt` clean; `maturin develop` + import works |
| M1 walking skeleton | done | `13d1668` | $0.1185 | cargo 40/40, pytest 15/15 | cube/prism/annulus volumes, STL/OBJ round-trip |
| M2 planar boolean | done | `be2670a` | $0.2714 | cargo 46/46, pytest 21/21 | cube−box (axis-aligned and 30° rotated) volume 7875, watertight; containment probes |
| M3 ruled/font/dice — **Tier 1** | done | `a11e006` | $0.3558 | cargo 50/50, pytest 38/38 | A/O/B/H × flush/poke watertight, volumes within 1%; dice STL |
| M4 viewers | done (present) | `dfa5f0f` | $0.3889 | cargo 50/50, pytest 45/45 | offline SVG/canvas widgets construct; JS parses; manual browser checklist not run |
| M5 curved — Tier 2 | partial | current | $4.3113 | cargo 52/52 (2 ignored), pytest 49/49 | sphere native (icosahedron subdiv), cylinder/cone approximated via 64-gon; curved geom/raycast/PIS added but curved CSG not yet; overlapping-cubes tests ignored |

## M0 details

- Single crate at repo root, lib `_jefscad`, `cdylib`+`rlib`, `pyo3` optional
  behind the `extension-module` feature.
- `pyproject.toml`: maturin backend, `python-source = "python"`,
  `module-name = "jefscad._jefscad"`, `features = ["extension-module"]`.
- `python/jefscad/__init__.py` re-exports the extension; `tests/test_smoke.py`
  is the first acceptance test.
- Commands run: `cargo fmt --check`, `cargo clippy --all-targets`,
  `cargo test` (1 passed), `uv run maturin develop --features extension-module`,
  `uv run pytest -v` (1 passed), `python -c "import jefscad"`.

## M1 details

- Modules: `linalg`, `tolerance`, `predicates`, `geom`, `path`, `brep`,
  `compiler`, `mesher`, `export`, `py`.
- B-rep topology with side-tables, `validate()`, persistent `PathData` builder,
  extrusion topology (caps + one ruled face per profile segment), edge-sample
  reuse for watertight meshing, ear clipping with hole bridging, ruled strip
  triangulation, STL binary/ASCII + OBJ writers and readers (with import weld).
- Python: `Path2D`, `Node` (translate/rotate/scale/mesh/export/num_solids),
  `Mesh`, `cuboid`, `extrude`, `read_stl`, `read_obj`.
- Acceptance: cube 8000, prism 500, annulus 420; STL/OBJ round-trip; exact
  `Path2D` value-semantics test from `acceptance.md`.
- Decision: arc profile segments in extrusions are `Unsupported` in Tier 1
  because the mirrored bottom-cap pcurve needs a parameter-reversing arc
  representation. Lines/quadratics/cubics are supported. Recorded in
  `notes/design-decisions.md`.
- Decision: transform of a boolean/select node is `Unsupported` before M2; the
  Tier 1 acceptance transforms wrap primitives.
- Clippy reports 8 warnings (style), no errors; `cargo fmt --check` clean.

## M2 details

- `pip2d` (even-odd, fixed ray sequence, half-open crossing rule),
  `predicates`, plane–plane SSI, edge–face splitting, per-face uv DCEL with
  cycle enumeration and hole assignment, per-candidate PIS classification,
  shell reassembly, and planar divergence-theorem volume.
- Planar ruled surfaces (extrusion of a line segment, as produced for cuboid
  sides) are treated as planes for SSI; pcurves stay in the face's natural uv.
- Python: `difference`, `union`, `intersection`, `Node.contains`.
- Acceptance: cube − box and cube − rotated box both watertight, volume 7875,
  one solid; containment probes; STL round-trip.
- **Deferred:** union/intersection of overlapping coplanar-faced boxes needs
  Phase 4.5 coincident-face resolution; the M2 tests cover difference and the
  disjoint cases only. This is required again for M3's flush glyph and M5.
- `validate_set` checks only entities reachable from a result set, because the
  working context retains the operands (abandoned structs).

## M3 details

- Plane–extrusion SSI: the intersection curve is the affine image of the
  profile segment; intervals are clipped to both face domains and the profile
  segment is subdivided and reparameterized on [0,1] so pcurve and edge share a
  t-domain. Ruled-face pcurves use `(profile parameter, height)`; the plane
  pcurve is the affine image in plane uv.
- Coincident planar faces (Phase 4.5, difference only): aligned difference
  removes the B cap and the A cells on the shared patch; the flush glyph reuses
  the existing top edges of the ruled walls (no duplicate sliver).
- Font: ttf-parser outline → `PathData`, em normalization, nesting-based
  winding normalization, scale-to-fit and centering.
- `examples/dice.py` with `--poke-through`, explicit mesh deflection, volume
  report. Both flush and poke produce identical watertight volumes.
- Full suite: cargo 50, pytest 38.

**Tier 1 is met** (M0–M3 acceptance green).

## M4 details

- `python/jefscad/viewers.py`: `Path2DViewer` builds inline SVG from the
  `Path2D.to_payload()` segment list; `MeshViewer` paints triangles on a 2D
  canvas with painter sorting, orbit (drag), zoom (wheel), reset (double-click)
  and a wireframe toggle. Both are offline anywidgets; no CDN/fetch.
- Automated: payload contours/vertices/triangles match the kernel objects,
  payloads are JSON-serializable, `node --check` accepts both ES modules,
  `marimo.ui.anywidget(MeshViewer(...))` constructs.
- **Manual checklist passed** in marimo on 2026-10-18 (human review by jef):
  `Path2DViewer` shows the `A` with a visible hole; `MeshViewer` shows the
  engraved die; margin/depth edits re-ran only downstream cells and updated both
  widgets. Tier 1.5 is now **accepted** (human sign-off).

### Known viewer issues (non-blocking, recorded for a follow-up)

1. **MeshViewer depth order:** painter sorting by per-triangle average depth
   puts a few faces/lines in the wrong order for some camera angles. Fix plan:
   backface-cull front/back by projected winding, then sort by centroid; only
   stroke edges as part of the same painter pass so closer fills cover them.
2. **MeshViewer wireframe:** strokes every triangle edge, so triangulation
   diagonals (e.g. inside the `A`/`W` glyph and on flat faces) are visible. Fix
   plan: draw only feature edges — edges whose two adjacent face normals differ
   by more than a threshold (hard corners) plus open/boundary edges.

## New run: 2026-10-19
- **Run:** unsupervised, 2026-10-19, branch `agent/run-2026-10-19`
- **Goal:** continue to Tier 2 (M5) and optionally Tier 3 (M6); spend cap $6.00, freeze at $4.50, stop at $5.50/$6.00
- **Starting commit:** `d058222` (main after merging `agent/run-2026-10-18`)
- **Spend baseline:** $0.0047 before M5
- **Previous tier accepted:** Tier 1.5 (M4 viewers manual sign-off)

## Milestones

| Milestone | State | Commit | Spend | Tests | Notes |
|---|---|---|---|---|---|
| Preflight | done | `d058222` | $0.0047 | — | devcontainer, tools, font, branch confirmed |
| M0 skeleton | done | `cf67226` | $0.0290 | cargo 1/1, pytest 1/1 | |
| M1 walking skeleton | done | `13d1668` | $0.1185 | cargo 40/40, pytest 15/15 | |
| M2 planar boolean | done | `be2670a` | $0.2714 | cargo 46/46, pytest 21/21 | |
| M3 ruled/font/dice — **Tier 1** | done | `a11e006` | $0.3558 | cargo 50/50, pytest 38/38 | |
| M4 viewers | done | `dfa5f0f` | $0.3889 | cargo 50/50, pytest 45/45 | Tier 1.5 accepted |
| M5 | todo | | | | |
| M6 | todo | | | | |

## M5 details (partial – current state)

### Added
- `geom.rs`: `Cylinder`, `Cone`, `Sphere` structs with `domain`, `eval`, `du`, `dv`, `normal`.
- `raycast.rs`: ray intersection for cylinder, cone, sphere.
- `pis.rs`: `project_uv` and `distance_to_face_surface` for curved surfaces.
- `compiler.rs`: `build_pyramid` (validated, works); `build_sphere` (subdivided icosahedron, 1280 faces at r=5, volume error 0.86%).
- `py.rs`: `Primitive::Sphere`, `sphere(radius)` pyfunction.
- `python/jefscad/__init__.py`: `sphere` export.
- `tests/test_curved.py`: 4 passing tests:
  - `test_cylinder_volume` (64-gon extrusion, within 1%)
  - `test_cone_volume` (64-gon pyramid, within 1%)
  - `test_cylinder_union_cube_intersection` (planar boolean, within 1%)
  - `test_sphere_volume` (icosahedron approx, within 1%)

### Known gaps (M5 not yet complete)
- Native `Cylinder`/`Cone` builders are NOT exposed in Python (only planar approximations).
- Curved surface meshing: `Cylinder`/`Cone`/`Sphere` faces fall through to planar
  triangulation in uv; this works for the icosahedron because faces are planar
  triangles, but a native curved lateral face would need uv-grid subdivision.
- Curved CSG: SSI, splitting, and classification for curved surfaces are stubbed
  (`_ => None` in `boolean.rs` and `project_to_surface`). Booleans on curved
  solids are unsupported.
- Overlapping-cube union/intersection: `union_overlapping_cubes` and
  `difference_overlapping_cubes` are `#[ignore]` because general SSI that touches
  a face boundary is not yet handled by the boolean pipeline.
- Selection operators (`select_contains`, `select_largest`, etc.) not implemented.
- Multi-solid reassembly: partially works for planar cases; not tested for curved.

### Commands
```bash
cargo fmt --check      # clean
cargo clippy           # 3 warnings (Arc2 unused, grid_resolution dead code)
cargo test             # 52 passed, 0 failed, 2 ignored
maturin develop --features extension-module
pytest -v              # 49 passed
```

## M5 (continued run, 2026-10-19) — ledger and outcome

Restart commit `aefc79b`, restart spend $4.39, revised cap $11.00.

### Acceptance ledger (`tests/test_tier2.py`)

| Case | State |
|---|---|
| sphere r=5 volume 523.60 ±1% | green (icosahedron, 0.86% error) |
| cylinder r=3 h=10 volume 282.74 ±1% | green (64-gon) |
| cone r=3 h=10 volume 94.25 ±1% | green (64-gon) |
| cube 20³ − cylinder r=3 through the top face (coincident cap) | green |
| cube 20³ − cylinder interior | green |
| cylinder r=5 h=20 (z 0..20) − block z 9..11 → two solids, 450π ±1% | green |
| selection: contains / largest / closest_to / disjoint-empty | green |
| union of overlapping cubes 1500 ±0.1% | **xfail (M5.c gap)** |
| intersection of overlapping cubes 500 ±0.1% | **xfail (M5.c gap)** |

Note the spec's cylinder case assumes a cylinder centred on z=0; this kernel's
extrusion puts the base at z=0, so the cutting block is translated to z=10.
The oracle (two solids, 450π) is unchanged.

### Added this leg

- `tests/test_tier2.py` — the M5 acceptance ledger above.
- Selection operators: `select_largest`, `select_closest_to`, `select_contains`
  (Rust + Python bindings).
- `mesher`: sample only edges used by the selected faces (tight mesh bboxes).
- Clean `cargo fmt --check` and zero `cargo clippy` warnings (crate-level allow
  for four style lints that are deliberate: NaN-safe `!(x > 0.0)` guards and
  topology builders with many parameters).

### Counts at the end of this leg

- `cargo test`: 52 passed, 0 failed, 2 ignored (the two overlapping-cube tests).
- `pytest`: 57 passed, 2 xfailed.
- Tier: **1.5 accepted, M5 partial** (M5.a and M5.b green; M5.c blocked).

## Run 3 (2026-10-19, third leg) — M5.c via §7.3 coplanar groups

- Approved goal: `goal.md` (cap $10.00, freeze $8.50, stop $9.25, summary at $7.50).
- Starting commit `e9055d3`; starting spend **$4.6925**.
- Baseline: `cargo test` 52 passed / 2 ignored; `pytest` 57 passed / 2 xfailed;
  fmt clean; clippy warning-free.
- Correction to the approved goal: the budget line said `--cap 8` while the cap
  is $10.00; fixed to `--cap 10` (outright error, noted here per the rules).

### Run 3 outcome (M5.c)

- **Step 1 (2D core): done and committed** (`5252159`). `src/coplanar.rs` does
  union / intersection / difference / symmetric difference of footprints in one
  plane's uv, with six tests: the §7.3 reference checks, contained
  (flush-style), identical, disjoint, and contact-only.
- **Step 2 (3D wiring): blocked**, reverted. The merged regions are correct and
  the coincident-cap difference validates (cube − box = 7640, watertight), but
  mapping region segments back to b-rep edges fails on vertex/edge identity
  between the two operands. Recorded in `notes/design-decisions.md`.
- Suite after the revert: `cargo test` 58 passed / 2 ignored, `pytest` 57 passed
  / 2 xfailed, clippy clean.
- Tier unchanged: **1.5 accepted, M5 partial.**

## Run 4 (2026-10-19, fourth leg) — M5.c via the §7.4 identity table

- Approved goal: `goal.md` (cap $9.50, freeze $8.00, stop $8.75, summary $7.00).
- Starting commit: the commit that lands this record; starting spend **$4.9056**.
- Baseline: `cargo test` 58 passed / 2 ignored; `pytest` 57 passed / 2 xfailed;
  fmt clean; clippy warning-free.
- Design settled in `spec/boolean-ops.md` §7.4 (patch identity): identity is
  planned up front in a table; no post-hoc weld; provenance not pcurves.
- Correction to the approved goal: the approval block still said "Proposed"
  after signature; changed to "Spend cap".

### Run 4 outcome (M5.c)

- `src/patch.rs` (§7.4 identity table) + `coplanar` crossings + the group pass
  wired into `boolean.rs`. Overlapping cubes: union 1500, intersection 500,
  difference 500 — exact, watertight, manifold.
- Zero `#[ignore]`d tests; one `xfail` remains: kissing-cube *union* (abutting
  coplanar neighbours that share only an edge — recorded in
  `notes/design-decisions.md`).
- `cargo test` 64 passed, 0 failed, 0 ignored. `pytest` 61 passed, 1 xfailed.
  fmt clean; clippy warning-free.
- Tier: **2 per `spec/acceptance.md` §8** (all M5.a–M5.c acceptance green). The
  kissing-union case was added by this run's goal and is *not* met; it is
  reported as an open gap, not as a Tier 2 requirement.

## Run 5 (2026-10-19, fifth leg) — contact and loop topology

- Approved goal: `goal.md` (cap $11.00 total, freeze $9.50, stop $10.25,
  summary $8.50). Baseline spend **$5.1283**.
- Baseline: `cargo test` 64 passed / 0 ignored; `pytest` 62 passed / 1 xfailed.
- Spec settled in pair mode: §7.5 now states the predicate by the dimension of
  `A ∩ B` (3 → boolean, 2 → §7.1, ≤ 1 → separate solids) and realises the ≤ 1
  case with two local rules (no split from a boundary-located cut; strict
  `Inside` only), including the self-contact/no-unification note.

### Run 5 outcome (contact and loop topology)

- Acceptance page: contact cases by dimension and the nested-region case added.
- Nested regions: `emit_patch_face` now emits every face and attaches holes to
  the innermost containing outer; cube − square annulus (three loops, depth
  0/1/2) gives 7904, one solid, watertight.
- Abutting coplanar neighbours merge only when the operands share a positive-area
  patch, so kissing-face union is **one** solid of 2000 and the `xfail` is gone.
- Curve/point contact: union is two solids of 2000 total, intersection empty,
  difference 1000 unchanged; no cross-solid vertex or edge sharing.
- `cargo test` 64 passed, 0 ignored. `pytest` 66 passed, **0 xfailed**.
  fmt clean, clippy warning-free.
- Tier 2 retained; contact and loop-topology gaps closed.
- **Tier status note (2026-10-19, after this run):** Tier 2 was reached on
  *faceted* curved primitives. Those are being replaced by exact
  `Surface::{Cylinder, Cone, Sphere}` faces, so the curved acceptance cases are
  expected to go `Unsupported` until curved SSI lands. Runs during that
  transition report Tier 1.5 with "Tier 2 re-earned on exact surfaces: pending".

## Run 6 (2026-10-19, sixth leg) — exact surfaces

- Approved goal: `goal.md` (cap $11.00 total, freeze $9.50, stop $10.25,
  summary $8.50). Baseline spend **$5.3409**.
- Step 1 (convention) done: linear dimensions run `0 -> L`, circular dimensions
  are centred on the axis. `build_cuboid` now spans `(0,0,0)..(dx,dy,dz)`; the
  affected Rust and Python tests, probes, glyph placement and `examples/dice.py`
  were re-baselined. `cargo test` 64 passed; `pytest` 66 passed; the dice still
  reports its expected volume and a watertight STL.
- Steps 2–4 (exact primitives, curved meshing, curved-surface tests) **not
  landed**. The session ran out of context while writing `build_cylinder_exact`;
  the half-written code was reverted to keep the tree green. Recorded finding
  for run 7: a hemisphere face's uv domain is a rectangle whose pole side
  collapses to a point (equator edge + degenerate pole edge), so the generic
  ear-clipping path degenerates on it — the §4.3 standard patch grid (step 0)
  must land **with** the sphere builder, not after it.

## Run 7 (2026-10-20, seventh leg) — exact curved primitives

- Approved goal: `goal.md` (cap $4.00 this session, freeze $3.25, stop $3.75,
  summary $3.00). Branch `agent/run-2026-10-19`, starting commit `d288bfd`.
  Session spend counter started fresh; baseline **$0.0019** (cumulative ≈$5.49).
- Baseline confirmed before changes: `cargo test` 64 passed / 0 ignored;
  `pytest` 66 passed / 0 xfailed; fmt clean; clippy warning-free.
- Step 1: `build_cylinder_exact` (4 faces / 6 edges) and `build_cone_exact`
  (3 faces / 4 edges) on `Surface::{Cylinder, Cone}`; Python `cylinder()` and
  `cone()` now call them. No 64-gon wrappers remain.
- Step 2: `mesh_face` dispatches curved faces to the §4.3 standard patch grid.
  Boundary rows are exactly the §3 edge samples; cone apex and sphere pole rows
  collapse to one vertex. Planar/extrusion meshes are unchanged.
- Step 3: `build_sphere_exact` (2 hemispheres sharing two equator half-arcs,
  degenerate pole edges used Forward+Reverse in the loop). Pole mesh tests count
  exactly one vertex at each pole.
- Step 4: tier-(a) PIS and raycast tests for cylinder/cone/sphere (inside,
  outside, on-boundary; hit, miss, tangent), builder topology/count tests, and
  curved `project_to_surface` round-trips. The cone ray test exposed and fixed a
  wrong ray-cone quadratic.
- Curved booleans return `Unsupported`; the seven §8 curved CSG/select cases are
  strict `xfail`s, not deleted or weakened.
- Determinism fix: boolean pipeline maps switched to `BTreeMap`/`BTreeSet`
  after the cube-minus-box test showed hash-order-dependent non-watertightness.
- Final counts: `cargo test` **75 passed, 0 failed, 0 ignored**; `pytest`
  **60 passed, 7 xfailed**; fmt clean; clippy warning-free.
- Tier: **1.5**. "Tier 2 re-earned on exact surfaces: pending" — needs
  plane–curved SSI (conic curves) and curved-face splitting.

## Run 8 (2026-10-20) — plane-curved SSI, curved splitting, numeric SSI

- Approved goal: `goal.md` (proposed cap $6.00, freeze $5.00, stop $5.50,
  summary $4.50). Branch `agent/run-2026-10-20`, starting commit `55b3338`
  (goal approval commit on top of `94d30a6`).
- Baseline before changes: `cargo test` 75 passed / 0 ignored; `pytest`
  60 passed / 7 strict xfailed; fmt clean; clippy warning-free; session spend
  $0.2537 (cumulative ≈$5.68).

### Run 8 outcome (plane-curved SSI, curved splitting, numeric marcher)

- Analytic SSI added: exact `Curve3::Ssi` / `Ellipse3`, projected `Curve2::Ssi`
  pcurves, plane–cylinder ellipses, plane–sphere circles, and the plane–cone
  ellipse case. Parabola/hyperbola and partial curved-face sections remain
  `Unsupported`.
- Curved-face splitting works in the existing uv arrangement. Two arrangement
  assumptions were corrected: outer-cycle sign follows the face sense, and a
  two-edge cycle (two half-ellipse arcs between the same seam vertices) is a
  valid region.
- All seven former curved `xfail`s are ordinary passing tests: coincident top
  cap, interior cylinder, two-solid cut, union/intersection, and the three
  selection cases. **Tier 2 re-earned on exact surfaces.**
- `src/numeric.rs` adds the §6.1 curved–curved marcher with cached nodes,
  Newton correction, closed/tangent/stall handling, and projection-round-trip
  tests. Boolean wiring is still pending; the marcher is a Tier-3 enabler only.
- Final counts: `cargo test` **85 passed, 0 failed, 0 ignored**; `pytest`
  **67 passed, 0 xfailed**; fmt clean; clippy warning-free.
- Tier statement: **Tier 2 re-earned on exact surfaces.** Tier 3 is not claimed
  (torus/NURBS/M6 absent); numeric SSI is present but not wired into booleans.

## Run 9 (2026-10-20) — wiring numeric SSI into booleans

- Approved goal: `goal.md` (cap $4.00, summary $3.00, freeze $3.25, stop
  $3.75). Same branch `agent/run-2026-10-20`, starting commit `a97a456` (goal
  approval on top of `e8b7e4c`).
- Baseline: `cargo test` 85 passed / 0 ignored; `pytest` 67 passed / 0 xfailed;
  fmt clean; clippy warning-free; session spend $0.5237 (cumulative ≈$5.93).
- Target: numeric `Curve3`/`Curve2` pcurves, closed seed/section wiring, and a
  sphere–sphere lens boolean with volume `124.875π`; open numeric sections stay
  `Unsupported`.

### Run 9 outcome (numeric SSI wired)

- `Curve3::Numeric` / `Curve2::Numeric` are first-class b-rep curves/pcurves.
  `Profile2` keeps `Surface` copyable while pcurves carry numeric nodes.
- Closed curved-curved SSI is wired: deterministic uv-grid seeds, Newton
  correction, closed march, two numeric arcs between shared vertices, and
  projected pcurves on both faces.
- Sphere faces are now four half-`u` patches (10 edges) so the uv arrangement
  sees valid meridian-bounded cycles; pole self-loops are skipped only in the
  arrangement, not in the b-rep or mesher.
- Curved trimmed faces get centroid interior refinement; the sphere-sphere lens
  is watertight, manifold, one solid, volume 268.06 within 1%, and the Python
  acceptance test is green.
- Open/boundary-crossing numeric sections (including cylinder seam crossings)
  remain an explicit `Unsupported`; no polyline fallback exists.
- Final counts: `cargo test` **87 passed, 0 failed, 0 ignored**; `pytest`
  **68 passed, 0 xfailed**; fmt clean; clippy warning-free.
- Tier: **Tier 2 retained**; a closed curved-curved numeric boolean is present
  as a Tier-3 enabler. Tier 3 is not claimed (M6 absent).

## Run 10 (2026-10-20) — open and seam-crossing numeric SSI

- Approved goal: `goal.md` (cap $6.00, summary $4.50, freeze $5.00, stop
  $5.50). Same branch `agent/run-2026-10-20`, starting commit `15f2f9f`.
- Baseline: `cargo test` 87 passed / 0 ignored; `pytest` 68 passed / 0 xfailed;
  fmt clean; clippy warning-free; spend $0.9377 (cumulative ≈$6.34).

### Run 10 outcome (open/seam numeric SSI: blocked)

- Added seam-branch `NumericPcurve2::u_shift`, `march_segment` with corrected
  boundary termination, multi-seed discovery, and closed-loop clipping to a
  face pair.
- Existing closed numeric sphere–sphere case remains green.
- Open boundary-to-boundary numeric cuts are **not accepted**: the uv
  arrangement cycle walk treats the cut as a bridge, and the negative-cycle
  workaround duplicates coedge orientation. The boolean returns a clean
  `Unsupported` for open numeric segments. Steinmetz Case A/B are therefore not
  green.
- Final counts: `cargo test` **88 passed, 0 failed, 0 ignored**; `pytest`
  **68 passed, 0 xfailed**; fmt clean; clippy warning-free.
- Tier: **2 retained**. This run did not complete the declared Tier-3 enabler;
  report the open-cut arrangement blocker explicitly.

## Run 11 (2026-10-20) — explicit face-loop splitting for open numeric cuts

- Approved goal: `goal.md` (cap $6.00, summary $4.50, freeze $5.00, stop $5.50).
  Same branch `agent/run-2026-10-20`, starting commit `4110e1b`.
- Baseline: `cargo test` 88 passed / 0 ignored; `pytest` 68 passed / 0 xfailed;
  fmt clean; clippy warning-free; spend $1.3418 (cumulative ≈$6.70).

### Run 11 outcome (loop-split primitive only; acceptance blocked)

- Added and unit-tested `split_loop_with_cut`: one planar top face plus a
  boundary-to-boundary diagonal yields two contiguous loops, three coedges per
  loop, and two oppositely oriented coedges on the cut edge.
- Open numeric paths are still not wired into this primitive. The clipped
  segments must be grouped per face, the boundary endpoints split/reused, and
  the resulting loops fed through classification; that remains the blocker.
- Steinmetz Case A/B are not green; open numeric segments still return
  `Unsupported`.
- Final counts: `cargo test` **89 passed, 0 failed, 0 ignored**; `pytest`
  **68 passed, 0 xfailed**; fmt clean; clippy warning-free.
- Tier: **2 retained**. The Tier-3 enabler remains incomplete.

## Run 12 (2026-10-20) — node open numeric cut graphs (Steinmetz)

- Approved goal: `goal.md` (cap $6.00, summary $4.50, freeze $5.00, stop $5.50).
  Same branch `agent/run-2026-10-20`, starting commit `58d88c2`.
- Baseline: `cargo test` 89 passed / 0 ignored; `pytest` 68 passed / 0 xfailed;
  fmt clean; clippy warning-free; spend $1.4460 (cumulative ≈$6.75).

### Run 12 outcome (crossing noding attempt blocked)

- Attempted pairwise numeric-polyline intersection noding, canonical correction
  and open-cut wiring. The experiment was reverted: crossing points clustered
  without becoming one vertex, leaving duplicate/zero-length numeric edges and
  missing cap faces.
- Existing suite remains green: `cargo test` 89 passed / 0 ignored, `pytest`
  68 passed / 0 xfailed; fmt/clippy clean.
- Steinmetz cases still not green; open numeric sections remain `Unsupported`.
- Tier: **2 retained**. The next attempt needs a proper planar graph builder
  with canonical crossing vertices, not approximate pairwise nearest points.

## Run 13 (2026-10-20) — canonical uv cut graph (Steinmetz)

- Approved goal: `goal.md` (cap $6.00, summary $4.50, freeze $5.00, stop $5.50).
  Same branch `agent/run-2026-10-20`, starting commit `bb47adc`.
- Baseline: `cargo test` 89 passed / 0 ignored; `pytest` 68 passed / 0 xfailed;
  fmt clean; clippy warning-free; spend $1.5653 (cumulative ≈$6.76).

### Run 13 outcome (uv noding gate only; numeric wiring blocked)

- Added `uv_intersection` / `node_uv_segments` and the two-crossing-chords gate
  test: one canonical crossing, 8 noded edges, four interior regions by Euler
  count, no zero-length pieces.
- Numeric open cuts are still gated. Mapping numeric cut edges to these uv
  segments and propagating canonical vertices back to the 3D numeric sub-edges
  is the remaining wiring.
- Counts: `cargo test` 90 passed / 0 ignored; `pytest` 68 passed / 0 xfailed;
  fmt/clippy clean.
- Tier: **2 retained**; Steinmetz cases still not green.

## Run 14 (2026-10-20) — uv crossing ids to numeric cut edges (Steinmetz)

- Approved goal: `goal.md` (cap $6.00, summary $4.50, freeze $5.00, stop $5.50).
  Same branch `agent/run-2026-10-20`, starting commit `df017dd`.
- Baseline: `cargo test` 90 passed / 0 ignored; `pytest` 68 passed / 0 xfailed;
  fmt clean; clippy warning-free; spend $1.6606.

### Run 14 outcome (uv bridge attempted; regions still open)

- Tried the uv-to-numeric crossing bridge and re-enabled open cuts. Canonical
  crossing points were shared, but the result still had unmatched cap-rim edges
  with one coedge, so the noded graph is not being closed into regions.
- Reverted the experiment; existing suite green: `cargo test` 90 passed / 0
  ignored, `pytest` 68 passed / 0 xfailed; fmt/clippy clean.
- Tier: **2 retained**. Next attempt must focus on region extraction/candidate
  closure, not noding.

## Run 15 (2026-10-20) — resilient numeric face-splitting (extended run)

- Approved goal: `goal.md` (cap $12.00, summary $8.00, freeze $10.00, stop
  $11.00). Same branch `agent/run-2026-10-20`, starting commit `6771702`.
- Baseline: `cargo test` 90 passed / 0 ignored; `pytest` 68 passed / 0 xfailed;
  fmt/clippy clean; spend $1.7617 (cumulative ≈$6.76).
- Invariants apply to committed results; transient graph/DCEL state may be
  invalid but must not enter a SolidSet or be passed to validation/PIS/meshing.

### Run 15 outcome (R1 landed; face splitting blocked)

- Canonical march spacing and tighter eval correction; step-count independence
  and memoryless-eval tests added.
- Counts: `cargo test` 92 passed / 0 ignored; `pytest` 68 passed / 0 xfailed;
  fmt/clippy clean.
- Open numeric face splitting/Steinmetz still not green. Tier 2 retained.

## Run 16 (2026-11-01) — node debug/pretty diagnostics

- Approved goal: `goal.md` (cap $5.00, summary $4.00, freeze $4.25, stop
  $4.75). New branch `agent/run-2026-11-01-node-debug`, starting commit
  `d062141`.
- Baseline: `cargo test` 177 passed / 2 ignored; `pytest` 126 passed;
  fmt/clippy clean; spend $0.0506.
- Scope: `Node.__repr__`/`__str__` and `Path2D.__repr__`/`__str__`; store
  transforms as AST commands and build `Mat4` only at compile time; use `ryu`
  for floats and Unicode box-drawing tree connectors.

### Run 16 outcome (Node/Path2D diagnostics landed)

- Transform AST refactor: commands stored in `NodeData::Transform`; `Mat4` only
  at the compile boundary. Commit `462000f`.
- `Node.__repr__`/`__str__` and `Path2D.__repr__`/`__str__` implemented with
  `ryu` floats and Unicode tree connectors. Commits `462000f`, `a767088`.
- Counts: `cargo test` 177 passed / 2 ignored; `cargo test --features
  extension-module --lib` 184 passed / 2 ignored; `pytest` 143 passed.
- fmt clean; clippy clean on the default target set. Extension-feature clippy
  retains only pre-existing PyO3 warnings.
- Spend at last check: **$0.1362** of the $5.00 cap. Tier 2 retained.

## Run 17 (2026-11-01) — per-face color through b-rep, mesh, and viewers

- Approved goal: `goal.md` (cap $8.00, summary $6.50, freeze $7.00, stop
  $7.50). New branch `agent/run-2026-11-01-colors`, starting commit `ceb304b`.
- Baseline: `cargo test` 177 passed / 2 ignored; `cargo test --features
  extension-module --lib` 184 passed / 2 ignored; `pytest` 143 passed;
  fmt/clippy clean; spend $0.2403.
- Scope: opaque accessor-only `Color`, node-entry color metadata, per-face
  propagation through booleans, `Node.color`, `Mesh.face_colors`, viewer payload
  colors, Unicode color line in `str`, strict left-operand coincidence rule.

### Run 17 outcome (per-face color landed)

- Opaque `Color` API (sRGB/OKLab/OKLCh; accessor-only), node-entry color
  metadata, `Face.color`, `MeshFace.color`, `Mesh.face_colors`, and viewer
  payload v3 colors are implemented.
- Strict left-operand coincidence rule; boolean/select node colors override
  result faces; default blue preserved.
- Counts: `cargo test` 184 passed / 2 ignored; `cargo test --features
  extension-module --lib` 191 passed / 2 ignored; `pytest` 157 passed.
- fmt clean; clippy clean on the default target set. Extension-feature clippy
  retains only the pre-existing `wrong_self_convention` warning.
- Spend at last check: **$0.3886** of the $8.00 cap. Tier 2 retained.

## Run 18 (2026-11-01) — MeshViewer camera and lighting QOL

- Approved goal: `goal.md` (cap $8.00, summary $6.50, freeze $7.00, stop
  $7.50). New branch `agent/run-2026-11-01-viewer-qol`, starting commit
  `bec8b1c`.
- Baseline: `cargo test` 184 passed / 2 ignored; `cargo test --features
  extension-module --lib` 191 passed / 2 ignored; `pytest` 157 passed;
  fmt/clippy clean; spend $0.4663.
- Scope: replace the current x-rotation camera with standard orbit elevation,
  true isometric default, projected-bounds fit, per-widget synced camera trait,
  get_camera(), camera/world lighting, and a new camera example notebook.

### Run 18 outcome (MeshViewer camera QOL landed)

- Replaced the camera math with a standard orbit/elevation controller shared by
  WebGL and canvas. True isometric default, top/bottom views reachable at
  `pitch=±π/2`, unbounded yaw, zoom `[0.1, 10]`.
- Added projected-bounds fit, Fit button, double-click reset, per-widget
  `camera` trait, `get_camera()`, and camera/world lighting.
- Added `examples/mesh-viewer-camera.py` with `mo.state` save/restore and
  independent-camera demos.
- Counts: `cargo test` 184 passed / 2 ignored; `cargo test --features
  extension-module --lib` 191 passed / 2 ignored; `pytest` 162 passed.
- fmt/clippy clean on the default target set; extension clippy retains only the
  pre-existing warning. `marimo check` passes.
- Spend at last check: **$0.5394** of the $8.00 cap. Tier 2 retained.
- Manual browser checklist remains for jef.
- Manual-test follow-up on the same branch: inverted horizontal yaw drag and
  added `model.save_changes()` so camera trait updates reach Python/get_camera().
- Second manual-test follow-up: added a custom anywidget camera message + Python
  `on_msg` handler, and split the example `mo.state` declaration/readout into
  separate cells to avoid a state-definition/read cycle.

## Run 19 — scale-robust booleans (2026-11-24)

- Start: 2026-11-24T00:39:35+00:00, branch `scale-robust-booleans`, start commit
  `7c4ecc1`. Budget: 7 steps / 16 commits / 6 h (Pro plan; no spend tracking).
- Baseline: `cargo test` 184 passed / 2 ignored; `cargo test --features
  extension-module --lib` 191 passed / 2 ignored; `pytest` 163 passed; fmt and
  clippy clean.

### Run 19 outcome (scale-robust booleans landed)

- Root cause of the unit-scale d8 failures was **not** an epsilon: a units
  mismatch in `edge_face_intersections` (plane-frame uv tested against natural
  uv contours). Fixed with `project_to_surface`; all unit-scale cases pass.
- Also: relative planar-path tolerances (`tolerance::MIN_SCALE`), relative
  `dice` overcut, bbox-connected group partitioning in `boolean()`, boolean
  errors with operation/group/operand extents/open-edge location, shape-aware
  auto text size and `EngravingWarning`, unit-scale d8 acceptance test and
  notebook.
- Counts: `cargo test` 188 passed / 2 ignored; `cargo test --features
  extension-module --lib` 195 passed / 2 ignored; `pytest` 295 passed /
  5 xfailed (squares at 1e5; four flush-cap cases). fmt/clippy clean.
- Validated scale range (octahedron, squares and 8 labels): 1e-6 .. 1e4 (labels
  to 1e5). Known gaps: squares at 1e5, <=1e-7 (silent uncut result at 1e-8),
  flush tool caps on some rotated faces, compile caching, curved-SSI tolerances.
- Budget: 7 steps done, 9 commits of 16, ~1.3 h of 6 h wall-clock (Pro plan; no
  spend tracking). Report: `notes/unsupervised-2026-11-24-scale-robust-booleans.md`.

## Run 20 — compile cache and silent-failure hardening (2026-11-24)

- Start: 2026-11-24T23:26:23Z, branch `compile-cache`, start commit `ac1c9aa`.
  Budget: 6 steps / 12 commits / 4 h (Pro plan; no spend tracking).
- Baseline: `cargo test` 188 passed / 2 ignored; `pytest` 295 passed / 5 xfailed
  (+8 new equivalence tests in `tests/test_compile_cache.py`), wall time
  **3m28s**. fmt/clippy clean.
- Baseline timings (`examples/time-compile.py`; every call recompiles):

  | case | faces() | mesh() | num_solids() |
  |---|---|---|---|
  | cuboid | ~0 | ~0 | ~0 |
  | d8 + 8 squares | 0.47 s | 0.48 s | 0.48 s |
  | d8 + 8 labels | 2.86 s | 2.91 s | 2.87 s |

### Step log

- Step 1 (done): timing script + equivalence tests (pass before caching).
- Step 2 (done, `compile_node` memoized in `src/py.rs`): cache keyed by
  `(node id, bits of accumulated transform)`, `Arc<CompiledNode>`, FIFO cap 256
  entries, successes only (errors recompute and repeat the same message), no
  lock held while compiling. pytest 3m28s -> 1m19s; d8 + 8 labels repeat
  `faces()` 2.86 s -> 0.01 s, `num_solids()` 2.87 s -> 0.00 s.
- Step 3 (done): `PyMesh` now holds `Arc<CompiledNode>` instead of cloning the
  `Context` per `mesh()` call. Shared boolean children are compiled once via
  the cache (verified by cache hits across `faces()`/`mesh()`/`num_solids()`).
  d8 + 8 labels: first `faces()` 2.9 s (the one real compile), then `faces()`
  0.01 s, `mesh()` 0.05 s (pure meshing; default-parameter mesh is not cached
  because `Mesh` is mutable via `refine`), `num_solids()` 0.00 s. Full pytest
  1m19s (was 3m28s).
- Step 4 (done): `ensure_not_silent_noop` in `boolean_in_context`: a Difference
  whose subtrahend has a vertex strictly inside the minuend (`pis` verdict
  `Inside` only) must change the minuend's (faces, edges, solids) fingerprint,
  else `Degenerate("Difference had no effect ...")`. Intersection is NOT checked
  (the first version was, and wrongly rejected a legitimate cube ∩ shifted
  cube, which keeps A's face count; caught by an existing test).
  Root cause of the 1e-8 silent result was bigger than an epsilon: a 3e-9 wide
  extrusion could not even be meshed (ear clipping `1e-16` absolute uv area),
  so tools were junk. Fixes (attempts 1 and 2 of the stall rule): `ear_clip`
  area floor `1e-16 * min(1, extent²)`; `uv_area_eps` (1e-15 scaled by uv bbox
  area, 3 sites in the region/volume code); relative duplicate-point distance
  in `points_of`. Result: squares now work at 1e-7 (new passing test) and raise
  `open result` at 1e-8/1e-9 (tested) instead of silently returning 4/3 s³.
  No further numeric attempts at ≤1e-8 per the stall rule.
  Counts: cargo 192 / 2 ignored (199 with extension-module lib); pytest all
  green, 1m19s.
- Step 5 (done, first attempt): flush tool caps fixed. Cause (via the existing
  `JEF_DEBUG` trace): with overcut 0 the tool's end walls sit ~1e-17 off the die
  plane, so the plane-cut curve lay *along each wall's own boundary*. The
  duplicate coincident half-edge made the DCEL cycle walk the wall boundary
  repeatedly (192-point outer loop) and `sample_region` found no sample, so the
  wall was dropped and the result was open. Fix: `cut_runs_along_boundary`
  (`boolean.rs`) ignores a straight cut whose sample points (ends, quarters,
  mid) all lie on straight boundary edges of the face, decided in 3D. A first
  version used the uv `OnBoundary` verdict and broke squares at 1e-7: that test
  uses one isotropic tolerance for anisotropic natural uv (same root as the
  1e5 gap). `test_flush_tool_cap` now covers all 6 cube and 8 octahedron faces
  at s = 1, 10 (28 cases); the xfail is gone. Remaining xfail: squares at 1e5.
  Counts: cargo 192 / 2 ignored (199 lib), pytest all green, 1m20s.
- Step 6 (done): spec (`python-api.md` memoization, `boolean-ops.md` §11.1 guard
  and boundary-cut rules), notes (remaining-work, tolerance-audit,
  scale-sensitivity), run report `notes/unsupervised-2026-11-24-compile-cache.md`.
  Final: cargo 192 / 2 ignored (199 lib), pytest 337 passed / 1 xfailed, 1m20s.
  Budget: 6 of 6 steps, 7 commits of 12 (before the final docs commit), < 1 h of 4 h.

## Run 21 — anisotropic uv tolerances, curved scale sweep (2026-11-25)

- Start: 2026-11-25T00:18:59Z, branch `agent/anisotropic-uv`, start commit
  `20a105d`. Budget: 6 steps / 14 commits / 5 h (Pro plan; no spend tracking).
- Baseline: `cargo test` 192 passed / 2 ignored; pytest 337 passed / 1 xfailed
  (squares at 1e5); fmt/clippy clean.

### Step 1 — isotropic-uv sites (survey)

| Site | What it does | Isotropic? | Action |
|---|---|---|---|
| `pip2d::classify_sampled` | `eps`, `boundary_eps = max(eps, 1e-9*diag)`, parallel/collinear tests all from the uv bbox **diagonal** | yes — the root | normalize uv per axis inside (Step 2) |
| `brep::point_in_face` | calls `classify_sampled` | inherits | none |
| `brep::face_uv_scale` / `check_winding` | `1e-9 * bbox diagonal` winding eps | yes | per-axis (area-based) |
| `boolean.rs` ~12 callers of `point_in_face` / `classify_sampled` | inherit from above | inherits | none |
| `boolean.rs::uv_area_eps`, `points_of` dup distance | area / distance floors (added last run) | `uv_area_eps` is per-axis; `points_of` mixes u and v extents | make `points_of` per-axis |
| `mesher.rs` ~476 (`span`), 924/978 (`scale`, `1e-7`, `1e-11`) | uv-grid detection and pcurve / dedupe tolerance | partly | audit in Step 2 |
| `coplanar.rs::scale_of` | works in plane-frame (isotropic world) uv | no | leave |

- Pinned (Rust, `#[ignore]` until Step 2): `pip2d::tests::anisotropic_uv_very_short_v`
  (v extent 2e-9, u 1) and `..._very_long_v` (v extent 1e8) — fail as predicted
  (center classified OnBoundary; near-corner point misclassified). End-to-end
  targets already in `tests/test_scale_robust.py`: squares at 1e5 (xfail) and
  1e-8 / 1e-9 (`pytest.raises`).

### Step 2 — per-axis uv tolerance (done)

- `pip2d::classify_sampled` (the root; every `point_in_face`/classification in
  brep, boolean, raycast and mesher goes through it) now maps contours and
  query to the unit square by the contour bbox per axis (on the fly, no copy),
  so `eps`, `boundary_eps` and the parallel/collinear tests are dimensionless
  fractions of each axis' own extent. Even-odd parity is affine-invariant.
- `brep::check_winding`: eps is now `1e-9 * du * dv` (an area), via
  `face_uv_extent`. `mesher.rs`: horizontal/vertical grid-line detection and
  loop point dedupe/zero-area tests use per-axis tolerances. `boolean.rs`
  `points_of`: per-axis duplicate distance. `coplanar.rs` untouched (plane-frame
  world uv, isotropic). `mesher::validate_face_pcurves` unchanged (a gross
  consistency check using the larger axis scale).
- Ignored Rust tests un-ignored; both pass. The 1e5 squares xfail now XPASSes.
- Counts: cargo 195 / 2 ignored (202 lib); pytest all green, 1m33s (was 1m20s;
  d8 + 8 labels first compile 2.9 s -> 3.2 s, ~10% from the per-call mapping).

### Step 3 — planar scale range closed (done)

- Squares at 1e5 passed after Step 2. Squares failed at 1e-9..3e-8 for a second,
  independent reason: `raycast.rs` extrusion hit slack `h < -1e-9 || h >
  height + 1e-9` was absolute, i.e. half the height of a 2e-9-tall tool, so
  point-in-solid on tiny tools misclassified (non-monotonic: 1e-10 and 1e-7
  worked, 1e-8 did not). Now `1e-9 * height`.
- Validated range, octahedron with 8 squares: **1e-10 .. 1e10** (tested 13
  points); 8 glyph labels: **1e-8 .. 1e8** (tested 8 points; 1e-10 also passes
  with 4e-8 relative volume drift). No xfail remains in the Python suite.
- The "tiny scale raises" test from the previous run was replaced by passing
  tests (the error was a symptom). The no-op guard stays, with Rust unit tests.
- Counts: cargo 195 / 2 ignored; pytest all green (no xfails), 1m46s.

### Steps 4–5 — curved scale sweep and fixes (done)

- Step 4 (measure only, commit `8cdb9c2`): 6 curved cases x 7 scales; plane/
  cylinder analytic fully robust, numeric SSI (cyl/cyl, sphere/sphere) broken at
  both ends.
- Step 5 root causes (all units/absolute bugs; see the table in
  `notes/tolerance-audit.md`): dimensionless `|n_a x n_b|` compared with a
  length-scaled threshold (`numeric.rs`); length scale floored at 1 with a
  `1e-4` step floor; **plane pcurves given angular seam logic** in
  `NumericPcurve2::eval` and `numeric_u_shift` (2*pi error for models larger than
  ~4 units). Result: all curved cells pass from 1e-4 to 1e4, plus 0.1 and 4;
  four cells at 1e-6/1e6 stay xfail.
- Counts: cargo 195 / 2 ignored (202 lib); pytest all green incl. 66 curved
  cells (4 xfail), 2m19s total.
- Step 5 addendum: two more units bugs found by extending the sweep to 1e-6 and
  1e6: `geom.rs::roots_quadratic` (mixed-unit coefficient normalisation; broke
  plane/cylinder booleans at 1e6) and `find_numeric_seeds` (3D snap/dedupe from
  angular uv extents; broke Steinmetz at 1e-6). Only truncated Steinmetz at 1e-6
  remains xfail. Counts: cargo 195 / 2 ignored (202 lib); pytest green (1 xfail
  in the curved sweep), 2m20s.

### Step 6 + bonus (done)

- Docs: `spec/boolean-ops.md` §11.1 (per-axis rule, dimensionless thresholds,
  validated ranges), `notes/remaining-work.md`, `notes/tolerance-audit.md`,
  report `notes/unsupervised-2026-11-25-anisotropic-uv.md`, AGENTS.md status.
- Bonus: `engrave_on_face` depth warning (+2 tests).
- Final: cargo 195 / 2 ignored (202 lib); pytest 413 collected, 412 passed /
  1 xfailed; fmt/clippy clean.

## Run 22 — plane-curved SSI (2026-11-25)

- Start: 2026-11-25T01:23:09Z, branch `agent/plane-curved-ssi`, start commit
  `c9be1ee`. Budget: 7 steps / 16 commits / 5 h (Pro plan; no spend tracking).
- Baseline: `cargo test` 195 passed / 2 ignored; pytest 413 collected, 412
  passed / 1 xfailed; fmt/clippy clean.

### Step 1 — matrix (done, with the first fixes it exposed)

`tests/test_plane_curved.py`: 23 box-minus-{cylinder,sphere,cone} cases with an
indicator-integrated reference volume. First run: **20 of 23 failed**, including
the simplest cylinder side cut and interior pockets. Root causes found, in order:

1. The analytic plane-quadric cuts are whole arcs and never checked the *plane
   face's* domain, so a bounded tool wall smaller than the section produced
   `cut pcurve leaves its face uv domain` (interior pockets failed too).
   Now they return `Ok(false)` (not handled) and the marcher clips the section
   (`section_inside_plane_face`, "leaves the face", "hemisphere boundary" and
   "not an ellipse" all fall back to `numeric_ssi_cuts`).
2. Planar tool walls are `Extrusion` surfaces; neither pcurve projection
   (`ProjectSurface` had no extrusion variant) nor the marcher
   (`closest_and_normal` returned None) supported them, so the marcher found 0
   seeds and silently produced no cut. Added `ProjectSurface::LineWall` (natural
   uv) and plane-style normals for straight extrusions.
3. `add_cut_segment` reused *any* existing edge joining the same two vertices,
   including a circular rim arc for a chord: the chord got the arc's edge and a
   line pcurve evaluated outside its domain. It now requires the midpoint to match.
4. Plane parallel to the axis with an extrusion wall: direct rulings
   (`plane_cylinder_rulings`); true planes keep the marcher (Steinmetz relies on it).

Result: 11 of 23 pass (was 3); the rest are `xfail` with the observed error:
`cyl-tilted/steep` (mesh is empty), sphere half/cap/pole (pcurve leaves domain),
sphere seam-side caps (open result), sphere tilted (mesh is empty), cone
hyperbola (triangulate), cone through axis (pcurve leaves domain), cone oblique
and base-edge (mesh is empty). Existing suite unchanged (cargo 195, pytest green).

### Step 2 — sphere sections (done; found and fixed 6 more bugs)

Exact conic clipping (`clip_ellipse_to_faces` + `plane_ellipse_clipped_cuts`): the
analytic circle is cut into arcs that lie strictly inside both faces; each boundary
is the midpoint of the two tolerance-band edges (strict inside / not outside), found
by bisection, with periodic images of `u` so the band is symmetric at a seam. All
plane-sphere sections go through it (the old whole-circle code assigned both
half-circles to one sphere face, wrong for the four-face sphere). Bugs it exposed:

1. `SsiPcurve2::eval` projected `u` into [0, 2π): an arc ending on the seam of a
   face spanning [π, 2π] came out at 0. Now continuous along the arc (referenced
   to its midpoint).
2. `Curve::closest_point` for an `Arc` with a backwards sweep (t1 < t0, the
   meridians) returned an endpoint, so cut vertices never split them.
3. `split_edges` discarded split parameters on a reversed edge (`retain` assumed
   t0 < t1).
4. `mesher::unwrap_loop_u` resolved the half-period jump at a pole by `round` to
   +2π; a half-period jump is a pole traversal and must be left alone.
5. `mesher::loop_points` and `dedupe_loop` treated two uv images of one pole
   vertex as a duplicate and dropped one, leaving a chord instead of the pole
   segment; and the triangles that repeat a vertex id are now dropped.
6. Test input of `test_boolean_errors` that exercised "open result" now succeeds
   or fails differently; replaced with sphere − translated smaller sphere and the
   tool-union case with 8 over-deep tools.

Matrix: 17 of 23 pass (was 3 at the start of the run). Remaining xfail: cylinder
tilted/steep ("mesh is empty"), sphere half-through-centre (cut coincides with the
equator edge), cap near the pole (triangulation), sphere tilted (empty), cone
through-axis (pcurve domain), cone oblique and base-edge (empty). Full pytest and
cargo green (cargo 195/2; pytest all, 2m20s).

### Steps 3–4 — cylinder and cone sections (done; matrix 23 of 23)

Two of my own matrix cases were wrong, not the kernel: the "tilted through centre"
boxes were centred on the plane and so removed the whole part. Fixed in the test
(`half_space()` helper). The real fixes:

- **Cylinder** (Step 3): unchanged analytic path when the whole arc lies in both
  faces; everything else (arc leaves the face, or the tool wall is smaller than the
  section) now uses the exact-conic clipping. Plane parallel to the axis: rulings
  for tool walls, marcher for true planes (Steinmetz needs it).
- **Cone** (Step 4): the old analytic code assumed the ellipse parameter is linear
  in `u`, true for a cylinder, not a cone (a 0.004 rad error at the seam). All
  ellipse sections now go through the clipping; hyperbola/parabola sections go to
  the marcher (works with planar walls now); a plane through the apex gives two
  generator lines (`plane_cone_apex_lines`), whose apex end has an explicit uv
  because the apex has no unique `u`.
- Coplanar flush: a tool face lying in the plane of a sphere's equator gets a pcurve
  on the existing boundary edges (`attach_coplanar_boundary_edges`).
- `clip_line_to_faces` now returns the middle of the tolerance band instead of the
  outer edge (the outer edge failed the cut's own domain check by roundoff).
- Mesher: `snap_axis_runs` snaps constant-u / constant-v runs (1e-16 trigonometric
  noise left ear clipping with no valid ear on a plain rectangle).

All 412 previous tests green; 23/23 matrix cases pass. Debug traces added behind
`JEF_DEBUG` (kept: `NUMSSI`, `BRANCH`, `TRIFAIL`, `EARFAIL`).

### Step 5 — curved–curved leftovers (time-boxed; done)

`tests/test_curved_pairs.py`: 7 generic-position cases with indicator-integrated
volumes. 4 pass: sphere ∩ coaxial cylinder, sphere minus an offset through-hole,
sphere minus a sphere in generic position, the sphere lens. Fixed on the way: the
numeric seed grid was aligned with the domain's natural fractions, so a section
circle at v = 60° passed *exactly* through grid row 16 of 24 and the "touching,
skip" rule dropped every sign change across it (`find_numeric_seeds` now samples at
offset positions). Three remain `xfail` (two attempts each, stall rule):

- cylinder minus a parallel cylinder (open result; after the tool's lateral arcs
  and the cap-plane arcs are added, the cap face's loop walks two arcs twice —
  dangling arcs, an edge with the wrong endpoint pair was reused);
- cylinder minus a crossing cylinder (a pcurve starts at v = 0 where its 3D curve is
  at the tool's tangent height);
- sphere minus a crossing cylinder (an edge with 3 coedges at the crossing of the
  sections).

Not fixed and not in the matrix: sphere(5) − sphere(3) centred at (4,0,0) (the section
passes through four seam/equator crossings of both spheres at once) stays the
"currently failing" fixture of `tests/test_boolean_errors.py`.
Counts: cargo 195 / 2 ignored (202 lib); pytest all green + 4 xfail, 3m05s.

### Step 6 — scale and end-to-end checks (done)

- `tests/test_plane_curved.py` also runs every case at 1e-3 and 1e3 (all lengths
  scaled, volume `s^3`), plus two end-to-end parts (a shaft with three flats, a ball
  with a flat and a pocket). Three scaled cells remain xfail (see the test): the apex
  line cases at 1e3 and an exact tangency at 1e-3.
- The scaled run exposed two further unit bugs, both in the mesher, both showing as
  *minutes* of meshing rather than failures:
  1. Delaunay legalisation of a trimmed cylinder face used the raw uv chart (`u`
     radians, `v` length). At 1e3 the chart is a thousand times anisotropic: skinny
     triangles, 55 000 triangles, 57 s. It now legalises in `(radius * u, v)`
     (`LegalizeOptions::uv_u_scale`; a cone uses its mean radius).
  2. `uv_is_parameter_singularity` compared a cone's circle of latitude (a length)
     with the absolute `0.15`: every cone of a few thousandths was "singular
     everywhere", so refinement used a 3D edge target ~ the deflection and produced
     38 000 triangles (27 s). Now relative to the model size.
  Mesh sizes are now identical at 1e-3, 1 and 1e3 for the cylinder and cone cases.
- Counts: cargo 195 / 2 ignored (202 lib); pytest all green + 7 xfail, 3m26s.

---

# Run: arc-profile extrusions and coverage probes (2026-11-25)

- **Branch:** `agent/arc-extrusion` (from `main` 598502c). **Goal:** `goal.md`,
  approved 2026-11-25 14:45 local.
- **Start:** 2026-11-25T20:48:24Z. Budget: 6 steps, 14 commits, 4 h (ends 00:48Z).
- **Baseline:** cargo test 195 passed / 2 ignored; pytest 495 collected,
  488 passed / 7 xfailed (from the previous run; cargo re-measured).

### Step 1 — probe pass (done)

`tests/test_probes.py`: 6 arc-extrusion build probes + 29 other probes, each
asserting the desired result; failures are `xfail` with the observed error.

| Probe group | Result | Root cause |
|---|---|---|
| Arc-profile extrusion (stadium, D, circle from 2 arcs, arc annulus, rotated, scaled) — 6 | all fail at build: `pcurve is inconsistent with its 3D curve (face on a plane)` | the mirrored arc on the top cap (`mirror_v`; `Curve2::Arc` cannot express `t -> -t`). Step 2 |
| Pyramid volume / rotated / cube−pyramid / pyramid−off-centre cube | pass | — |
| Pyramid − symmetric cube | `classification sample lies on the other solid's boundary` | coincident diagonals (planar; not in scope) |
| Plane tangent to sphere (above, below, point-contact union) | pass | — |
| Cone − sphere, sphere − cone, cone − cone, cone ∩ inverted cone | pass | — |
| Cone − cylinder (parallel axes) | open result, edge with 3 coedges | same family as sphere − crossing cylinder |
| Cone − cylinder (crossing) | pcurve inconsistent on a cone face | same family as cylinder − crossing cylinder |
| Sphere in sphere (internal tangent), tangent spheres union | pass | — |
| Cylinder in cylinder (internal tangent) | classification sample on boundary | tangent contact line |
| Tangent cylinders union | open result, edge with 1 coedge | tangent contact line |
| Identical / longer / sub-range coaxial cylinder, identical sphere (diff/union/intersection), identical cone | all `classification sample lies on the other solid's boundary` | **coincident curved surfaces are unimplemented**: every classification sample lies on the other boundary |
| Stacked equal cylinders (union) | `coincident faces in union/intersection are not implemented` | equal circular caps; the coplanar-group pass handles straight outlines only |
| Hull: non-uniform scale, rotate-then-scale, reflection | pass | — |

Findings that change planning: (1) the spec statement that the extrusion builder
rejects arcs is outdated — the compiler accepts them but validation fails;
(2) coincident curved surfaces are a whole unimplemented class (cheap to hit:
`sphere − sphere`), worth its own run; (3) most of the cone pairs work.

### Step 2 — arc-profile extrusions build (done)

Four defects, all in construction/validation, none in the SSI code:

1. `close()` appended a zero-length line after an arc that returns to its start up
   to roundoff (`sin 2π ≈ -2.4e-16`); the degenerate edge gave two vertex ids at
   one point and the mesher's loop was "self-intersecting". `close()` now skips the
   closing line when the gap is within `Tolerance` relative to the coordinates.
2. `point_in_contour_approx` (nesting) had no closing edge, so a ray through the
   few-ulp gap miscounted and an arc hole was classified as an outer contour. It
   now includes the closing edge.
3. The bottom cap's chart is the mirror of the profile; `Curve2::Arc` cannot express
   a reversed parameter (the `t -> -t` gap in `design-decisions.md`). Instead of a
   new curve type, an arc's *bottom edge* is stored with the reversed parameter
   (`Arc3` about `-w`, `s = -t`, running v1→v0). The mirrored cap pcurve is then an
   ordinary arc and the lateral pcurve the line `(0,0)→(-1,0)`. Lines and Béziers
   are unchanged. (A first attempt, a non-mirrored `AntiAligned` bottom plane as the
   cylinder uses, broke every planar boolean because cuboids are extrusions.)
4. Lateral bottom/top pcurves were `line((s0,·),(s1,·))` evaluated at the edge
   parameter `t`: right for `[0,1]` profiles, wrong for an arc's angle domain. Now
   always `(0,·)→(1,·)` (`u = t`).
5. A clockwise (backwards) arc wall has `profile.dt` opposite to the travel
   direction, so its surface normal points into the material: those faces are
   `AntiAligned`, and `try_mesh_ruled` (strip meshing) now accepts `AntiAligned`
   faces and flips a clockwise strip.

Probe cells moved: P-AR-EX build ❌ → ✅ (6 probes un-xfailed). New tests: 2 in
`path.rs`. Counts: cargo 197 / 2 ignored (204 lib); pytest all green, 6 fewer xfail.

### Step 3 — plane × arc-profile wall (done)

New: `plane_arc_wall_cuts` (boolean.rs) treats an arc-profile wall as the cylinder it
is (`ArcWall::cylinder`) for the conic, and `ProjectSurface::ArcWall` projects in the
wall's natural uv (arc angle unwrapped to within π of the wall's middle, so a point
past the arc's end is not clamped onto the wall). Section, clipping, seam splitting,
pcurves and the flush-rim handling are the plane–cylinder code of the previous run
(`plane_ellipse_clipped_cuts`, `clip_ellipse_to_faces`); a plane parallel to the
extrusion direction takes `plane_cylinder_rulings`.

Defects the matrix exposed (none in the SSI itself):

1. `Curve3::bbox` / `Curve2::bbox` used `angle_in_range`, which assumed `t0 ≤ t1`
   and `t ≥ 0`: a backward or negative arc (hole circles; every bottom-cap edge)
   lost its cardinal points, the bottom cap's bbox was too small, and every
   cap/wall pair was culled. Fixed (also fixed two curved–curved probes).
2. `face_uv_contours` sampled 16 points per pcurve: a half circle's polygon
   misplaced its rim by 0.5% of the radius, so rays through a cap near a hole were
   classified on the wrong side (point-in-solid wrong for the ring). Curved pcurves
   now get 64 samples.
3. `split_edges` reused *any* existing edge with the same two vertices for a
   straight piece: the cut arc joining the endpoints of a chord replaced the chord
   (the tool-wall face got an arc edge with a line pcurve). It now requires the
   existing edge to be a line.
4. Partial-height arc walls were ear-clipped: a fan across the curved wall cut up to
   10% off the volume. New `try_mesh_strip` (a wall between two chains that are
   functions of `u` becomes a merged triangle strip); non-strip trimmed arc walls
   go through the same Delaunay + refinement path as cylinder faces.
5. Edge-endpoint validation compared to `eps_rel` (1e-10); a clipped arc ends at the
   middle of a boundary's tolerance band. Now 10 `eps_rel`.

Results: `tests/test_plane_arc_extrusion.py` — 21 plane-tool cases × {1, 1e-3, 1e3},
8 arc-extrusion-as-tool cases × 3 scales, a label on a D solid × 3 scales. Open
(xfail, diagnosed): `boss-on-top` (coplanar touching union with a curved outline,
all scales) and `d-hole-at-edge` at 1e-3 (sliver arc, absolute 1e-12 zero-length
test). Cases that start exactly at a profile join or a seam vertex (a tool face
through the join of line and arc, or through a hole's seam vertex) are degenerate
and were moved off the vertex; they are not covered.
Counts: cargo 199 / 2 ignored; pytest all green + 11 xfail.

### Steps 4 and 5 — end-to-end examples and scale checks (done)

`tests/test_plane_arc_extrusion.py` (all × {1, 1e-3, 1e3}): a plate with a rounded-end
slot (through, blind, flush top, turned 25°), a D-shaped hole (through, at the plate
edge), a rounded-rectangle pocket and boss, a boss overlapping the plate, an
intersection, and a label engraved into the flat face of a D solid with
`dice.engrave_on_face`. `tests/test_scale_curved.py` gained three arc cases
(stadium end cut, stadium slab-through, plate with slot) over 1e-6 … 1e6: all 33 cells
pass without new epsilons (the scale-dependent issues found earlier were mixed units
in the same defects listed under Step 3).
Counts: cargo 199 / 2 ignored (206 lib); pytest 665 collected = 643 passed / 22 xfailed
(~5m25s; +155 tests, +2 min from the matrices, a quarter of it the finer cap polygons).

---

# Run: coincident faces (2026-11-25)

- **Branch:** `agent/coincident-faces` (from `main` a990636). **Goal:** `goal.md`.
- **Start:** 2026-11-25T22:35:53Z. Budget: 6 steps, 14 commits, 4 h (ends 02:35Z).
- **Baseline:** cargo 199 / 2 ignored (206 lib); pytest 665 collected = 643 passed / 22 xfailed.

### Step 1 — failure matrix (done)

`tests/test_coincident.py`: 41 cases (the coincident/tangent probes of `test_probes.py`
moved here). 34 fail today, grouped by root cause:

| Root cause | Error | Cases |
|---|---|---|
| A. touching coplanar faces, curved outline, union/intersection | `coincident faces in union/intersection are not implemented` | boss-union, boss-intersection, boss-below-union, stadium-boss-{union,intersection}, stacked-equal-cylinders-{union,intersection}, stacked-smaller/larger-cylinder-union, stacked-stadiums-shifted-{union,intersection}, round-rect-boss-union (12) |
| B. touching curved-outline faces in a **difference** | `classification sample lies on the other solid's boundary` | boss-difference, stacked-equal-cylinders-difference (2) |
| C. coincident quadric surface | `classification sample lies on the other solid's boundary` | identical cylinder/sphere/cone × 3 ops (9), cylinder minus longer/middle/lower-half/lower-overshoot (4), cylinder minus half of itself (1) |
| D. coaxial equal-radius cylinders, overlapping ranges | `open result: edge ... 1 coedges` | overlapping-cylinders-{union,intersection} (2) |
| E. tangent contact line | classification error (internal); open result (external union, box face) | cylinder-in-cylinder × 3, cylinders-external-union, cylinder-tangent-to-box-face-difference (5) |
| F. **straight** outlines overlapping only partly (union) | `edge ... has two Reverse coedges` | control-cubes-partial-overlap-union (1) |
| G. boss partly beyond the plate edge | open result | boss-overhanging-union (1) |

Surprises: (1) causes B and F show that even *straight* partial coplanar overlap in a
union is unresolved, and a touching **difference** with a curved outline fails; the
goal's Step 2 should treat these with the union cases. (2) External tangent
cylinders in intersection and difference already work.
Green controls: cubes stacked union/difference, tangent spheres union, sphere in sphere
tangent difference, external-tangent cylinders intersection/difference.

### Step 2 — coplanar faces with curved outlines (done)

Rule-based resolution for a coplanar pair where either outline is curved (union,
intersection, anti-aligned difference): `footprint_relation` classifies the pair
(`Touch`, `BInA`, `AInB`, `Equal`, `Partial`) from boundary samples, and
`curved_overlap_rule` turns (op, aligned, relation) into faces to skip whole and a
`Drop`/`Keep` action for candidate regions lying on the other face (§7.1 table).
Equal outlines of a touching union weld the rim edges (`weld_equal_rims`: merge
vertices, re-point the wall's coedges to the other solid's edges with traces
recomputed in the edge's own parameter). Partial curved overlap stays an error with
its own message. The difference-aligned flush-tool rule is unchanged.

Defects found on the way:

1. `roots_quadratic` dropped the far root whenever `4ac << b²` — it conflated a
   negligible `a` (parallel ray) with a negligible `c` (a ray starting *on* the
   surface). Every point-in-solid ray from a point on an extended cylinder surface
   missed its exit hit: wrong inside/outside (external tangent cylinders, a cylinder
   face tangent to a box). Stable form now always returns both roots.
2. `plane_cylinder_cuts` attached the *section's* conic parameter to an existing rim
   edge; the conic runs about the plane normal, so a rim seen from the other side
   (a boss below a face) got the wrong direction (`two Reverse coedges`). Now the
   edge's own curve and parameter.
3. A union of coplanar faces with opposite normals emitted one face with one
   normal for both leftovers; now two faces, B's loops reversed. This also fixes
   *straight* partial overlap (cube stacked on a shifted cube).
Results: boss unions (circle, stadium, rounded rectangle, below, smaller/larger),
intersections, differences, stacked equal cylinders (all ops), shifted stadium
intersection, and `boss-on-top` of the arc matrix all pass. Open: partial curved
overlap (`boss-overhanging-union`, `stacked-stadiums-shifted-union`).

### Step 3 — coincident quadric surfaces (done)

Faces on the same quadric (`same_quadric`: cylinder = same axis line and radius, sphere,
cone) get no SSI cut (the numeric marcher had nothing to march) and are resolved as a
coincident pair with the same rule table as coplanar faces (`curved_overlap_rule`).
Because the other operand's caps cut both faces along each other's boundary, a partial
overlap on a quadric (`PartialSplit`) resolves too (A keeps the overlap, B's copy
drops): overlapping coaxial cylinders in union and intersection. Identical sphere,
cylinder and cone, and longer/shorter/sub-range coaxial cylinders in every operation
pass.

Defects found on the way:

1. `split_edges` did not snap a new split vertex onto an existing vertex unless a
   straight coplanar group was present: a seam crossing the other operand's rim
   created a second vertex at the same point, so the cut (using the first vertex)
   dangled and the wall was never split (2 candidates became 1). Always snapped now.
2. An SSI section coinciding with an *existing* edge made a second edge between the
   same vertices (a boundary of the other operand's cap): `existing_edge_for_curve` /
   `attach_existing_edge` reuse it; a face that already bounds the curve with an
   edge of its own keeps that one. `attach_coplanar_boundary_edges` likewise skips a
   twin.
3. Ray hits on a curved rim: the cap is a polygon, the wall a rectangle, so a ray
   through the rim was a hit on one face and not the other (parity error, exposed by
   axis sample points where the ray slope is exactly 1). `face_contains_uv` for curved
   outlines now uses 256 samples and a band of the sagitta (1e-4), so both faces see
   the hit and the caller retries another direction.
4. Cone apex has no uv: the footprint test treats it as boundary.
Counts: cargo 200 / 2 ignored (207 lib); pytest 698 collected, 0 failures, 15 xfail.
Remaining in the matrix: `boss-overhanging-union`, `stacked-stadiums-shifted-union`
(partial curved plane overlap, no cuts where the outlines cross), tangent
cylinders (Step 4).

### Step 4 — tangent contact (done)

A classification sample can lie *exactly* on the other solid's boundary when the contact
is tangent: the centre of a cap through which an internally tangent cylinder's rim
passes, or the middle of a wall half that contains the tangent line. Region samples
now have fallbacks (`sample_region_candidates`: centred points ranked by clearance,
then quarter points); an `OnBoundary` verdict retries them before the error.
Results: internal tangent cylinders in **intersection** (and the configuration moved
off the seam: with the tangent line on both seams the coincident vertical edges give
an edge with 4 coedges, a degenerate placement, not covered); external tangent
cylinders, a cylinder tangent to a box face (all three operations), a sphere resting on
a cylinder cap (point contact) pass.
Not representable: internal tangent **difference** and **union** (`face loops 0 and 1
intersect`): a cap face whose hole touches its outer loop at one point is a pinched
face, and the difference solid touches itself along the contact line.
Counts: cargo 200 / 2 ignored (207 lib); pytest 701 collected, 0 failures, 13 xfail,
398 s (+20% from the 256-sample ray-hit polygons).

### Step 5 — scale and end-to-end (done)

`tests/test_coincident.py` runs every case at 1, 1e-3, 1e3 (138 cells; no
scale-dependent failure: the 4 xfail cases fail at every scale for their own reason);
`tests/test_scale_curved.py` gained four coincident cases over 1e-6 … 1e6 (boss union,
stacked cylinders, coaxial slice removed, identical spheres: 44 cells, all pass).
End-to-end: a boss on a plate with a coaxial hole through boss and plate; a cube with a
cylindrical boss and a label engraved into the boss top (`dice.engrave_on_face`); both
at three scales. No new epsilons.

---

# Run: curved-curved booleans (2026-11-25)

- **Branch:** `agent/curved-curved` (from `main` 0b644f1). **Goal:** `goal.md`.
- **Start:** 2026-11-25T23:56:02Z. Budget: 7 steps, 16 commits, 4.5 h (ends 04:26Z).
- **Baseline:** cargo 200 / 2 ignored (207 lib); pytest 843 collected = 822 passed / 21 xfailed.

### Step 1 — failure matrix (done)

`tests/test_curved_curved.py`: 34 cases (bar with a parallel cylinder, ball with a
cylinder, cone with a cylinder, sphere with sphere; difference, plus union and
intersection for the open ones; controls). 16 fail at unit scale. By symptom (root
causes are refined in Steps 2-4):

| Symptom | Cases |
|---|---|
| open result, an edge with **3 coedges** | bar-hole-off-axis-existing, bar-hole-breaking-out, bar-hole-union, ball-hole-x-offset-existing, ball-blind-hole, ball-hole-union |
| open result, an edge with **1 coedge** | bar-hole-intersection, ball-hole-intersection, ball-hole-z-offset, cone-bore-parallel-existing, cone-bore-near-axis, spheres-5-3-on-axis (+union, intersection), spheres-5-3-diagonal |
| mesh edge with more than two faces | ball-hole-x-centre (cylinder axis through the sphere's seam) |

Passing: bar hole inside / rotated / other radius / blind (both ends) / cavity,
ball holes along z-centre, y-offset, oblique, side clip, cone bores low / blind /
cross / apex clip, equal spheres (axis and diagonal), generic sphere pair.

### Step 2 — parallel cylinders (done)

Root cause of `cylinder-minus-parallel-cylinder` and the other bar cases: not the
arcs but two things upstream.
1. A plane (cap) against a cylinder wall whose section leaves the cap face fell back to
   the **numeric marcher**, and the wall × wall pair (parallel axes: two straight lines)
   also went numeric. Now: `parallel_cylinder_cuts` (circle–circle intersection swept
   along the axis, clipped to both faces, line cuts), and the cap/wall section uses the
   exact ellipse clipped to both faces (`plane_ellipse_clipped_cuts`) as the cone and
   sphere already did.
2. The clipped arc ended where a *polygon* of the cap's rim crossed it (up to the
   sagitta, here 5e-4 off), while the analytic line cut ended exactly: two different
   vertices at one point, so the wall was never closed (dangling arcs, 3 coedges).
   `refine_to_boundary` moves each clipped endpoint onto the exact intersection with
   the nearest circular/straight boundary edge (Gauss–Newton on `E(t) − C(s)`).
Results: all ten bar cases (hole inside, off-axis, breaking out, rotated, other radius,
blind from either end, cavity, union, intersection) and `cylinder-minus-parallel-cylinder`
pass. Counts: cargo 200 / 2 ignored; pytest 877 collected, 0 failures, 31 xfail, 444 s.

### Step 3 — crossing sections: sphere and cylinder (part 1, done)

The "3-coedge" and mesh-edge failures of the ball cases split into three causes:

1. **Accidental tangency in the matrix.** The original open input (cylinder r=0.3 at
   (y, z) = (0.2, 0.3)) is tangent to the sphere's equator (z - r = 0), and the z-axis
   variant to the seam meridian (y - r = 0): one point of contact between the section
   and a face boundary, several nodes coincide. The generic offsets (0.2, 0.35) pass in
   every operation; the tangent inputs stay as two named xfail cases (Step 4).
2. **Flat ears at a pole** (`ball-blind-hole`): ear clipping in uv emitted fan
   triangles from the pole's second corner to points on one meridian (three collinear
   points in 3D, zero area), doubling the meridian edge. Ears flat in 3D
   (`flat_in_3d`) are now taken last.
3. **A chord across the ball** (`ball-hole-x-centre`, drilling along an axis through the
   centre): the sphere piece between the two rims was clipped with a diagonal joining
   the same two rim vertices the tube wall also uses (mesh edge with four triangles).
   On a sphere an ear whose diagonal is longer than 0.6 of the polygon's 3D diameter is
   deferred (`avoid_chords`); on a cylinder or cone the same heuristic broke the
   Steinmetz and steep-plane cases, so it is sphere-only.
Also: the exact endpoint refinement of Step 2 fixed `d-hole-at-edge` at 1e-3 and the
cylinder tangent box at 1e-3 (their xfails removed), and `pyramid-minus-cube` now
passes. Counts: cargo 200 / 2 ignored; pytest 879 collected, 0 failures, 27 xfail, 457 s.
Open in this step: cone bores (Step 3 continues).

### Step 3 (part 2) — cone bores (done)

Root cause of `cone-minus-cylinder-z` and the cone bore cases: `project_to_face_boundary`
and `split_face_boundary_at_many` measured the distance from an endpoint to the *whole
curve* of an edge (`closest_point`), then clamped the parameter to the edge's range.
An edge split from a longer one shares its curve with its neighbours, so a piece whose
curve passes within `snap` of the point, but whose range does not contain it, was taken
as the nearest boundary and the endpoint was moved to the far end of that piece (here
(0.1, 0.1, 1.72) became the seam's z = 0 vertex). Both now clamp first and measure to
the piece. This also fixed `cone-minus-cylinder-z` in `test_probes`.
Cone bores now pass at any offset except when the tool's surface passes through or within
about 2% of the cone's height of the apex (`cone-bore-through-apex`, `cone-bore-beside-apex`,
xfail: the apex is a singular uv point).
Counts: cargo 200 / 2 ignored; pytest 881 collected, 0 failures, 26 xfail, 468 s.

### Step 4 — symmetric alignments (done)

`sphere(5) − sphere(3)@(4,0,0)` (the old "currently failing" input), the diagonal variant,
and the union/intersection of the on-axis pair all pass. Three pieces, all structural:

1. **Two spheres meet in a circle**: `sphere_sphere_circle` (the plane perpendicular to
   the line of centres) replaces the numeric marcher for sphere pairs; the circle is
   clipped to both faces like the plane sections.
2. **Exact boundary parameters**: the on-axis circle passes through a pole of the small
   sphere (a corner of its u-half faces) and through the big sphere's seam; a crossing
   found on the polygon of the face was 0.147 short of the pole.
   `sphere_boundary_params` gives the exact parameters where the circle crosses a sphere's
   equator and seam plane, and `clip_ellipse_to_faces_with` moves a polygon crossing
   to the nearest one (quarter radian).
3. **Pole rows in the arrangement**: a cut that ends at a sphere's pole needs the pole row
   (the degenerate top/bottom edge of a u-half face) as boundary of the planar
   arrangement. `split_face_candidates` now keeps one DCEL node per (vertex, uv) at a pole
   and adds virtual segments between the nodes of a pole row (skipped when the loops are
   emitted); the pcurve of a section ending at a pole takes its `u` from the way the curve
   arrives (`SsiPcurve2::eval`), and its end tangent is taken inside the curve
   (`SsiPcurve2::dt`). `Dcel` takes `dir_b` as the ray *leaving* `b`, while the face
   splitter passes the forward tangent (the ray arriving): harmless where the rays'
   order is immaterial, wrong at a pole; correcting it everywhere breaks two tests
   (`cylinder_cut_in_two`, `steinmetz_truncated`), so it is corrected only at pole nodes
   (a note for a later run).
The old failing fixture of `tests/test_boolean_errors.py` now passes, so those tests use
the current failing inputs (a tangent bore through a sphere's equator; a bore through
the cone's apex).
Counts: cargo 200 / 2 ignored; pytest 881 collected, 0 failures, 20 xfail, 478 s.

### Step 5 — scale and end-to-end (done)

`tests/test_curved_curved.py` runs every case at 1, 1e-3, 1e3 (114 cells + 6 end-to-end);
`tests/test_scale_curved.py` gained two cases over 1e-6 … 1e6 (bar with an off-axis bore,
sphere(5) − sphere(3) symmetric: 22 cells). End-to-end: a ball drilled through off-centre
with a flat cut; a round bar with a flat milled on one side, an off-axis bore and a label
engraved into the flat. Four cone cells failed at 1e3 only:
`sample_region_candidates` ranked region samples by the Euclidean uv distance from the
contours, but on a cone `u` is an angle and `v` a length, so at 1e3 it preferred a point
at the apex tip (outside the face domain by a hair). The clearance is now measured in the
uv box scaled to a unit square (a mixed-unit bug, no new epsilon).

### Step 6 — test-suite speed (done)

`pytest --durations=30` showed the cost is the kernel itself, not the tests: the slowest
cases are the truncated Steinmetz (9.5 s × 12 incl. the scale sweep), label engravings
(6.4 s × ~20) and the glyph meshes. `maturin develop` built the extension **unoptimised**
(debug profile). `[tool.maturin] profile = "release"` in `pyproject.toml` makes the
documented command (`uv run maturin develop --features extension-module`) build the
optimised extension: truncated Steinmetz 9.4 s → 1.9 s; the whole suite
**478 s → 99 s (−79%)**, build 37 s instead of ~10 s. No test, result or tolerance
changed; every pass and xfail is the same (two xfails, the cone-apex cells at 1e3,
now pass after the Step 5 clarity fix and were un-marked). A contour cache for
`raycast::face_contains_uv` was written and measured first: no effect (9.41 s both),
so it was dropped.
`cargo test` stays on the dev profile (unchanged ~11 s).
Counts: cargo 200 / 2 ignored; pytest 985 collected, 0 failures, 24 xfail, 99 s.

---

# Run: non-uniform scale (2026-11-26)

- **Branch:** `agent/non-uniform-scale` (from `main` 3cd56b9). **Goal:** `goal.md`.
- **Start:** 2026-11-26T02:11:06Z. Budget: 7 steps, 16 commits, 4.5 h (ends 06:41Z).
- **Baseline:** cargo 200 / 2 ignored (207 lib); pytest 985 collected = 961 passed / 24 xfailed, ~1m40s.

### Step 1 — probes and failure matrix (done)

`tests/test_non_uniform_scale.py`: 17 "should work" cases, 5 controls (cuboid, hull, uniform
scale of cylinder / prism / sphere: pass), 4 "must name the missing piece" cases.
All 17 fail today, by root cause:

| Root cause | Error | Cases |
|---|---|---|
| extrusion under non-uniform scale | `non-uniform scale of an extrusion is not supported before Tier 3` | square prism ×2, stadium ×3, rounded rect ×2, prism translated then scaled, glyph |
| cylinder under non-uniform scale | `non-uniform scale of a curved primitive is not supported before Tier 3` | cylinder (2,1,1) (1,3,1) (1,1,2) (2,3,4), scaled then rotated (z, x), lying along y |
| rotation before the scale | `sheared cuboid transform` (raised by `orthogonal_frame`, whose columns are not orthogonal once a rotation precedes the scale) | cylinder rotated z then scaled |
Messages that do not name the missing piece: sphere and cone say "a curved primitive",
an oblique scale (a tilted cylinder scaled along y) says "sheared cuboid transform",
and a reflected asymmetric extrusion builds a solid that fails validation
(`edge endpoints do not match its vertices`) while a symmetric reflected square
silently works. A scale of a boolean *result* is a separate existing limitation.

### Step 2 — elliptical-arc profile segment (done)

Representation choice: a new `Ellipse2 { center, rx, ry, rot, t0, t1 }` with
`Curve2::Ellipse` / `Profile2::Ellipse` (eccentric-anomaly parameter, `t1 < t0` sweeps
clockwise), rather than generalising `Arc2` (15 construction sites and every user of
`.radius` would have changed). The 3D side needs no new curve: the cap edges are
`Curve3::Ssi` ellipses (`Ellipse3` has the same eccentric-anomaly parameter, `ref_dir`
= the lifted `rx` axis, `normal` = the extrusion direction), and the bottom edge is the
reversed-parameter ellipse about `-w`, exactly as for the circular arc (the shared helper
`reversed_bottom_curve`; `mirror_v` of an ellipse is the ellipse with `rot -> -rot`,
`t -> -t`). `Ellipse2::from_conjugate` normalises any conjugate pair of semi-diameters
into axes (needed by the scale step). New: `Path2D.ellipse_arc_to(cx, cy, rx, ry,
rotation, start, end)` (+ repr, introspection), area, bbox, closest point, nesting.
The wall of a clockwise ellipse is `AntiAligned` like the arc's. Mesh refinement of
trimmed elliptic walls uses the mean radius for the chart scale.
`tests/test_ellipse_extrusion.py` (7 builds: full, rotated, off-centre, half, ring with a
clockwise elliptical hole, moved and rotated, uniformly scaled; path area and repr round
trip; bad arcs) and a Rust test (area, bbox, numerical area integral, conjugate form).
Counts: cargo 201 / 2 ignored; pytest all green.

### Step 3 — non-uniform scale of extrusions and cylinders (done)

`build_extrusion_affine`: a transform whose images of x, y are both perpendicular to the
image of z (any linear map of the profile plane, composed with a scale along the
extrusion direction, in any rotated frame) maps the profile by the 2x2 part
(`PathData::linear_mapped`: lines and Béziers by control point, a circle or an
ellipse to an ellipse through `Ellipse2::from_conjugate`, a conformal map keeps a
circle) and the height by `|M z|`. A cylinder whose scale differs between x and y is
the extrusion of an ellipse; a scale that is the *same* along x and y (`similar_frame`)
keeps an exact `Cylinder` / `Cone` with the scaled radius and height (the cone's half
angle is now computed from the scaled radius and height: it used the unscaled ones,
invisible while the scale was uniform). Named errors: sphere ("makes an ellipsoid"), cone
("elliptic cone"), an oblique extrusion ("a shear of an extrusion"), a reflected extrusion
(a mirrored extrusion built an invalid solid before; the determinant sign is checked now).
All 17 probe cases and the 4 error cases pass; controls added for the xy-uniform cylinder
and cone. Counts: cargo 201 / 2 ignored; pytest all green.

### Step 4 — plane against an elliptical wall (done)

`plane_ellipse_wall_cuts`: the section of a plane with an elliptic cylinder is
`C0 + A cos t + B sin t` (`plane_ellipse_wall_section`: conjugate semi-diameters, brought to
principal axes like `Ellipse2::from_conjugate`), clipped to both faces with the existing
`plane_ellipse_clipped_cuts`; a plane parallel to the extrusion direction gives the
rulings where it crosses the base ellipse. New `ProjectSurface::EllipseWall`
(natural uv: eccentric anomaly unwrapped around the middle of the wall's range, height);
`project_to_surface`, `refine_to_boundary` (elliptical rim edges are `Curve3::Ssi`) and
`edge_trace_on_surface` / `attach_coplanar_boundary_edges` (a rim that is itself an exact
ellipse: an oval boss on a plate, an oval tool flush with a face) learned the ellipse.
`tests/test_plane_ellipse_extrusion.py`: 18 plane-tool cases (end, side, slab, tilted, steep,
pockets; rotated ellipse; scaled cylinder) and 6 elliptical tools (hole, blind, flush top,
rotated hole, overlapping boss, boss on top) at 1, 1e-3, 1e3. Only the box face exactly
tangent to the ellipse's end fails (roundoff-dependent, same family as the circular
tangent box): xfail at all three scales. The reference volume of the rotated case needed
a finer integral (520^2 x 48 cells; at 170^3 it was 1.2% off, not the kernel).
Counts: cargo 201 / 2 ignored; pytest all green.

### Step 5 — elliptical wall against other surfaces; coincident cases (done)

`tests/test_ellipse_pairs.py`: 12 integrated-volume cases and 3 unsupported-pair cases.
- **Parallel conic walls** (circular or elliptical, a cylinder or an extrusion; at least one an
  extrusion) meet in rulings: `parallel_wall_rulings` finds the crossings of the two base
  conics on the first (sign changes of the second's implicit function, bisected) and adds
  one clipped line cut per crossing. Oval minus a parallel cylinder, minus a crossing/offset/
  rotated oval, a small oval on a large one, all pass.
- **Equal walls** (`same_conic_wall`: same axis line, same semi-axes up to ordering and sign,
  any parameterisation) are the same surface: no cut, coincident-pair rules. Stacked equal
  ovals (union, intersection, difference), identical ovals, an oval minus a coaxial slice or
  its lower half pass (also for the circular arc extrusion walls).
- The rim of a tool's cap that is *exactly* the section with a wall (clip finds no
  interval) is that existing edge: `rim_edges_on_ellipse` attaches the pieces that run
  along the wall face (a wall half does not take the other half's rim).
- Unsupported, with `unsupported surface pair`: an elliptical wall against a sphere, a cone, a
  cylinder with a crossing axis.
Edge helpers generalised: `edge_ssi_curve` (arc, line or exact conic) feeds
`edge_trace_on_surface`; `weld_equal_rims` already worked on any rim.
Counts: cargo 201 / 2 ignored; pytest all green.

### Step 6 — scale checks and end-to-end (done)

`tests/test_ellipse_pairs.py` runs at 1, 1e-3, 1e3 (the elliptical-wall pairs, 36 cells);
`tests/test_scale_curved.py` gained three oval cases over 1e-6 … 1e6 (a stretched cylinder
cut by a slab, stacked equal ovals, an oval boss on a plate: 33 cells). End-to-end
(`tests/test_non_uniform_scale.py`, each at three scales): a rounded-rectangle plate stretched
(3, 2, 1) with an oval hole; a cylinder flattened to an oval standing on a block with a label
engraved in the block's side; a convex-hull die body with an oval boss unioned onto its top
face. No scale-dependent failure: nothing needed an epsilon.
Counts: cargo 201 / 2 ignored; pytest 1175 collected, 0 failures, 28 xfail, 113 s.

### Step 7 — docs, report, push (done)

Spec (geometry §3.6/transform table, python-api, boolean-ops §3.2), coverage matrices,
remaining-work, AGENTS.md counts and the run report updated.

## Run: revolve and torus (2026-11-26)

Start 2026-11-26T02:52:16Z. Budget 7 steps / 18 commits / 5 h. Baseline on main
(29e859b): cargo test 201 passed / 2 ignored; pytest 1175 collected, 28 xfail.

### Step 1 — probes (done)

`tests/test_revolve.py`: 21 build cases and 4 must-error cases. Observed today:
`AttributeError: module 'jefscad' has no attribute 'revolve'` for all (root cause
1: no binding/node/compiler path). Torus cases (7) additionally need the Torus
surface (Step 3); line/sphere cases (14) and the four error cases are Step 2.

### Step 2 — revolve for line and sphere profiles (done)

`src/revolve.rs` (`build_revolve`), `js.revolve(path, angle_rad=tau)`, `Primitive::Revolve`.
Each profile segment becomes one surface: line ∥ axis → Cylinder, ⟂ axis → Plane (disk or
annulus, one face across all spans), oblique → Cone (axis ±z; chart u = 2π − θ when the
cone opens downward), arc centred on the axis → Sphere (split at its equator, pole pairs as
in `sphere()`). Curved faces are split into angular spans of ≤ π (the existing cylinder /
cone / sphere arrangement); loop = [start circle fwd, end-angle seam fwd, end circle rev,
start-angle seam rev] always CCW seen from outside, face sense from the natural normal.
Partial sweeps add two planar caps (+ shared edges along the axis for axis segments).
Errors: Bézier / elliptical profile segments, arcs off the axis (torus: Step 3),
profile crossing the axis, holes/several contours, non-uniform scale (message names the
ellipsoid/elliptic torus).
Observed: a revolved cone cut by a box corner at (0.2, 0.1, 0.4) fails with "open
boundary" for `js.cone` too (pre-existing, not revolve-specific); the tests use another cutter.

### Step 3 — Torus surface (done)

`Surface::Torus` (`geom.rs`: eval/du/dv/normal/project_uv/domain; u = angle about the axis, v =
angle about the tube from the outward radial), `roots_quartic` (critical-point bracketing +
bisection), `ray_torus` (quartic in lengths scaled by R), point-in-solid, numeric closest
point, mesher patch grid (added to the standard curved patch and legalisation lists).
`ProjectSurface::from_surface(Torus)` is None for now (Step 4). Revolve compiles an arc whose
centre is off the axis (and whose circle clears the axis) to Torus faces, same chart as the
sphere (v = arc parameter). Concave arcs (grooves) work (clockwise arc, outward normal flips
to AntiAligned automatically). Horn/spindle arcs: named error.
Volumes within 1% at scales 1e-6..1e6 for torus, half torus, grooved disc, filleted puck.
Counts: cargo 205 passed / 2 ignored; pytest test_revolve all pass.

### Step 4 — plane × torus, cap planes (in progress)

`plane_torus_circles`: plane ⟂ axis → up to two concentric circles, plane containing the
axis → two circles of the minor radius; tilted / offset planes → `unsupported surface pair`
(spiric / Villarceau sections). `ProjectSurface::Torus`, `Torus::v_mid` (the tube-angle chart
branch), torus unwrapping in `SsiPcurve2`, `same_quadric` for tori. `ray_torus` now solves in
units of the major radius (it failed at 1e-3 and 1e3 before).
Two pre-existing bugs found and fixed on the way:
- ear clipping let a triangle's closing diagonal step over a vertex a rounding error off the
  line (T-junction, "open boundary"): `point_near_segment`.
- DCEL rays: `dir_b` was the arriving tangent, not the ray leaving `b`, and a decreasing
  edge parameter flipped both; with chords from vertex to vertex on an `AntiAligned` cap
  (cylinder minus a half-space through its axis) the arrangement closed no region. Rays are
  now correct and an `AntiAligned` face's cycles are reversed to its clockwise convention.

### Step 5 — coaxial revolved surfaces (done)

`coaxial_revolved_circles`: cylinder, cone, sphere (centre on the axis) and torus meet a
coaxial partner in circles; their meridians in the (r, z) half-plane are lines or circles and
the crossings (line/line, line/circle, circle/circle; tangent contacts skipped) give the
circles, clipped to both faces with `sphere_sphere_cuts` (now used for all of them) and
dispatched before the numeric fallback. `same_quadric` knows tori. Found and fixed:
`ray_cone` returned no hits for a ray parallel to a generator, and the diagonal rays of the
point-in-solid pass are exactly at 45 degrees to the axis, so every 45-degree cone (such as
`js.cone(2, 2)`) misclassified about a fifth of its points; the quadratic is now solved as a
linear equation there. `tests/test_revolve.py`: ten coaxial pairs obey union + intersection =
sum and difference = a - intersection at three scales; washer minus a torus groove, a sphere
bite from a cylinder, stacked rings, cone minus a bore.
Open (xfail / noted): a cone meridian passing exactly through a torus profile vertex (the
equator circle) leaves an open result; partial-sweep caps flush with a cutter that also
crosses the interior (an L-shaped box minus a half-space flush with its inner wall fails the
same way without any revolve); a sphere tangent to a cylinder at one point reports a pcurve
inconsistency with tolerance 1e-37 (also for `js.sphere`/`js.cylinder`).

### Step 6 — end-to-end (done)

`tests/test_revolve.py` (each at scales 1, 1e-3, 1e3): a rounded token (cylinder with filleted
rims revolved from a profile, volume by Pappus) with a glyph engraved on its flat face via
`dice.engrave_on_face`; a ring with a torus groove cut into its outer wall (coaxial
cylinder x torus, analytic volume); a knob (cylinder + cone revolved) with an extruded tab
unioned on top. Problems found on the way and fixed:
- plane x torus for a plane that is neither perpendicular to the axis nor through it raised
  `unsupported surface pair` even when the plane's face was nowhere near the torus's (the glyph's
  wall planes against the fillet): the error is now only raised when a sample of the torus
  face lies within a sample spacing of the plane face's box (`torus_face_near_box`). The
  numeric marcher was tried first and gave a 10% wrong volume for a tilted plane, so those
  sections stay a named error.
- the duplicate-point distance for uv loops (`points_of`) was capped at 1e-12 absolute, so a
  ring 2e4 across kept the 2.4e-12 gap between the two ends of its circle as a sliver edge and
  its annulus lost its hole (open result at scale 1000 only); it is now 1e-12 of the loop's
  extent.

### Step 7 — docs, report, push (done)

Spec (geometry §3.5/§3.7/transform table, python-api, boolean-ops §3.2), coverage matrices,
remaining-work, AGENTS.md and the run report `notes/unsupervised-2026-11-26-revolve-torus.md`.
Final counts: cargo test 205 passed / 2 ignored; pytest 1333 collected, 0 failures, 28 xfailed.

---

# Run 2026-11-26 — coincident partial overlap (`agent/coincident-partial`)

- **Start:** 2026-11-26T13:11:00Z. Budget 6 steps / 16 commits / 4 h.
- **Baseline (main `d3ed714`):** cargo test 205 passed / 2 ignored; pytest 1333 collected, 0
  failures, 28 xfailed (~2 min).

### Step 1 — probe matrix and diagnosis (done)

`tests/test_coincident_partial.py`: 27 pairs of planar and curved-outline solids (inclusion-
exclusion volumes), each in union, a−b, b−a and intersection, at scales 1, 1e-3, 1e3, plus the
partial-tube flush cases. Operands are built directly at the test scale (a boolean result
cannot be scaled). At baseline 48 of the 108 unit-scale cells fail (49 xfail rows x scales
below); the controls (cube corner/edge overlaps, stacked cubes) pass.

| Group (cells) | Symptom | Root cause |
|---|---|---|
| L / T shape minus a flush half-space or box (L-half-space-x/y, T-half-space-x/y, T-box, L-box-flush-*; 24) | `open result: edge N has 1 coedges` | (a) a cut line that runs partly along a face's own boundary is not split at the boundary vertex where it leaves it, so the DCEL sees a doubled boundary edge (`hes=18 area=0`); (b) the group pass (`merge_coplanar_group`) outlines only the two coplanar faces and assumes the rest of each face lies outside the other solid, but the cutter face crosses the L's interior; (c) B's corner vertices that land on A's vertices stay distinct, so the faces of the two operands never share the edge |
| T-half-space-y-flush-bar-wall (4) | open result, 3 coedges | one cutter face is coplanar with two separate faces of A; `pairs` keeps only the first partner |
| stairs-overlapping-front (4) | `cut pcurve leaves its face uv domain` | `split_edges` reuses an existing edge for a piece but gives it the parent's pcurve (a different curve/parameter range) |
| block-in-pocket-flush-rim (4) | pcurve inconsistent | same as above |
| disc-on-plate-edge / disc-on-square-side / boss-over-plate-edge / stadiums-shifted / stadium-over-square (17) | `coplanar faces with curved outlines that overlap only partly are not implemented`, or pcurve/open results | §7.6: the curved rim has no cut where the outlines cross (Step 3) |
| stadium-over-square-aligned b-a | `Difference had no effect although ... vertex strictly inside` | no-effect check ignores a coplanar curved overlap |
| L-slab-flush-both-walls (touching slab) | open result, 6 coedges | touching only; difference of touching solids (kept as an xfail) |

Scaled-only baseline failure: `disc-on-plate-edge-aligned` a−b at 1e-3.

### Steps 2-5 — fixes, curved outlines, partial sweeps, scales, examples (done)

Fixes in `src/boolean.rs`:
- cut lines are split at the boundary vertices of either face on their line (`vertices_on_line`),
  so a cut that runs partly along a face's own boundary (the L's inner wall) no longer doubles
  the boundary edge;
- a coplanar pair whose remainder lies inside the other solid (`remainder_inside_other`), a face
  flush with several faces of the other operand, and every curved coplanar pair that overlaps
  only partly are resolved per cell with the §7.1 table (`partial_cell_rule`, spec §7);
- coincident corner vertices of such pairs are welded and duplicate straight edges merged
  (`weld_coincident_vertices`, `weld_duplicate_edges`), cut/coedge pcurves recomputed;
- `split_edges`: a piece that reuses an existing edge now keeps that edge's direction (it was
  always Forward) and gets a pcurve that traces it (it got the parent's, which only worked while
  the polygon was doubled); seam coedges keep their side of the angular chart;
- `pcurve_for_edge_on_face` uses the whole line's domain, consistent with the edge's `t`.
Rejected: giving sphere cuts exact boundary parameters in `plane_ellipse_clipped_cuts` (broke the
sphere box cuts in `test_revolve`); reverted.

Results: planar matrix (all ops, 1e-6..1e6) and curved matrix (1e-3..1e3) pass except the three
documented groups; the revolve xfail `test_partial_tube_cut_flush_with_a_cap_plane` and the L-shaped
flush case pass; cone sweeps pass. Stalls: disc with its centre on the plate's wall (a-b,
intersection: the rim arc is one edge, its middle on the plate's boundary), the disc/plate-edge
case at 1e-3, sphere/torus sweeps cut by a plane through the axis.
Final counts: cargo test 205 passed / 2 ignored; pytest 1860 collected, 0 failures, 35 xfailed,
8 xpassed (non-strict xfails), 1 skipped.

---

# Run 2026-11-26 (2) — b-rep transform of boolean results (`agent/boolean-transform`)

- **Start:** 2026-11-26T14:41:55Z. Budget 6 steps / 14 commits / 3 h.
- **Baseline (main `e63f1b7`):** cargo test 205 passed / 2 ignored; pytest 1860 collected,
  0 failures, 35 xfailed.

### Step 1 — probes and the rule table (done)

`tests/test_boolean_transform.py`: 11 parts (L shape, box minus box, three boxes, cylinder bore,
sphere minus box, box inside a ball (ball faces all removed), revolve with a cut, stadium with a hole,
Steinmetz bicylinder, select_largest, select_closest) x 11 maps (translate, rotate z, oblique, rotate +
translate, uniform scale, scale x, z, xyz, rotate then scale x, mirror x, mirror + rotate), each checked
against |det M| x the part's volume, the mapped bounding box, watertight/manifold, solid and face count; and
against the part built at its place directly where the primitives accept the map (skipped otherwise). Also
a transformed boolean as an operand, a chain of transforms, colors, repr/str. At baseline every cell fails
with `transform of a boolean result is not implemented` (xfail, `KNOWN`).

Primitives today: every reflection errors (`reflected transforms are not supported before Tier 3`,
`a reflected (mirrored) extrusion ...`, and a sphere under `scale(-1, 1, 1)` is called non-uniform);
only a double reflection (a rotation by pi) works. The b-rep transform will make a mirror a similarity for
sphere/cone/torus/planes/cylinder; for primitives a mirror is `R · (primitive built at R·M)` with the
world reflection `R` (Step 4).

`spec/geometry.md` section 5 is rewritten as the rule table (surface, curve, pcurve remap, sense,
tolerance, named errors).

### Steps 2-5 — rule table, b-rep transform, non-uniform and mirror, scale and patterns (done)

- `geom.rs`: `AffineInfo`, `UvRemap`, `sense_flips`, `Surface::transformed(_in)`, `Curve3::transformed`,
  `Ellipse3`/`SsiCurve3`/`NumericCurve::transformed`, `Curve2::transformed`, `Profile2::mapped`,
  `AxisFrame`; unit tests pointwise against `M S(u, v)` for every kind and a set of maps, the sense rule
  checked against the normals.
- `src/transform.rs`: `Context::transform_set`; the Boolean and Select arms of `compile_node_uncached` compile
  in the identity frame (shared by all placements) and map a clone; primitives under a reflection are the world
  mirror applied to the primitive built at `R * xform`.
- Surprises: a Plane's frame is orthonormal so its uv remap carries the (shear) scale; seam coedges of
  closed profiles needed `u` continuity for wall pcurves (`SsiPcurve2`, `NumericPcurve2` on `ArcWall` /
  `EllipseWall`); a `NumericPcurve2`'s `u_shift` is a property of the face's side of the chart and follows a
  reversal of `u`; the closest-point correction of a numeric curve is only good to ~1e-5 on an elliptic wall,
  so that combination is refused.
- Results: 11 parts x 11 maps, all exact or a named error: rigid, uniform, mirror and axis-aligned non-uniform
  maps for planar/cylinder/extrusion/revolve parts; named errors for a sphere left in the result, a shear of a
  circle's frame (rotation then scale), a stretched Steinmetz curve. Cases the b-rep route does that the
  leaf route cannot: `scale(intersection(sphere, box inside))`. Cases the leaf route does that the b-rep
  route cannot: rotation followed by a non-uniform scale of circles/cylinders (the parameter shift).
- Pattern of 12 engraved cubes on a circle: 0.12 s by b-rep transform, 0.67 s engraving each in place.
- Final counts: cargo test 213 passed / 2 ignored; pytest 2173 collected, 0 failures, 35 xfailed,
  8 xpassed, 46 skipped (oracle cannot take the map / named-error cells).

---

# Run 2026-11-26 (3) — STEP export (`agent/step-export`)

- **Start:** 2026-11-26T15:30:12Z. Budget 6 steps / 14 commits / 3 h.
- **Baseline (main `1648b3c`):** cargo test 213 passed / 2 ignored; pytest 2173 collected, 0 failures,
  35 xfailed, 46 skipped.

### Step 1 — reader and probes (done)

- `tests/step_reader.py`: a Part-21 parser (header, data section, complex entities, typed values) and an AP242 B-rep
  checker: references resolve, units, closed loops (with orientation flags), closed shells (each edge used twice,
  once per direction), edge samples and vertices on their curve and both faces' surfaces, the outward-normal check
  per face (the outer loop's vector area against the average of the surface normals times `same_sense`),
  planar volume by the divergence theorem, and agreement with the kernel (face count, per-kind counts, solid count,
  bounding box). Geometry evaluated: points, lines, circles, ellipses, B-splines (de Boor), planes, cylinders,
  cones, spheres, tori, linear extrusions of conics/B-splines.
- `tests/test_step_export.py`: the reader accepts a hand-written AP242 unit cube and rejects an open shell, a
  vertex off its surface and a dangling reference; the probe corpus (22 parts: every primitive, extruded
  line/arc/ellipse/Bezier outlines, a glyph, revolves incl. torus and partial sweeps, bore, sphere minus box,
  two solids, a void, the engraved die, mirrored, stretched, rotated boolean), the named-error case (Steinmetz),
  and the header test are xfail until Step 3.
- Independent gate: `cadquery-ocp` installs in a throwaway venv but cannot import (no `libGL.so.1`, no root, no
  apt lists); installing another package (`gmsh`) to get an OpenCascade reader was refused by the permission
  classifier and was not pursued. So the OCP gate is unavailable here; the manual FreeCAD procedure goes in
  `notes/step-validation.md`.

### Steps 2-5 — writer, topology, colors, units, validation (done)

- `src/step.rs`: the writer (allocator, `step_real` with a `.` or exponent, header, AP242 product structure,
  units and uncertainty, geometry, topology, styled items) and `Node.export_step(path, units="mm", name=None)`.
  Mapping in `spec/meshing-export.md` §6.4. `same_sense` is computed per face from the STEP surface's natural
  normal against the outward normal at a boundary point; degenerate pole/apex edges are not written; a pole
  cap is a `VERTEX_LOOP`; inner shells are written inside out with bounds `.F.` and `ORIENTED_CLOSED_SHELL(.F.)`.
- Everything in the corpus (28 parts x scales 1, 1e-3, 1e3) passed the reader at the first or second try; the
  failures on the way were test-building mistakes (an engraving of three faces hits an old kernel limitation,
  two path constructions), and the reader's own bugs (a void shell's argument position, a simple versus complex
  B-spline form, the vertex-on-surface check, bound orientation `.F.`).
- Findings: no exporter bug showed up in the in-repo reader; the real risk is conventions a real CAD kernel is
  stricter about (see `notes/step-validation.md`), which could not be tested here.
- Final counts: cargo test 218 passed / 2 ignored; pytest 2279 collected, 0 failures, 35 xfailed, 8 xpassed,
  46 skipped; fmt and clippy clean.

---

# Run 2026-11-26 (4) — gap close-out (`agent/gap-closeout`)

- **Start:** 2026-11-26T16:52:43Z. Budget 6 steps / 14 commits / 3 h.
- **Baseline (main `abfabec`):** cargo test 218 passed / 2 ignored; pytest 2279 collected, 0 failures,
  35 xfailed, 8 xpassed, 46 skipped.

### Step 1 — probes and diagnosis

New tests: `test_rotate_then_stretch_a_boolean_result` (3 parts x 4 rotate-then-scale maps x 3 scales, xfail:
needs the conic parameter shift), `test_a_boss_centred_on_the_plate_edge` (3 pairs x 4 ops x 3 scales),
`test_sweeps_cut_through_the_axis_at_other_angles` (tube/cone/sphere/torus x 4 cutters x 4 sweeps).

Diagnosis:
- **Item 2, the disc centred on the wall.** `edge_face_intersections` looked for a sign change of the
  signed distance between consecutive samples (`prev * val < 0`). A half circle crossing a plane exactly at
  its middle sample (the disc's centre on the plane) has `val == 0` there, so neither side changes sign and
  the rim arc was never split at the wall; the plate's top got no cut. Fix: count a zero sample as a crossing
  once, when the nearest non-zero samples on its two sides differ in sign (a touch, or an edge lying in the
  plane, is not a crossing — the first version of the fix pushed every sample of an edge lying in the plane and
  produced a silently wrong torus sweep). Same root cause for the 1e-3 plate-edge failures. All eight
  `KNOWN` cells now pass.
- **Item 3, sweeps through the axis:** matrix at other angles shows the failures are not limited to sphere and
  torus: the cone fails too (cone x>0 at pi, x<0 at pi / 1.5 pi / 1.83 pi); the tube passes everywhere.
  Cone `x<0`: `plane_cone_apex_lines` creates a cut for the generator at `u = 3 pi / 2`, outside the face's
  `u` range `[0, pi]` (the clipping near the apex collapses the uv chart, so a spurious short interval counts
  as inside): "cut pcurve leaves its face uv domain". Sphere/torus: see the Step 4 notes.

### Steps 2-5 — conic shift, disc on the wall, sweeps (done)

- **Item 1, conic parameter shift (Step 2).** `principal_axes3/2`; `Ellipse3`, `SsiCurve3`, `Curve3::transformed_shifted`
  return the shift of the edge parameter; `Profile2::mapped`, the cylinder rule (elliptic `Extrusion` with profile
  range `[shift, 2 pi + shift]`) and `UvRemap::e` carry it to surfaces; `Curve2::transformed(.., shift)` re-phases
  lines, arcs and ellipses and rebuilds projected pcurves; `transform_set` moves the edges' `t0`, `t1` and keys the
  pcurves by shift. Results: the four `rotate-then-scale-x` cells (cylinder bore, stadium with a hole, revolve) and the
  direct tests, with a mirror, at 3 scales are exact; the Steinmetz curve stays a named error. One cell
  (revolve-with-a-cut, rz 0.5, scale 1000 exactly; 999 and 1001 pass) fails in the mesher's loop self-intersection check.
- **Item 2, the disc on the wall (Step 3):** a zero sample of `edge_face_intersections` (see the diagnosis above).
  Fixed in one function; also fixed the 1e-3 variants (no absolute tolerance was involved).
- **Item 3, sweeps through the axis (Step 4).** The 80-cell matrix at other angles found three independent causes besides
  the pole: (a) `AInB` / `BInA` curved pairs skipped the larger face whole, losing the part of a cutter face that crosses the
  rest of the solid (cap flush with the cutter plane; the earlier "cut meridian does not meet the edges" was this) — now
  `remainder_inside_other` sends such pairs to the cell rule; (b) a cone cut by a plane through its axis created a
  spurious short cut for a generator outside the face's angular range (the uv chart collapses at the apex): generators are
  filtered by the face's `u` range and given the branch the face lives on; (c) a sphere section through a pole ended a
  few clip steps short of it: `snap_to_sphere_pole` (only when the pole is a vertex of the face); and a cut on an existing
  segment now prefers the edge a face of either operand uses (a revolve leaves unused duplicates of the axis edge).
  Exact sphere break parameters (the stalled attempt of the previous run) were not needed.
- **A silent wrong volume found on the way (pre-existing):** a torus (and a frustum) swept by an angle in (pi/2, pi) or
  (3 pi/2, 2 pi) meshed with a volume off by up to 50% while watertight and manifold. The two rims have different radii,
  `sample_curve` gives the larger circle more segments, `try_mesh_curved_patch` needs equal counts on both rows and fell
  back to the generic path (60k triangles, wrong). `sample_edges` now gives coaxial arcs over the same range the same count.
  Test: `test_partial_sweep_volumes_do_not_depend_on_the_angle` (10 angles, torus and frustum).
- Step 5: the STEP corpus gained four parts (rotated-stretched bore, half-disc notch, sphere and torus sweeps cut through the
  axis) and passes the reader at 3 scales.
- Stall: cone and sphere at 1.83 pi cut by `x<0` leave two wedges that touch along the axis; the axis edge then has four
  coedges (non-manifold), xfail with that reason.
- Final counts: cargo test 222 passed / 2 ignored; pytest 2448 collected, 0 failures, 22 xfailed (35 at the baseline), 8 xpassed,
  42 skipped; fmt and clippy clean.
