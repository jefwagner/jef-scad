# Approval status

**Approved**
2026-10-20 16:54 local time
jef

Proposed branch: `agent/run-2026-10-20`, cut from `main` after the run-7 merge.
Proposed spend cap: **$6.00** for this session, with freeze/stop thresholds below.
The cap and branch are proposals; do not start work until jef approves this
file and confirms both.

Read `notes/unsupervised-2026-10-20.md` (run-7 summary and next steps),
`notes/run-status.md`, and `notes/design-decisions.md` first. The spec is
normative; these notes record state and decisions.

---

# Goal

Re-earn Tier 2 on exact curved surfaces, then add the numeric curved–curved SSI:

1. **Analytic plane–curved SSI.** Plane × cylinder, plane × cone, and plane ×
   sphere intersections as exact `SsiKind::Ellipse` / `Line` curves, with
   pcurves on both incident faces.
2. **Curved-face splitting and coincident logic.** Split curved faces with the
   analytic SSI, extend the §7.1/§7.3 coincident pass to curved surfaces, and
   re-enable the seven strict `xfail`s. Tier 2 must be green again on exact
   surfaces.
3. **Curved–curved numeric SSI.** Implement `geometry.md` §6.1 for surface pairs
   outside the analytic table, with no polyline fallback.

The ordering matters: analytic SSI needs the exact curve taxonomy; splitting
needs analytic SSI; the numeric marcher is only useful once the boolean pipeline
can consume a general curved edge.

# Starting state

- `/workspace`, devcontainer, `main` at the run-7 merge commit. The run-8 branch
  is cut from `main`.
- `cargo test`: 75 passed, 0 failed, 0 ignored. `pytest`: 60 passed, 7 strict
  `xfail`s. fmt clean; clippy warning-free. Experiment spend to date ≈ **$5.68**.
- Exact builders are landed: `Surface::{Cylinder, Cone, Sphere}` b-rep faces,
  the §4.3 standard patch grid, curved PIS/raycast, and seam-aware
  `project_to_surface`.
- Any boolean with an exact curved operand currently returns `Unsupported`
  immediately. The seven strict xfails are:
  `test_cube_minus_cylinder_at_top_face`,
  `test_cube_minus_cylinder_interior`, `test_cylinder_cut_in_two`,
  `test_cylinder_union_cube_intersection`, `test_select_contains_picks_component`,
  `test_select_contains_disjoint_returns_empty`, `test_select_closest_to`.
- `Curve3` currently has only `Line`, `Arc`, `Quad`, `Cubic`. The `SsiCurve3`,
  `SsiKind`, `Ellipse3`, and `NumericSsi` types in the spec are not implemented.

# Required reading

1. `notes/unsupervised-2026-10-20.md` — run-7 state, decisions, next steps.
2. `notes/run-status.md` — full test and spend ledger.
3. `notes/design-decisions.md` — exact primitive topology, pole edge, standard
   patch grid, deterministic boolean maps.
4. `spec/geometry.md`:
   - §2.2 3D curves, §2.3 curve-global `t`, §3.2–3.4 surface parameters;
   - §4 pcurves, §5 transforms, §6 curve taxonomy, §6.1 numeric SSI;
   - §7 tolerance and `ref_scale` conventions.
5. `spec/boolean-ops.md`:
   - §2 the phase pipeline;
   - §3.2 the analytic pair table, plane–cylinder/cone/sphere formulas, and the
     exactness rule (the edge stays exact; only an unauthored pcurve is sampled);
   - §3.3 edge–face and edge–edge intersection points;
   - §4 curved-face splitting and §4.1–§4.3 uv arrangement/cycles;
   - §7.1/§7.3/§7.4 coincident rules and the patch identity table;
   - §10 PIS and §11 degeneracy policy.
6. `spec/meshing-export.md` §3 (boundary sampling and degenerate edges) and
   §4.3 (standard patch grid, seams, dihedral features).
7. `spec/acceptance.md` §8 (M5 curved acceptance) and §11 (tier declaration).
8. `spec/python-api.md` for the authoring API and convention.
9. `src/geom.rs`, `src/brep.rs`, `src/boolean.rs`, `src/patch.rs`,
   `src/mesher.rs`, `src/pis.rs`, `src/raycast.rs`.

# Work plan

## Step 1 — curve taxonomy and analytic plane–curved SSI

- Add `Curve3::SsiCurve(SsiCurve3)` per `geometry.md` §6:
  - `SsiKind::{Line, Ellipse, ...}` with `Line3` and `Ellipse3` variants;
  - `Ellipse3 { center, normal, ref_dir, a, b }`, parameterized by eccentric
    anomaly `center + a·cos t·ref_dir + b·sin t·(normal × ref_dir)`;
  - `eval`, `dt`, `bbox`, `closest_point`, `domain`, `split`, `reversed` on the
    new curve, with deterministic evaluation. `a == b` is a circle.
