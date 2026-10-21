# Approval status

**Approved**
2026-10-20 20:42 local time
jef

Continuation on branch `agent/run-2026-10-20` (same branch; do not cut a new
one). Starting commit `df017dd`. Do not start implementation until jef signs and
dates this file.

Proposed spend cap: **$6.00** this session (cumulative ≈$6.76 at the start).
Summary trigger **$4.50**, freeze **$5.00**, stop **$5.50**.

Read `notes/unsupervised-2026-10-20g.md` (run-13 gate),
`notes/unsupervised-2026-10-20f.md` (3D noding failure),
`notes/unsupervised-2026-10-20e.md` (loop-split primitive),
`notes/run-status.md`, and the run-10/11/12/13 entries in
`notes/design-decisions.md` first.

---

# Goal

Land the two Steinmetz acceptance cases by bridging the proven uv node pass to
the b-rep cut edges, then extracting and classifying the noded regions.

This run does **not** revisit the numeric marcher or the uv noding algorithm.
The node pass is settled: canonical 2D uv crossings, one shared point per
crossing, zero-length pieces removed. The missing step is carrying canonical
crossing IDs back to 3D numeric sub-edges/pcurves and making the face-region
extraction consume that graph.

# Starting state

- `/workspace`, devcontainer, branch `agent/run-2026-10-20`, tip `df017dd`.
- `cargo test`: 90 passed, 0 failed, 0 ignored. `pytest`: 68 passed, 0 xfailed.
  fmt clean; clippy warning-free. Spend to date ≈ **$6.76**.
- Closed numeric curved–curved SSI (sphere–sphere lens) is accepted.
- Seam-branch pcurves, boundary-clipped `march_segment`, multi-seed discovery
  and `clip_numeric_to_pair` exist.
- `split_loop_with_cut` handles one non-crossing planar chord and is
  unit-tested.
- `uv_intersection` / `node_uv_segments` canonicalize crossing uv segments; the
  planar rectangle-with-two-chords gate passes (one crossing, 8 noded edges,
  four interior regions by Euler count).
- Open numeric sections still return `Unsupported`; the two Steinmetz cases are
  not green.

# Required reading

1. `notes/unsupervised-2026-10-20g.md`, `notes/unsupervised-2026-10-20f.md`,
   `notes/unsupervised-2026-10-20e.md`.
2. `notes/design-decisions.md` — run-10/11/12/13 seam, loop-split and noding
   entries.
3. `spec/geometry.md` §2–§4, §6/§6.1; `spec/boolean-ops.md` §2, §3.2–3.3, §4,
   §7.1/§7.3/§7.4, §10, §11; `spec/meshing-export.md` §3/§4.3;
   `spec/acceptance.md` §8/§11.
4. `src/boolean.rs` (`uv_intersection`, `node_uv_segments`,
   `split_loop_with_cut`, `numeric_ssi_cuts`, `clip_numeric_to_pair`,
   `build_face_candidates`, `Candidate`), `src/numeric.rs`,
   `src/geom.rs` (`NumericPcurve2`), `src/brep.rs` (loop/winding invariants).

# Work plan

## Step 1 — uv crossing IDs back to b-rep cut edges

- Give each open numeric cut edge a uv segment plus its face, `EdgeId`,
  `NumericCurve` and pcurve.
- Run the existing `node_uv_segments` on those segments. For every canonical
  crossing, map the segment parameter back to the numeric curve parameter and
  record one shared `Point3` (corrected to both surfaces once).
- Split the numeric 3D curves and pcurves at those parameters, create the
  sub-edges with seam-branch pcurves, and attach the same canonical vertex to
  every incident sub-edge. Drop zero-length pieces.
- Split boundary edges at trace endpoints and reuse the resulting vertex.
- The result is a clean noded graph: boundary cycle plus cut edges meeting only
  at vertices, one edge per vertex pair, no duplicates.

**Acceptance:** a Rust unit test with two synthetic crossing numeric cut edges
splits both at one shared vertex; the four resulting sub-edges have correct
pcurve endpoints, no zero-length edge, and the crossing vertex is shared.

