# Approval status

**Approved**
2026-10-20 19:38 local time
jef

Continuation on branch `agent/run-2026-10-20` (same branch; do not cut a new
one). Starting commit `4110e1b`. Do not start implementation until jef signs and
dates this file.

Proposed spend cap: **$6.00** this session (cumulative ≈$6.70 at the start).
Summary trigger **$4.50**, freeze **$5.00**, stop **$5.50**.

Read `notes/unsupervised-2026-10-20d.md` (run-10 blocked summary),
`notes/run-status.md`, and the run-10 entry in `notes/design-decisions.md` first.
The spec is normative; these notes record state and decisions.

---

# Goal

Replace the failed "open cut through the uv arrangement" strategy with an
explicit **face-loop splitting** primitive, then enable the two Steinmetz
numeric acceptance cases. The invariants must be true by construction: every
edge has exactly two coedges with opposite orientation, every loop is
contiguous and correctly wound, and shared boundary vertices/edges are reused
rather than duplicated.

This is the missing piece from run 10. It is not a new numeric marcher: the
marcher, seam pcurves and clipped traces already exist and stay.

# Starting state

- `/workspace`, devcontainer, branch `agent/run-2026-10-20`, tip `4110e1b`.
- `cargo test`: 88 passed, 0 failed, 0 ignored. `pytest`: 68 passed, 0 xfailed.
  fmt clean; clippy warning-free. Experiment spend to date ≈ **$6.70**.
- Closed numeric curved–curved SSI is landed and accepted (sphere–sphere lens).
- `NumericPcurve2::u_shift` selects the right-hand seam branch.
- `numeric::march_segment` stops at a face-domain boundary with bisection and
  Newton correction. `numeric_ssi_cuts` discovers seeds, marches the full
  closed surface loop, and clips it to a face pair (`clip_numeric_to_pair`).
- Open numeric segments are currently gated: `numeric_ssi_cuts` returns
  `Unsupported` before the arrangement because the uv cycle walk treats a
  boundary-to-boundary cut as a bridge. The two Steinmetz acceptance cases are
  therefore not green.
- The failed experiment of emitting a negative cycle as a second outer is
  reverted; it produced duplicate Reverse coedges.

# Required reading

1. `notes/unsupervised-2026-10-20d.md` — run-10 blocker and next step.
2. `notes/design-decisions.md` — run-10 seam/open decisions, run-9 numeric and
   sphere topology decisions, run-8 arrangement decisions.
3. `spec/geometry.md` §2–§4, §6/§6.1; `spec/boolean-ops.md` §2, §3.2–3.3, §4,
   §7.1/§7.3/§7.4, §10, §11; `spec/meshing-export.md` §3/§4.3;
   `spec/acceptance.md` §8/§11.
4. `src/boolean.rs` (`numeric_ssi_cuts`, `clip_numeric_to_pair`,
   `build_face_candidates`, `Candidate`, loop emission), `src/brep.rs`
   (`check_loops_contiguous`, `check_winding`, `check_edge_manifold`),
   `src/numeric.rs` (`march_segment`, `NumericCurve`), `src/geom.rs`
   (`NumericPcurve2`).

# Work plan

## Step 1 — explicit face-loop split primitive

Add a splitting function that takes:

- one face outer loop (a cyclic sequence of coedges/vertices),
- two boundary vertices `A` and `B`, and
- an open cut path `P` from `A` to `B` (a sequence of numeric cut edges).

It produces exactly two new loops:

- chain `A → B` along the boundary plus the reverse of `P`,
- chain `B → A` along the boundary plus `P`,

choosing the insertion order so each loop is contiguous and correctly wound for
the face sense (`CCW` outer for Aligned, `CW` for AntiAligned). Boundary chain
coedges keep their original pcurves/edges; cut-path coedges appear once in each
loop with opposite orientation. The cut-path edges therefore end with exactly
two coedges, and no boundary edge is duplicated.

- Handle the simple case first: **one non-crossing open cut on a plain outer
  loop**. Split at vertices that already exist or were created by splitting the
  two boundary edges; do not create a second vertex at either endpoint.
- Verify the invariants directly with a tier-(a) test on a planar rectangular
  face and a straight test cut: two loops, two coedges per cut edge, contiguous
  loops, valid winding, area sum equals the original face, no duplicate edges.
- Do not change the closed-cut/annulus path or the general arrangement yet.
  Keep the new primitive independent and tested before wiring it to numeric
  curves.

**Acceptance:** a planar face with a boundary-to-boundary cut splits into two
valid loops with the two-coedge and winding invariants preserved.

## Step 2 — integrate open numeric paths

- Re-introduce the endpoint work removed in run 10: find the face boundary edge
  at each open trace endpoint, split it at the endpoint parameter, and reuse the
  resulting vertex.
- In `numeric_ssi_cuts`, when `clip_numeric_to_pair` returns open segments,
  group each boundary-to-boundary chain of numeric edges into one cut path and
  call the face-loop split primitive. Closed segments keep the existing
  disk/annulus path.
- Feed the two resulting loops through the existing classification/emission
  pipeline (`Candidate`/`sample_region`/`pis::classify_set`) rather than
  emitting faces directly. The split loops are the candidate outers; no holes
  are invented for this case.
- If a face has multiple open cut paths, apply them sequentially to the loop
  that contains both endpoints, in deterministic boundary order. Non-crossing
  paths are required; crossing/nested paths return a clean `Unsupported`.
- Keep all existing invariants: no weld/repair pass, no duplicate edge, no
  third coedge, no polyline SSI, no tessellated operand. Verify the cut path
  pcurve endpoints agree with the split boundary vertices on the chosen seam
  branch (`u_shift`).
