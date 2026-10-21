# Approval status

**Approved**
2026-10-20 20:37 local time
jef

Continuation on branch `agent/run-2026-10-20` (same branch; do not cut a new
one). Starting commit `bb47adc`. Do not start implementation until jef signs and
dates this file.

Proposed spend cap: **$6.00** this session (cumulative ≈$6.76 at the start).
Summary trigger **$4.50**, freeze **$5.00**, stop **$5.50**.

Read `notes/unsupervised-2026-10-20f.md` (run-12 blocked summary),
`notes/unsupervised-2026-10-20e.md` (loop-split primitive),
`notes/run-status.md`, and the run-10/11/12 entries in
`notes/design-decisions.md` first.

---

# Goal

Replace approximate 3D polyline noding with a canonical **2D uv cut-graph
builder**, then wire open numeric cuts and land the two Steinmetz acceptance
cases.

The prior attempts failed because two crossing numeric arcs were split at
nearest 3D polyline points, producing several slightly different crossing
vertices. The fix is to intersect the face pcurves in uv with the existing
orientation predicates, cluster those crossings into one canonical vertex, and
split each edge exactly once.

# Starting state

- `/workspace`, devcontainer, branch `agent/run-2026-10-20`, tip `bb47adc`.
- `cargo test`: 89 passed, 0 failed, 0 ignored. `pytest`: 68 passed, 0 xfailed.
  fmt clean; clippy warning-free. Spend to date ≈ **$6.76**.
- Closed numeric curved–curved SSI (sphere–sphere lens) is accepted.
- Seam-branch pcurves, boundary-clipped `march_segment`, multi-seed discovery
  and `clip_numeric_to_pair` exist.
- `split_loop_with_cut` exists and is unit-tested for one non-crossing planar
  chord. It is not wired to numeric cuts.
- Open numeric sections still return `Unsupported`. The run-12 3D
  nearest-point noding experiment was reverted.
- The two intersection ellipse branches cross inside a cylinder half-face, so
  the face cut graph is not a set of independent boundary-to-boundary chords.

# Required reading

1. `notes/unsupervised-2026-10-20f.md`, `notes/unsupervised-2026-10-20e.md`.
2. `notes/design-decisions.md` — run-10/11/12 numeric, seam, loop-split and
   noding-failure entries.
3. `spec/geometry.md` §2–§4, §6/§6.1; `spec/boolean-ops.md` §2, §3.2–3.3, §4,
   §7.1/§7.3/§7.4, §10, §11; `spec/meshing-export.md` §3/§4.3;
   `spec/acceptance.md` §8/§11.
4. `src/boolean.rs` (`numeric_ssi_cuts`, `clip_numeric_to_pair`,
   `split_loop_with_cut`, `build_face_candidates`, `Candidate`),
   `src/numeric.rs` (`march_segment`, `NumericCurve`), `src/geom.rs`
   (`NumericPcurve2`), `src/brep.rs` (`check_loops_contiguous`,
   `check_winding`, `check_edge_manifold`).

# Work plan

## Step 1 — canonical uv cut-graph builder (gate)

Build the graph in the face's uv domain, not in 3D:

- For each open numeric cut edge on a face, obtain its pcurve polyline in uv
  (seam branch already selected by `u_shift`).
- Intersect every pair of cut segments with `orient2d` and segment-parameter
  interpolation, including boundary/seam crossings. Use a deterministic
  tolerance derived from the face uv bbox.
- **Cluster** crossings within tolerance into one canonical vertex. Correct the
  canonical point to both surfaces once; all incident edge splits use that
  same point/vertex.
- Split each cut edge at its canonical intersection parameters (including
  boundary endpoints), create sub-edges with pcurves, and **discard zero-length
  pieces**. Reuse existing vertices/edges; do not create duplicate endpoints.
- Return a planar noded graph: face boundary cycle plus cut edges meeting only
  at vertices.

**Gate test (do this before numeric wiring):** a planar rectangular face with
two crossing chords. After noding there is exactly one shared crossing vertex,
four regions, every cut edge has two opposite coedges, no zero-length edge, and
the region areas sum to the original face. No numeric/Ssi curves are needed for
this test.

**Acceptance:** the crossing-chord gate test is green. If it is not, stop before
touching numeric cuts.

## Step 2 — region extraction and numeric wiring

- Run the boundary-aware half-edge/cycle walk on the noded graph, or explicit
  loop splitting only for non-crossing boundary-to-boundary paths. Do not use
  the failed negative-cycle reinterpretation.
- Feed every extracted region through the existing
  `Candidate` / `sample_region` / `pis::classify_set` pipeline; do not emit
  faces around classification.