## Step 2 — region extraction gate on the planar X

- Extend the two-crossing-chords gate to run through the actual face-region
  path (arrangement or explicit planar face walk), not just the Euler count.
- Require four region candidates, each with a contiguous loop, correct winding,
  and every cut edge appearing exactly twice with opposite orientation. Feed
  them through `sample_region` / `pis::classify_set` as the boolean does.
- If the arrangement still treats a noded path as a bridge, use an explicit
  planar face walk. Do not reintroduce negative-cycle reinterpretation.
- This gate must pass before any numeric cut is enabled.

**Acceptance:** the planar X produces four classified candidates and the
two-coedge/winding invariants hold.

## Step 3 — numeric wiring and Steinmetz acceptance

- Enable open numeric cuts in `numeric_ssi_cuts`: build the noded graph from
  Step 1, extract/classify regions from Step 2, and feed the existing
  `Candidate`/classification/emission pipeline. Closed numeric sections keep the
  run-9 disk/annulus path.
- Keep the sphere–sphere numeric lens green.
- Case A: cylinders radius `1`, length `4`, centered, perpendicular axes
  (`+z`, `+x`) → volume `16/3 ≈ 5.333333`, bbox
  `(-1,-1,-1)..(1,1,1)`, one solid, watertight, manifold.
- Case B: A length `1`, centered (`z ∈ [-0.5,0.5]`), B radius `1`, length `4`,
  axis `+x` → volume `3.0976014168`, bbox `(-1,-1,-0.5)..(1,1,0.5)`, one solid,
  watertight, manifold; open arcs terminate on A's cap rims.
- Python and Rust acceptance tests; no xfail/skip.

# Definition of done

- Step 1–3 acceptance green.
- `cargo test` green with zero ignored; `pytest` green with zero xfailed.
- Every edge has two oppositely oriented coedges; no zero-length/duplicate
  edges; loops contiguous and correctly wound; no weld/repair; no polyline SSI;
  no tessellation.
- All prior Tier-1/1.5/2 tests, including the sphere–sphere numeric lens,
  remain green.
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
- Ambiguities: simplest option consistent with the spec; record in
  `notes/design-decisions.md` and continue.

# Process guards

- **One canonical vertex per uv crossing.** No duplicate crossing vertices and
  no zero-length sub-edge.
- **Gate the arrangement before numeric wiring.** The planar X must produce four
  classified candidates first.
- **No negative-cycle reinterpretation.** Fix the graph/embedding or use an
  explicit planar face walk.
- **No tessellation/polyline.** Numeric edges stay exact through cached nodes;
  only pcurves project.
- No weld/repair pass; every edge two coedges.
- Keep each step in its own commit. Do not change planar/glyph meshes while
  adding open numeric splits.
- If the crossing-id bridge or planar X gate fails, stop and report the
  crossing parameters, edge ids and uv points rather than iterating blindly.
- Do not edit `goal.md` or `AGENTS.md` (except an outright error, noted).

# Non-goals

- Revisiting the numeric marcher or the uv noding algorithm.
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
- At **$5.00** freeze; at **$5.50** stop feature work; at **$6.00** or a
  non-zero `spend.py`, stop immediately.

# Stop and report

1. Full suite counts, tier statement, crossing-id/planar-X gate and both
   Steinmetz statuses.
2. Update `notes/run-status.md`; write `notes/unsupervised-<date>.md` with tier,
   steps, works/does-not-work, counts, spend, decisions, surprises, next steps.
3. Commit on `agent/run-2026-10-20`, push. Do not merge to `main`.
4. Email jefwagner@gmail.com with subject `[jefscad2] unsupervised run <date>`,
   same content plus final spend.

# First action

Confirm the baseline: `cargo test` 90 passed / 0 ignored, `pytest` 68 passed /
0 xfailed, fmt/clippy clean. Record start commit and spend in
`notes/run-status.md`, then write the two-crossing numeric-cut-edge bridge test
before touching the face-region path.