- **Plane × cylinder.** For `|n·axis| > angular_tolerance`, derive the conic
  from the plane section of the cylinder. Perpendicular plane → circle;
  otherwise ellipse. Emit `SsiKind::Ellipse` with the domain clipped to the
  face's `u` range. The plane-side pcurve is the same conic in the plane frame.
  The cylinder-side pcurve is the sinusoid `v(u)` from §3.2; the **edge stays
  exact**, only that pcurve is sampled with chord error bounded by
  `eps_rel · ref_scale`. The parallel/tangent `|n·axis| ≈ 0` case may return
  `Unsupported` for the two-ruling-line case, but must not invent a polyline.
- **Plane × sphere.** Emit `SsiKind::Ellipse` with `a == b` when
  `|d − n·c| < r`; empty when `>`; exact tangency is a single-point degeneracy,
  not a curve. The plane-side pcurve is exact; the sphere-side pcurve may be
  sampled.
- **Plane × cone.** Use the `v(u) = d' / (1 + m·cos(u − φ))` form from §3.2.
  Emit an `Ellipse` only when the denominator has no zero over the clipped range;
  parabola/hyperbola and apex cases return `Unsupported` or a documented
  degeneracy, never a chord chain.
- Extend edge–face/edge–edge intersection points to curved faces so SSI
  endpoints and face-boundary crossings are topologically exact. Reuse existing
  vertices/edges; do not duplicate a split edge.
- Keep the boolean early `Unsupported` gate until Step 2 can consume the new
  curves, or replace it with a narrower gate that names the exact unsupported
  surface pair.

**Acceptance (Rust tier (a)):**

- Plane perpendicular to a cylinder → circle with radius `r`, correct center,
  normal and plane/cylinder pcurve round-trips.
- Tilted plane × cylinder → ellipse with the analytic semi-axes; pcurve samples
  lie on the exact edge within tolerance.
- Plane × sphere → circle; miss → empty; tangency → degeneracy.
- Plane × cone → ellipse in the ellipse case; parabola/hyperbola → `Unsupported`.
- The exact edge has no polyline representation; only sampled pcurves are
  allowed, with chord error under `eps_rel · ref_scale`.
- No regression in Tier-1 planar extrusion/glyph booleans.

## Step 2 — curved-face splitting, coincident logic, Tier 2 re-earned

- Extend the face-splitting/arrangement path (`build_face_candidates` and the
  cycle/candidate logic) to curved faces. Work in the face's `uv` domain; use
  the exact edge for the new boundary and its pcurves for the arrangement.
  Candidate acceptance still requires an interior uv point inside the original
  face domain.
- Split boundary edges at SSI endpoints and at face-boundary crossings. Preserve
  the two-coedge invariant and reuse existing edges; do not add a weld/repair
  pass.
- Extend Phase 4.5 coincidence from planes to `Surface::{Cylinder, Cone,
  Sphere}`: compare surface parameters within tolerance, compare **outward**
  normals for aligned/anti-aligned, and apply the §7.1 rules. Identical-domain
  copies use the keep-one rule; partial curved-domain algebra is required only
  where the acceptance cases need it, otherwise return a documented
  `Unsupported` rather than guessing. Do not unify coincident geometry across
  solids that remain separate.
- Make classification/shell reassembly handle the new curved edges and split
  faces. PIS/raycast are already exact; test boundary/tangent cases.
- Remove the seven strict `xfail` markers and make all seven cases pass without
  weakening their oracles:
  - cube 20³ − cylinder `r=3` overlapping the top 5 mm (coincident top cap);
  - cube 20³ − cylinder wholly inside;
  - cylinder `r=5,h=20` − block through the middle → two solids;
  - cube ∩ cylinder union/intersection case;
  - the three selection cases built on `_cut_cylinder`.
- Keep `Unsupported` only for genuinely unimplemented surface pairs (parabola/
  hyperbola, and curved–curved until Step 3). Never silently tessellate an
  operand.

**Acceptance:**

- All seven former xfails pass with their original volume, watertightness,
  manifold, solid-count and selection oracles.
- `pytest` has no curved-CSG xfails left; Tier 2 per `acceptance.md` §8 is
  re-earned on exact surfaces.
- Planar and glyph acceptance cases remain green; no tessellated builder returns.
- Curved meshes remain watertight and within deflection after splitting.

## Step 3 — curved–curved numeric SSI

- Implement `NumericSsi` per `geometry.md` §6.1:
  - surface pair, seed, seed direction, closed flag, cached nodes;
  - march in 3D by arc length with tangent `normalize(n_a × n_b)`;
  - correct every step by Newton until the point is within
    `eps_rel · ref_scale` of both surfaces;
  - terminate on a face-boundary crossing, a singular point, or return to the
    seed; cache nodes so `eval` is deterministic.
- Seeds come from the existing edge–face intersection points, face-boundary
  sampling, and silhouette points. A numeric SSI without a seed is undefined;
  report that rather than guessing.
- Degeneracy: if `|n_a × n_b| < angular_tolerance` (tangency, cone apex, sphere
  pole), report a degeneracy; never guess a tangent.
- Add `Curve3::SsiCurve(Numeric)` evaluation, `dt`, `bbox`, `closest_point`, and
  pcurves by projection onto each surface. No polyline fallback for a
  curved–curved pair.
