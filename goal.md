# Approval status

**Approved**
2026-10-20 21:01 local time
jef

Continuation on branch `agent/run-2026-10-20` (same branch; do not cut a new
one). Starting commit `6771702`. Do not start implementation until jef signs and
dates this file.

Proposed spend cap: **$12.00** this session (cumulative ≈$6.76 at the start).
Summary trigger **$8.00**, freeze **$10.00**, stop **$11.00**.

Read `notes/unsupervised-2026-10-20h.md`, `notes/unsupervised-2026-10-20g.md`,
`notes/unsupervised-2026-10-20f.md`, `notes/unsupervised-2026-10-20e.md`,
`notes/run-status.md`, and the run-10/11/12/13/14 entries in
`notes/design-decisions.md` first.

---

# Goal

Land face-splitting with numeric SSI curves for two cases:

1. **Steinmetz solid:** two perpendicular cylinders, radius `1`, length `4`,
   centered at the origin.
2. **Truncated Steinmetz:** the same `+x` cylinder against a short `+z`
   cylinder of length `1`, so the intersection arcs terminate partway through
   the short cylinder's end caps.

This is an **extended, resilient run**. Previous short attempts each hit a
blocker and stopped. This run must exhaust a bounded ladder of alternative
strategies, keeping the tree green after every attempt, before declaring a
blocker.

The curves must be:

- **Exact up to numerical uncertainty.** Numeric curve evaluation corrects to
  both surfaces to a tolerance well below the kernel tolerance
  (`<= 1e-12 * ref_scale`), and accumulated error over the full path must stay
  below kernel tolerance.
- **Deterministic.** The same curve parameter `t` must yield the same point
  whether the curve was built with one step or many intermediate steps, and
  repeated evaluation must be stable. A step-size sweep is a required test.
- **Polyline-free.** No chord chain may stand in for an SSI edge; only pcurves
  may be projected/sampled.

# Starting state

- `/workspace`, devcontainer, branch `agent/run-2026-10-20`, tip `6771702`.
- `cargo test`: 90 passed, 0 failed, 0 ignored. `pytest`: 68 passed, 0 xfailed.
  fmt clean; clippy warning-free. Spend to date ≈ **$6.76**.
- Closed numeric curved–curved SSI (sphere–sphere lens) is accepted.
- Seam-branch pcurves, boundary-clipped `march_segment`, multi-seed discovery
  and `clip_numeric_to_pair` exist.
- `uv_intersection` / `node_uv_segments` canonicalize uv crossings; the planar
  two-crossing-chords gate passes structurally (one crossing, 8 noded edges,
  four regions by Euler count).
- `split_loop_with_cut` handles one non-crossing planar chord.
- Open numeric sections still return `Unsupported`. Prior failures:
  - run 10: arrangement treats an open cut as a bridge;
  - run 12: approximate 3D nearest-point noding produced duplicate/zero-length
    vertices;
  - run 14: uv crossings were shared but cap-rim edges remained with one coedge,
    i.e. region extraction/candidate closure, not noding.

# Required reading

`notes/unsupervised-2026-10-20{h,g,f,e}.md`, `notes/design-decisions.md`,
`spec/geometry.md` §2–§4/§6/§6.1, `spec/boolean-ops.md` §2/§3.2–3.3/§4/§7/§10/
§11, `spec/meshing-export.md` §3/§4.3, `spec/acceptance.md` §8/§11.

# Requirements and gates

## R1 — numeric exactness and determinism

Before face-splitting work:

- `NumericCurve::eval(t)` must Newton-correct to both surfaces on every call to
  a tolerance `<= 1e-12 * ref_scale` (not interpolate-only).
- Add a determinism test: build the same intersection with step sizes
  `s, s/2, s/4, s/8`, evaluate at a fixed grid of 32 arc-length parameters, and
  require max point deviation `<= 1e-11 * ref_scale`.
- Require node residuals and closing-gap checks at the same tolerance. No
  step-size-dependent point may enter a b-rep edge.
