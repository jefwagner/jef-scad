# Approval status

**Approved**
2026-10-20 19:50 local time
jef

Continuation on branch `agent/run-2026-10-20` (same branch; do not cut a new
one). Starting commit `58d88c2`. Do not start implementation until jef signs and
dates this file.

Proposed spend cap: **$6.00** this session (cumulative ≈$6.75 at the start).
Summary trigger **$4.50**, freeze **$5.00**, stop **$5.50**.

Read `notes/unsupervised-2026-10-20e.md` (run-11 partial summary),
`notes/unsupervised-2026-10-20d.md` (run-10 arrangement blocker),
`notes/run-status.md`, and the run-10/11 entries in
`notes/design-decisions.md` first.

---

# Goal

Land the two Steinmetz numeric acceptance cases by completing the open-cut
pipeline. The loop-split primitive exists; the missing piece is **noding the
open cut graph before splitting**. The two intersection ellipse branches cross
inside a cylinder half-face, so a sequence of independent boundary-to-boundary
chords is not a planar subdivision. Each crossing must become a shared vertex
and each numeric path must be split there before faces are extracted.

This is the final numeric-SSI wiring step, not a new marcher.

# Starting state

- `/workspace`, devcontainer, branch `agent/run-2026-10-20`, tip `58d88c2`.
- `cargo test`: 89 passed, 0 failed, 0 ignored. `pytest`: 68 passed, 0 xfailed.
  fmt clean; clippy warning-free. Spend to date ≈ **$6.75**.
- Closed numeric curved–curved SSI is accepted (sphere–sphere lens).
- Seam-branch pcurves (`NumericPcurve2::u_shift`), boundary-clipped
  `numeric::march_segment`, multi-seed discovery and `clip_numeric_to_pair`
  exist. Open numeric segments are gated with `Unsupported`.
- `split_loop_with_cut` exists and is unit-tested on a single non-crossing
  chord. It is not wired to numeric cuts.
- The run-10 failure was the uv arrangement producing a figure-eight cycle for
  two open cuts. The cause is now understood: the two numeric arcs cross in the
  face and were never noded at the crossing.

# Required reading

1. `notes/unsupervised-2026-10-20e.md`, `notes/unsupervised-2026-10-20d.md`.
2. `notes/design-decisions.md` — run 10 seam/boundary and run 11 loop-split
   entries.
3. `spec/geometry.md` §2–§4, §6/§6.1; `spec/boolean-ops.md` §2, §3.2–3.3, §4,
   §7.1/§7.3/§7.4, §10, §11; `spec/meshing-export.md` §3/§4.3;
   `spec/acceptance.md` §8/§11.
4. `src/boolean.rs` (`numeric_ssi_cuts`, `clip_numeric_to_pair`,
   `split_loop_with_cut`, `build_face_candidates`, `Candidate`),
   `src/numeric.rs` (`march_segment`, `NumericCurve`), `src/brep.rs`
   (`check_loops_contiguous`, `check_winding`, `check_edge_manifold`).

# Work plan

## Step 1 — node the open cut graph

Add a per-face cut-graph builder for open numeric arcs:

- Each open numeric trace is a sequence of numeric edges (currently created
  from the clipped segments). Compute intersections **in the face's uv domain**
  between every pair of cut edges, including segment/segment crossings and
  crossings with seam/boundary edges.
- Split the numeric 3D curves at the crossing parameters, create one shared
  vertex per crossing, and create sub-edges with projected pcurves. The edge
  stays exact; only the pcurve projection is used in uv. Deduplicate crossings
  within tolerance and reuse existing vertices/edges.
- Split boundary edges at trace endpoints and at boundary crossings, reusing
  the split vertex on both incident faces.
- The result is a **planar noded graph** for the face: boundary cycle + cut
  edges meeting only at vertices.

Planar unit test first: a rectangular face with two crossing chords. After
noding, the chords meet at one shared vertex, four region candidates exist, the
cut edges have two coedges with opposite orientation, and the area sum equals
the original face. Do this without numeric curves.

**Acceptance:** two crossing chords produce a noded graph with a shared crossing
vertex and four valid regions; no duplicate edges/vertices.

## Step 2 — extract regions and wire numeric cuts

- Reuse/repair the face-region extraction on the noded graph. Prefer the
  existing halfedge/cycle arrangement now that crossings are vertices; if a
  boundary-aware issue remains, use `split_loop_with_cut` on non-crossing
  boundary-to-boundary paths and then handle the remaining regions, but do not
  reintroduce negative-cycle reinterpretation.
- Wire `numeric_ssi_cuts` to create open cut edges and collect them per face,
  node the graph (Step 1), extract regions, and feed the resulting loops through
  the existing `Candidate` / `sample_region` / `pis::classify_set` pipeline.