- Wire the numeric curve into the same splitting/arrangement path from Step 2.
  Cover at least one curved–curved case, e.g. cylinder × cylinder, plus a miss
  and a tangency/degeneracy case. If a full boolean case is too large for the
  budget, land the marcher and its standalone tests, record the remaining
  wiring, and report it honestly.

**Acceptance:**

- Numeric marcher unit tests: correct seed, deterministic cached nodes, both
  surface residuals under tolerance, closed/open termination, tangency
  degeneracy, no seed → degeneracy.
- At least one curved–curved SSI curve round-trips through both surface
  projections and is consumed by a split face (or the blocking wiring is named).
- No polyline SSI is produced for a curved–curved pair.

# Acceptance (definition of done)

- Step 1 and Step 2 acceptance green; Tier 2 re-earned on exact surfaces.
- Step 3 landed as far as the budget allows, with its tests and an honest record
  of any unwired boolean path.
- `cargo test` green with **zero ignored**; `pytest` green with **no curved-CSG
  xfails**. Any remaining xfail must be a new, explicitly justified unsupported
  case, not a weakened former acceptance test.
- No tessellated builder or polyline SSI edge. Only pcurves may be sampled, with
  the spec's chord-error bound.
- `cargo fmt --check` clean; `cargo clippy --all-targets` warning-free.

# Tier declaration

- Target: **Tier 2 re-earned on exact surfaces.** Report Tier 2 only when all
  seven former curved xfails pass and the planar/contact cases remain green.
- Numeric SSI is a Tier-3 enabler. Landing it does not by itself justify Tier 3,
  because M6 (torus, NURBS fallback, deflection sweep) is still absent. Report
  "Tier 3 enabler present, Tier 3 not claimed" if Step 3 lands.
- If Step 1 or Step 2 is incomplete, report **Tier 1.5** and name the missing
  SSI/splitting work; do not claim Tier 2.

# Test contract

- Tier (a) inline Rust tests may be rewritten as internals change. Tier (b)
  `tests/` Python tests may not be weakened, skipped, deleted, or left as
  non-strict xfails.
- Removing an `xfail(strict=True)` is required when its case starts passing;
  keep the original oracle unchanged.
- Oracles: watertightness from triangle incidence, manifold orientation,
  divergence-theorem volume against analytic values, bbox, containment probes,
  and exact pcurve/edge round-trips.
- Ambiguities: choose the simplest option consistent with the cited spec
  sections, record it in `notes/design-decisions.md`, and continue.

# Process guards

- **No tessellation in the b-rep.** An analytic SSI edge stays exact; only an
  unauthored pcurve may be sampled.
- **No polyline SSI** for curved–curved or for parabola/hyperbola. Return
  `Unsupported`/`Degenerate` instead.
- Do not add a weld/repair pass. Do not unify coincident geometry across solids
  that remain separate.
- Every edge-creation path must reuse an existing edge between the same
  vertices; a split must not create a duplicate edge or a third coedge.
- Keep each step in its own commit. Do not change planar/glyph meshes while
  adding curved splitting.
- If the plane–cylinder SSI or the first split face does not validate quickly,
  stop and report the failing edge, surface parameters and pcurve domain rather
  than iterating blindly.
- Do not edit `goal.md` or `AGENTS.md` (except an outright error, noted). Do not
  write `~/wiki/`.

# Budget and stop rules

- Proposed cap **$6.00** this session; use
  `uv run ~/tools/spend.py --cap 6.00` (or `--cap 11.68` if the counter
  continues from ≈$5.68 instead of restarting).
- Check spend after each step.
- At **$4.50** start the summary alongside the current step; start no new step.
- At **$5.00** freeze: finish the current step, consolidate, write the summary.
- At **$5.50** stop feature work: fix only breakage, write, push.
- At **$6.00** or a non-zero `spend.py`, stop immediately and report.

# Non-goals

- Torus, NURBS fallback, M6, STEP, performance work, viewer changes.
- `revolve`, non-uniform-scaled curved surfaces, and reflection transforms.
- Full curved–curved boolean coverage beyond the numeric marcher's tests.
- Curved coincident algebra for arbitrary partial domains if the acceptance
  cases do not require it; document an `Unsupported` instead.
- Do not start M6 or claim Tier 3.

# Stop and report

1. Run the full suite; record exact counts, the tier statement, and the list of
   former xfails now passing.
2. Update `notes/run-status.md`; write `notes/unsupervised-<date>.md` with tier,
   steps completed, what works, what does not, counts, final spend, decisions,
   surprises, and next steps.
3. Commit on the work branch and push it.
4. Email **jefwagner@gmail.com only**, subject
   `[jefscad2] unsupervised run <date>`, same content plus the final spend line,
   via `msmtp -t < summary-email.txt`. If it fails, say so in the committed
   summary and stop.

# First action

Confirm the baseline on the new branch: `cargo test` 75 passed / 0 ignored,
`pytest` 60 passed / 7 xfailed, fmt and clippy clean. Record the starting commit
and spend baseline in `notes/run-status.md`, then begin Step 1 with
`SsiKind::Ellipse` and the plane–cylinder section.