- Add Rust topology tests: open numeric path on a cylinder half-face, endpoint
  shared with the split seam/cap edge, every edge two opposite coedges, valid
  loop winding.

**Acceptance:** an open numeric cut path is split into two classified face
pieces, with no duplicate endpoint vertices and no broken edge orientation.

## Step 3 — Steinmetz acceptance and regression

### Case A — Steinmetz solid (closed seam-crossing numeric curves)

Two exact cylinders, radius `1`, length `4`, centered at the origin with
perpendicular axes:

- A: axis `+z`, `z ∈ [-2,2]`;
- B: axis `+x`, `x ∈ [-2,2]` (90° rotation of the same cylinder).

Intersection volume `16/3 ≈ 5.333333`.

Python acceptance: one solid, watertight, manifold, volume `16/3 ± 1%`, bbox
`(-1,-1,-1)..(1,1,1)`, no polyline edge; all existing tests remain green.

### Case B — truncated Steinmetz (open numeric arcs)

Same perpendicular cylinders, but A has length `1`, centered (`z ∈ [-0.5,0.5]`);
B remains radius `1`, length `4`, axis `+x`. The numeric arcs terminate on A's
end caps.

Analytic volume:

`V = 2 ∫_0^{0.5} A(z) dz`, with
`A(z) = 2[z√(1-z²) + asin(√(1-z²))]`, giving **3.0976014168**.

Python acceptance: one solid, watertight, manifold, volume `3.0976014168 ± 1%`,
bbox `(-1,-1,-0.5)..(1,1,0.5)`, no `Unsupported`/`Degenerate`, open arcs
terminated on cap rims. Add Rust topology tests for both cases and keep the
sphere–sphere numeric lens green.

# Definition of done

- Step 1–3 acceptance green.
- `cargo test` green with **zero ignored**; `pytest` green with **zero
  xfailed**.
- All prior Tier-1/1.5/2 tests remain green, including the sphere–sphere numeric
  lens, planar/glyph/contact and selection cases.
- Open and seam-crossing numeric curves are consumed by the boolean with every
  edge at exactly two oppositely oriented coedges; no duplicate edges, no
  weld/repair pass, no polyline SSI and no tessellation.
- `cargo fmt --check` clean; `cargo clippy --all-targets` warning-free.

# Tier declaration

**Tier 2 retained.** Completing open/seam-crossing numeric SSI is a Tier-3
enabler. Tier 3 is **not** claimed because M6 remains absent. Report "Tier 3
enabler present, Tier 3 not claimed".

# Test contract

- Tier (a) inline Rust tests may be rewritten as internals change. Tier (b)
  Python tests may not be weakened, skipped or deleted.
- Oracles: watertightness from triangle incidence, manifold orientation,
  divergence-theorem volume against analytic values, bbox, solid count,
  containment probes, loop/edge invariants, and pcurve/edge round-trips.
- Ambiguities: choose the simplest option consistent with the cited spec
  sections, record it in `notes/design-decisions.md`, and continue.

# Process guards

- **Invariants first.** The loop-split primitive must be green on a planar unit
  test before any numeric integration.
- **No tessellation in the b-rep.** Numeric edges stay exact through cached
  nodes; only pcurve projection is allowed.
- **No polyline SSI.** An open numeric path is split and attached, never
  approximated by a chord chain.
- Do not add a weld/repair pass. Do not unify coincident geometry across solids
  that stay separate.
- Every edge-creation path must reuse existing vertices/edges where they
  coincide; every edge must end with exactly two coedges.
- Keep each step in its own commit. Do not change planar/glyph meshes while
  adding open numeric splits.
- If the planar loop-split test does not pass quickly, stop and report the loop
  and vertex sequence rather than iterating blindly.
- Do not edit `goal.md` or `AGENTS.md` (except an outright error, noted).

# Non-goals

- Crossing or nested open cut paths; holes with open cuts; multiple shells from
  one cut.
- Curved coincident partial-domain algebra.
- Torus, NURBS fallback, M6, STEP, viewer changes, performance work.
- Merging `agent/run-2026-10-20` to `main`; that remains the later plan-mode
  step after this run.

# Budget and stop rules

- Cap **$6.00** this session; use `uv run ~/tools/spend.py --cap 6.00` (or
  `--cap 12.70` if the counter continues from ≈$6.70).
- Check spend after each step.
- At **$4.50** start the summary alongside the current step; start no new step.
- At **$5.00** freeze: finish the current step, consolidate, write the summary.
- At **$5.50** stop feature work: fix only breakage, write, push.
- At **$6.00** or a non-zero `spend.py`, stop immediately and report.

# Stop and report

1. Run the full suite; record exact counts, the tier statement, and whether both
   Steinmetz cases are green.
2. Update `notes/run-status.md`; write `notes/unsupervised-<date>.md` with tier,
   steps completed, what works, what does not, counts, final spend, decisions,
   surprises, and next steps.
3. Commit on `agent/run-2026-10-20` and push it. Do **not** merge to `main`.
4. Email **jefwagner@gmail.com only**, subject
   `[jefscad2] unsupervised run <date>`, same content plus the final spend line,
   via `msmtp -t < summary-email.txt`. If it fails, say so in the committed
   summary and stop.

# First action

Confirm the baseline on `agent/run-2026-10-20`: `cargo test` 88 passed /
0 ignored, `pytest` 68 passed / 0 xfailed, fmt and clippy clean. Record the
starting commit and spend baseline in `notes/run-status.md`, then begin Step 1
with the planar face-loop split primitive and its invariant test.