- Repeated `eval(t)` must be bit-identical for the same curve object (no
  branch-switching in the local correction).

## R2 — b-rep invariants (committed result only)

Every committed result / emitted `SolidSet` must satisfy:

- exactly two coedges per edge, opposite orientation;
- loops contiguous and correctly wound;
- no zero-length or duplicate edge/vertex;
- no weld/repair pass;
- no polyline SSI, no tessellated operand.

**Transient invalidity is explicitly allowed during face splitting.** The
invariants in `spec/architecture.md` §5 apply to committed models, and the
flush-cap path in `spec/boolean-ops.md` §7.2 already relies on a temporary
third coedge before the removed face restores the pair. During the splitting
phases, local graph/DCEL structures (and abandoned working-context entities)
may have dangling half-edges, unclosed loops, duplicate crossing nodes,
unclassified faces, or temporary zero-length pieces. Such state must stay in
local scratch structures, must not be placed in any `SolidSet`, and must never
be passed to `validate_set`, PIS, `point_in_face`, or the mesher. Before a face
is emitted, its loops must be contiguous and correctly wound and its pcurves
curve-consistent; before returning, the final `SolidSet` must pass all
invariants, including the two opposite coedges per edge.

## R3 — resilience protocol

Work through the strategy ladder below. Each option gets at most **two focused
attempts** or **$1.50 of spend**, whichever comes first. After a failed attempt:

1. record the exact failure (edge id, uv point, vertex ids, invariant violated);
2. classify the failure (noding / region closure / cap handling / curve source);
3. revert to the last green commit;
4. move to the next option.

Do not leave experimental broken code in the tree. Keep notes in
`notes/design-decisions.md` as the decision log.

# Strategy ladder

Try in this order; later options are legitimate fallbacks, not scope escapes.

## Option 1 — existing arrangement on the canonical uv graph

- Bridge numeric cut edges to uv segments with canonical crossing IDs (run-14
  path, but using the proven 2D noding and one shared corrected vertex).
- Split boundary edges at arc endpoints; attach cut edges to both faces.
- Fix region closure/candidate emission, especially cap-rim pieces. If lateral
  pieces reach a cap plane, the cap face must be split/emitted at the same rim
  vertices.
- Gate: planar X through the actual arrangement yields four classified
  candidates.

## Option 2 — local planar DCEL face extractor

If the existing arrangement still bridges or mis-closes:

- implement a small, local half-edge/DCEL face walk for a single face uv graph
  (boundary cycle + noded cut edges), independent of `build_face_candidates`;
- enumerate bounded regions, orient outer loops by the face sense, classify via
  `sample_region`/`pis::classify_set`, and emit through `Candidate`;
- reuse `split_loop_with_cut` for non-crossing boundary-to-boundary paths where
  it applies. No negative-cycle reinterpretation.

## Option 3 — explicit graph-cycle split

If DCEL extraction is too large, treat the noded graph as a general planar graph
and split loops along graph edges between vertices of degree ≥ 3, then walk
cycles. This must preserve shared crossing vertices and edge orientation.

## Option 4 — analytic diagnostic fallback

If the blocker is the numeric curve source rather than face splitting:

- replace cylinder×cylinder numeric arcs with exact analytic `Ellipse3` SSI
  curves for a **diagnostic only** run to validate the face-splitting/region
  path;
- once face splitting is green with analytic curves, switch back to numeric
  curves for acceptance. The final acceptance must use numeric SSI edges.

## Option 5 — isolate cap handling

If closing fails only at the end caps:

- split the cap rim at numeric arc endpoints and arrange cap faces independently
  in their plane (cap faces carry no numeric interior cut);
- keep lateral-face region extraction separate;
- verify cap/lateral rim edges share the same vertices and coedges.

## Option 6 — final reporting

If all options fail, report the exact blocker with a minimal failing graph
dump and do not claim the cases. Tier 2 must stay green.

# Step 0 — exactness/determinism first

Implement R1 before any face-splitting changes. Tighten `NumericCurve::eval`
correction, add the step-size determinism test, and verify existing numeric
tests. Commit.

