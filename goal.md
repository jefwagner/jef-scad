# Approval status

**Approved**
2026-10-20 18:33 local time
jef

Continuation on branch `agent/run-2026-10-20` (same branch; do not cut a new
one). Starting commit `15f2f9f`. Do not start implementation until jef signs
and dates this file.

Approved spend cap: **$6.00** this session (cumulative ≈$6.34 at the start).
Summary trigger **$4.50**, freeze **$5.00**, stop **$5.50**.

Read `notes/unsupervised-2026-10-20c.md` (run-9 summary and next steps),
`notes/run-status.md`, and the run-8/run-9 entries in
`notes/design-decisions.md` first. The spec is normative; these notes record
state and decisions.

---

# Goal

Finish the numeric curved–curved SSI by supporting **open curves** and
**seam/boundary-crossing cuts**, then accept two curved–curved boolean cases:

1. Two centered, perpendicular cylinders whose intersection is the Steinmetz
   solid (closed numeric curves crossing both cylinders' seams).
2. A short cylinder against a long perpendicular cylinder, where the numeric
   curves are truncated by the short cylinder's end caps (open numeric arcs).

This completes the numeric SSI enabler. Tier 2 must stay green. Merging to
`main` is a separate plan-mode step after this run lands.

# Starting state

- `/workspace`, devcontainer, branch `agent/run-2026-10-20`, tip `15f2f9f`.
- `cargo test`: 87 passed, 0 failed, 0 ignored. `pytest`: 68 passed, 0 xfailed.
  fmt clean; clippy warning-free. Experiment spend to date ≈ **$6.34**.
- Numeric curved–curved SSI works for a **closed** section wholly inside one
  face: `Curve3::Numeric` / `Curve2::Numeric`, deterministic uv-grid seeds,
  Newton correction, cached nodes, projected pcurves, and the sphere–sphere
  lens acceptance case.
- A full-`u` sphere face was replaced by four half-`u` faces so the uv
  arrangement has distinct meridian edges; pole self-loops are skipped in the
  arrangement graph but remain in the b-rep and mesh.
- Trimmed curved faces use 1-to-3 centroid refinement lifted onto the surface.
- Open numeric marches and numeric curves crossing a seam/face boundary
  currently return `Unsupported` before the arrangement.

# Required reading

1. `notes/unsupervised-2026-10-20c.md` — run-9 state and next steps.
2. `notes/run-status.md` — full test and spend ledger.
3. `notes/design-decisions.md` — run-9 numeric/seam/sphere/refinement decisions.
4. `spec/geometry.md`:
   - §2.2–2.3 3D curves and curve-global `t`;
   - §3 surfaces, §4 pcurves;
   - §6 curve taxonomy, §6.1 numeric SSI (seeds, marching, correction,
     termination, degeneracy, determinism).
5. `spec/boolean-ops.md`:
   - §2 phases; §3.2 pair selection and the no-polyline rule; §3.3 edge–face
     and edge–edge intersection points;
   - §4 arrangement/splitting; §7.1/§7.3/§7.4 coincidence;
   - §10 PIS, §11 degeneracy policy.
6. `spec/meshing-export.md` §3 (boundary sampling) and §4.3 (patch grid).
7. `spec/acceptance.md` §8 and §11; `spec/python-api.md`.
8. `src/numeric.rs`, `src/geom.rs`, `src/boolean.rs`, `src/brep.rs`,
   `src/patch.rs`, `src/mesher.rs`, `src/pis.rs`, `src/raycast.rs`.

# Work plan

## Step 1 — seam-aware pcurves and boundary-clipped marching

- **Unwrap `u` per numeric arc.** `ProjectSurface::project_uv` returns
  `u.rem_euclid(2π)`. For a numeric arc that crosses the seam, choose an
  unwrapped branch so the pcurve runs from the left boundary value to the right
  boundary value (e.g. `0 → 2π`) instead of jumping back to zero. Store the
  branch/offset in `NumericPcurve2` (or precompute the projected uv nodes), and
  ensure the pcurve endpoint matches the edge endpoint on the chosen side.
  Analytic `Ssi` pcurves keep their current behaviour.
- **Clip the march to the face domain.** Add a boundary-aware marcher that stops
  when the current point leaves either face's uv domain, in addition to the
  existing closed-loop/seed/singular terminations. Return the terminating point
  and whether the curve closed. The marcher must not invent a chord across a
  boundary.
- **Seeds near boundaries.** Keep the deterministic uv-grid sign-change seeds,
  and add seeds from face-boundary samples (a point on one face's boundary that
  lies on the other surface and inside its face domain). Deduplicate and pick
  the lowest deterministic seed. No seed and tangency remain
  `Unsupported`/`Degenerate`.
- **Split at boundary and seam crossings.** Split a numeric trace at every
  crossing of a seam or face-boundary edge, not just at half arc length. Each
  resulting arc has endpoints on existing or newly split boundary vertices.
  Reuse existing edges/vertices; do not create duplicate edges or a third
  coedge.
- Add Rust tests: unwrapped seam pcurve round-trips both sides, an open march
  stops on the expected boundary, a seam-crossing arc has endpoints on the
  split seam, and no polyline edge is produced.

**Acceptance:** open and seam-crossing numeric arcs are first-class b-rep
edges with pcurves that match their 3D trace on both sides of the seam.

## Step 2 — wire open/seam-crossing arcs into the boolean

- Replace the numeric `Unsupported` path with a general cut path:
  - collect seeds for the face pair;
  - march until closed or boundary exit;
  - split at seam and boundary crossings;
  - create numeric cut edges for each arc, with projected pcurves for both
    incident faces;
  - split the boundary edges at the arc endpoints (using the existing
    split-edge identity rules) and attach the new coedges to both faces.
- The arrangement must see each arc as a valid boundary-to-boundary or
  boundary-to-interior path. Closed arcs still use the disk/annulus path from
  run 9; open arcs create one cut per face piece.
- Keep all existing checks: every edge exactly two coedges, no weld/repair pass,
  no polyline SSI, no tessellated operand. Open numeric curves that cannot be
  closed into a face loop must return a clear `Degenerate`/`Topology` error,
  never a silently broken shell.
- Add Rust topology tests for a seam-crossing open arc and for a boundary
  endpoint shared by the numeric edge and a split rim/cap edge. Keep the
  sphere–sphere lens green.

**Acceptance:** a closed seam-crossing numeric section and an open
boundary-terminated section both enter the arrangement and produce two-coedge
edges.

## Step 3 — curved–curved acceptance cases and regression

### Case A — Steinmetz solid (closed, seam-crossing)

Two exact cylinders, radius `1`, length `4`, both centered at the origin with
perpendicular axes:

- A: axis `+z`, `z ∈ [-2, 2]`;
- B: axis `+x`, `x ∈ [-2, 2]` (a 90° rotation of the same cylinder).

The intersection is the Steinmetz solid with analytic volume

`16/3 r³ = 16/3 ≈ 5.333333`.

Python acceptance:

- one solid, watertight, manifold;
- volume `16/3 ± 1%`;
- bbox `(-1,-1,-1)..(1,1,1)`;
- no polyline edge; all existing 68 Python tests remain green (this goal adds two).

### Case B — truncated Steinmetz (open numeric arcs)

Use the same perpendicular cylinders, but A has length `1` and is centered at
the origin (`z ∈ [-0.5, 0.5]`); B remains radius `1`, length `4`, axis `+x`.
The numeric curves leave the short cylinder's lateral face through its end
caps, so the boolean consumes open numeric arcs.

The clipped Steinmetz volume is

`V = 2 ∫_0^h A(z) dz`, with `h = 0.5` and
`A(z) = 2 [ z√(1-z²) + asin(√(1-z²)) ]`,
giving **3.0976014168** to 10 significant figures.

Python acceptance:

- one solid, watertight, manifold;
- volume `3.0976014168 ± 1%`;
- bbox `(-1,-1,-0.5)..(1,1,0.5)`;
- the result contains no `Unsupported`/`Degenerate`; the open numeric arcs are
  terminated on the cap rims, not closed with chords;
- all existing tests remain green.

Add Rust tier-(a) tests for the seam pcurve branch, open march termination,
boundary vertex identity, and the two-coedge invariant on both cases.

# Definition of done

- Step 1–3 acceptance green.
- `cargo test` green with **zero ignored**; `pytest` green with **zero
  xfailed**.
- All prior Tier-1/1.5 and Tier-2 cases remain green, including the
  sphere–sphere numeric lens and contact/selection cases.
- Numeric curved–curved SSI supports closed and open/seam-crossing sections;
  no polyline fallback and no tessellation.
- Every edge has two coedges; boundary arcs terminate on split boundary
  vertices; no weld/repair pass was added.
- `cargo fmt --check` clean; `cargo clippy --all-targets` warning-free.

# Tier declaration

**Tier 2 retained.** Completing numeric open/seam-crossing SSI is a Tier-3
enabler. Tier 3 is **not** claimed because M6 (torus, NURBS fallback, deflection
sweep) remains absent. Report "Tier 3 enabler present, Tier 3 not claimed".

# Test contract

- Tier (a) inline Rust tests may be rewritten as internals change. Tier (b)
  Python tests may not be weakened, skipped or deleted.
- Oracles: watertightness from triangle incidence, manifold orientation,
  divergence-theorem volume against analytic values, bbox, solid count,
  containment probes, and pcurve/edge round-trips.
- Ambiguities: choose the simplest option consistent with the cited spec
  sections, record it in `notes/design-decisions.md`, and continue.

# Process guards

- **No tessellation in the b-rep.** Numeric edges stay exact through their
  cached nodes; only pcurve projection is allowed.
- **No polyline SSI.** An open numeric curve is split and attached; it is never
  approximated by a chord chain.
- Do not add a weld/repair pass. Do not unify coincident geometry across solids
  that stay separate.
- Every edge-creation path must reuse existing vertices/edges where they
  coincide; every edge must end with exactly two coedges.
- Keep each step in its own commit. Do not change planar/glyph meshes while
  adding seam-aware numeric cuts.
- If the first seam-crossing arc does not validate quickly, stop and report the
  failing curve, seam and surface parameters rather than iterating blindly.
- Do not edit `goal.md` or `AGENTS.md` (except an outright error, noted).

# Non-goals

- Curved coincident partial-domain algebra.
- Torus, NURBS fallback, M6, STEP, viewer changes, performance work.
- A general solution for self-intersecting SSI curves or multiple disjoint
  numeric loops beyond the two acceptance cases.
- Merging `agent/run-2026-10-20` to `main`; that is the next plan-mode step
  after this run lands.

# Budget and stop rules

- Cap **$6.00** this session; use `uv run ~/tools/spend.py --cap 6.00` (or
  `--cap 12.34` if the counter continues from ≈$6.34).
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

Confirm the baseline on `agent/run-2026-10-20`: `cargo test` 87 passed /
0 ignored, `pytest` 68 passed / 0 xfailed, fmt and clippy clean. Record the
starting commit and spend baseline in `notes/run-status.md`, then begin Step 1
with the unwrapped numeric pcurve and the boundary-aware marcher.