- Wire open numeric cuts:
  - split numeric traces at canonical crossings and boundary endpoints;
  - create numeric sub-edges with seam-branch pcurves on both faces;
  - update the face graph, extract regions, classify/emit.
- Closed numeric sections keep the run-9 disk/annulus path. The sphere–sphere
  lens must stay green.
- Preserve the invariants: every edge two coedges after discarded candidates
  are removed, contiguous correctly wound loops, no duplicate edge/vertex, no
  weld/repair pass, no polyline SSI, no tessellation.

**Acceptance:** the Steinmetz cases no longer return `Unsupported`; the noded
graph produces classified regions with the two-coedge invariant.

## Step 3 — Steinmetz acceptance and regression

### Case A — Steinmetz solid

Cylinders radius `1`, length `4`, centered, perpendicular axes (`+z` and `+x`).
Volume `16/3 ≈ 5.333333`, bbox `(-1,-1,-1)..(1,1,1)`, one solid, watertight,
manifold. Python + Rust tests.

### Case B — truncated Steinmetz (open arcs)

A length `1`, centered (`z ∈ [-0.5,0.5]`); B radius `1`, length `4`, axis `+x`.
Volume `3.0976014168`, bbox `(-1,-1,-0.5)..(1,1,0.5)`, one solid, watertight,
manifold; numeric arcs terminate on A's cap rims.

Keep the sphere–sphere numeric lens and all prior Tier-1/1.5/2 tests green.

# Definition of done

- Step 1–3 acceptance green; the crossing-chord gate test is committed before
  numeric wiring.
- Both Steinmetz tests are ordinary passing tests (no xfail/skip).
- `cargo test` green with zero ignored; `pytest` green with zero xfailed.
- Every edge has two oppositely oriented coedges; no zero-length/duplicate
  edges; loops contiguous and correctly wound; no weld/repair; no polyline SSI;
  no tessellation.
- fmt clean; clippy warning-free.

# Tier declaration

**Tier 2 retained.** Completing open/seam numeric SSI is a Tier-3 enabler.
Tier 3 is not claimed (M6 absent). Report "Tier 3 enabler present, Tier 3 not
claimed".

# Test contract

- Tier (a) Rust tests may be rewritten as internals change. Tier (b) Python
  tests may not be weakened, skipped or deleted.
- Oracles: watertightness, manifold orientation, divergence-theorem volume,
  bbox, solid count, containment, loop/edge invariants, pcurve/edge
  round-trips.
- Ambiguities: choose the simplest option consistent with the cited spec,
  record it in `notes/design-decisions.md`, and continue.

# Process guards

- **2D uv intersections, not approximate 3D nearest points.** Canonicalize each
  crossing before splitting.
- **Gate before wiring.** The planar two-crossing-chords test must pass before
  any numeric cut is enabled.
- **No negative-cycle reinterpretation.** Use a proper noded graph or explicit
  loop splitting.
- **No tessellation/polyline.** Numeric edges stay exact through cached nodes;
  only pcurves project.
- No weld/repair pass; every edge two coedges.
- Keep each step in its own commit. Do not change planar/glyph meshes while
  adding open numeric splits.
- If the crossing gate test fails, stop and report the uv crossing parameters
  and edge ids rather than iterating blindly.
- Do not edit `goal.md` or `AGENTS.md` (except an outright error, noted).

# Non-goals

- Tangential/overlapping cut segments beyond a clean canonical crossing.
- Holes with open cuts; multiple shells from one cut.
- Curved coincident partial-domain algebra.
- Torus, NURBS, M6, STEP, viewer/performance work.
- Merging `agent/run-2026-10-20` to `main`; that remains the later plan-mode
  step.

# Budget and stop rules

- Cap **$6.00**; use `uv run ~/tools/spend.py --cap 6.00` (or `--cap 12.76` if
  the counter continues from ≈$6.76).
- Check spend after each step.
- At **$4.50** start the summary alongside the current step; start no new step.
- At **$5.00** freeze; at **$5.50** stop feature work; at **$6.00** or non-zero
  `spend.py`, stop immediately.

# Stop and report

1. Full suite counts, tier statement, crossing-gate and both Steinmetz statuses.
2. Update `notes/run-status.md`; write `notes/unsupervised-<date>.md` with tier,
   steps, works/does-not-work, counts, spend, decisions, surprises, next steps.
3. Commit on `agent/run-2026-10-20`, push. Do not merge to `main`.
4. Email jefwagner@gmail.com with subject `[jefscad2] unsupervised run <date>`,
   same content plus final spend.

# First action

Confirm the baseline: `cargo test` 89 passed / 0 ignored, `pytest` 68 passed /
0 xfailed, fmt/clippy clean. Record start commit and spend in
`notes/run-status.md`, then write the planar two-crossing-chords uv-node gate
test before touching numeric integration.