- Preserve seam-branch pcurves (`u_shift`) and boundary vertex identity. Every
  numeric cut edge must end with exactly two coedges after discarded candidates
  are removed.
- Closed numeric sections keep the run-9 disk/annulus path.
- If a path has an unresolved self-intersection or an unknown crossing type,
  return `Unsupported`/`Degenerate`, never a broken shell or polyline.

**Acceptance:** the open numeric cut graph is noded, regions are classified,
and the boolean no longer returns `Unsupported` for the Steinmetz cases.

## Step 3 — Steinmetz acceptance and regression

### Case A — Steinmetz solid

Cylinders radius `1`, length `4`, centered, perpendicular axes (`+z` and `+x`).
Volume `16/3 ≈ 5.333333`, bbox `(-1,-1,-1)..(1,1,1)`, one solid, watertight,
manifold. Python + Rust tests.

### Case B — truncated Steinmetz (open arcs)

A length `1`, centered (`z ∈ [-0.5,0.5]`); B radius `1`, length `4`, axis `+x`.
Volume `3.0976014168`, bbox `(-1,-1,-0.5)..(1,1,0.5)`, one solid, watertight,
manifold; numeric arcs terminate on A's cap rims.

Keep the sphere–sphere numeric lens green and all prior Tier-1/1.5/2 tests green.

# Definition of done

- Step 1–3 acceptance green.
- `cargo test` green with zero ignored; `pytest` green with zero xfailed.
- Both Steinmetz tests are ordinary passing tests (no xfail/skip).
- Every edge has two oppositely oriented coedges; no duplicate edges; loops
  contiguous and correctly wound; no weld/repair pass; no polyline SSI; no
  tessellation.
- fmt clean; clippy warning-free.

# Tier declaration

**Tier 2 retained.** Completing open/seam numeric SSI is a Tier-3 enabler.
Tier 3 is not claimed (M6 absent). Report "Tier 3 enabler present, Tier 3 not
claimed".

# Test contract

- Tier (a) Rust tests may be rewritten as internals change. Tier (b) Python
  tests may not be weakened, skipped or deleted.
- Oracles: watertightness, manifold orientation, divergence-theorem volume,
  bbox, solid count, containment, loop/edge invariants, pcurve round-trips.
- Ambiguities: simplest option consistent with the spec; record in
  `notes/design-decisions.md` and continue.

# Process guards

- **Node before splitting.** Do not split a face with chords that have not been
  split at their mutual crossings.
- **No negative-cycle reinterpretation.** If the noded arrangement still fails,
  fix the embedding or use explicit loop splitting; do not emit a negative
  cycle as an extra outer.
- **No tessellation/polyline.** Numeric edges stay exact through cached nodes;
  only pcurves project.
- Do not add a weld/repair pass; every edge two coedges.
- Keep each step in its own commit; planar node/region test before numeric
  wiring.
- If the crossing-node test does not validate quickly, stop and report the
  crossing parameters, uv points and edge ids rather than iterating blindly.
- Do not edit `goal.md` or `AGENTS.md` (except an outright error, noted).

# Non-goals

- Crossing cuts with tangent/overlapping segments beyond a clean noded vertex.
- Holes with open cuts; multiple shells from one cut.
- Curved coincident partial-domain algebra.
- Torus, NURBS, M6, STEP, viewer/performance work.
- Merging `agent/run-2026-10-20` to `main`; that remains the later plan-mode
  step.

# Budget and stop rules

- Cap **$6.00**; use `uv run ~/tools/spend.py --cap 6.00` (or `--cap 12.75` if
  the counter continues from ≈$6.75).
- Check spend after each step.
- At **$4.50** start the summary alongside the current step; start no new step.
- At **$5.00** freeze; at **$5.50** stop feature work; at **$6.00** or non-zero
  `spend.py`, stop immediately.

# Stop and report

1. Full suite counts, tier statement, both Steinmetz statuses.
2. Update `notes/run-status.md`; write `notes/unsupervised-<date>.md` with tier,
   steps, works/does-not-work, counts, spend, decisions, surprises, next steps.
3. Commit on `agent/run-2026-10-20`, push. Do not merge to `main`.
4. Email jefwagner@gmail.com with subject `[jefscad2] unsupervised run <date>`,
   same content plus final spend.

# First action

Confirm the baseline: `cargo test` 89 passed / 0 ignored, `pytest` 68 passed /
0 xfailed, fmt/clippy clean. Record start commit and spend in
`notes/run-status.md`, then write the planar two-crossing-chords noding test
before touching numeric integration.