# Step 1 — region gate

Choose an option from the ladder; make the planar two-crossing-chords graph
produce four classified candidates through the actual region path. Commit the
gate before numeric open cuts are enabled.

# Step 2 — numeric open cuts and cap handling

Wire open numeric cuts using the winning option. Handle cap-rim endpoints and
split/emit cap faces. Add Rust topology tests for the noded graph and cap
closure.

# Step 3 — acceptance

## Case A — Steinmetz

Cylinders radius `1`, length `4`, centered, perpendicular axes (`+z`, `+x`):
volume `16/3 ≈ 5.333333`, bbox `(-1,-1,-1)..(1,1,1)`, one solid, watertight,
manifold.

## Case B — truncated Steinmetz

`+z` cylinder radius `1`, length `1`, centered (`z ∈ [-0.5,0.5]`); `+x`
cylinder radius `1`, length `4`, axis `+x`: volume `3.0976014168`, bbox
`(-1,-1,-0.5)..(1,1,0.5)`, one solid, watertight, manifold; the intersection
arcs terminate partway through the cap region and the cap faces close the solid.

Add Python and Rust acceptance tests. No xfail/skip.

# Definition of done

- R1/R2 tests green; step-size determinism and residual bounds demonstrated.
- Planar X gate green through the real region path.
- Both Steinmetz cases green with numeric SSI edges.
- `cargo test` zero ignored; `pytest` zero xfailed; all prior Tier-1/1.5/2
  tests green.
- No polyline SSI, no tessellated operand, no weld/repair pass.
- fmt clean; clippy warning-free.

# Tier declaration

**Tier 2 retained.** Landing open/seam numeric SSI is a Tier-3 enabler. Tier 3
is not claimed (M6 absent).

# Process guards

- Keep the committed tree green after every attempt; revert failed
  experiments. “Green” applies to committed code and tests, not to a transient
  splitting graph that is still being repaired.
- Transient graphs are scratch data. Do not validate, mesh, or PIS-classify
  against them; only the emitted faces and final `SolidSet` are invariant-bearing.
- Exact/deterministic numeric curves are not optional; do not relax R1 to make
  a face split pass.
- Do not use negative-cycle reinterpretation.
- No approximate 3D nearest-point noding; use the 2D uv node pass.
- No merge to `main`; that remains a later plan-mode step.
- Do not edit `goal.md` or `AGENTS.md` (except an outright error, noted).

# Non-goals

- Torus, NURBS, M6, STEP, viewer/performance work.
- Curved coincident partial-domain algebra.
- Holes with open cuts; multiple shells from one cut; tangential/overlapping
  cut segments.
- Merging `agent/run-2026-10-20` to `main`.

# Budget and stop rules

- Cap **$12.00**; use `uv run ~/tools/spend.py --cap 12.00` (or `--cap 18.76` if
  the counter continues from ≈$6.76).
- Check spend after each attempt/option.
- At **$8.00** start the summary alongside the current option; start no new
  option after $8 without a green gate.
- At **$10.00** freeze: finish the current option, consolidate, summary.
- At **$11.00** stop feature work: fix only breakage, write, push.
- At **$12.00** or non-zero `spend.py`, stop immediately and report.

# Stop and report

1. Full suite counts, tier, R1 determinism/residual results, Steinmetz A/B.
2. Update `notes/run-status.md`; write `notes/unsupervised-<date>.md` with tier,
   options tried and outcomes, works/does-not-work, counts, spend, decisions,
   surprises, next steps.
3. Commit on `agent/run-2026-10-20`, push. Do not merge to `main`.
4. Email jefwagner@gmail.com with subject `[jefscad2] unsupervised run <date>`,
   same content plus final spend.

# First action

Confirm the baseline: `cargo test` 90 passed / 0 ignored, `pytest` 68 passed /
0 xfailed, fmt/clippy clean. Record start commit and spend in
`notes/run-status.md`, then implement and test the R1 exactness/determinism
sweep before touching face splitting.
