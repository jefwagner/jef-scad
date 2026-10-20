# Approval status

**Approved**
2026-10-20 17:59 local time
jef

Continuation on branch `agent/run-2026-10-20` (same branch; do not cut a new
one). Starting commit `e8b7e4c`. Do not start implementation until jef signs
and dates this file.

Proposed spend cap: **$4.00** this session (cumulative ≈$5.93 at the start).
Summary trigger **$3.00**, freeze **$3.25**, stop **$3.75**.

Read `notes/unsupervised-2026-10-20b.md` (run-8 summary and next steps),
`notes/run-status.md`, and `notes/design-decisions.md` first. The spec is
normative; these notes record state and decisions.

---

# Goal

Wire the numeric curved–curved SSI into the b-rep and boolean pipeline for
**closed sections**, keeping Tier 2 green. The first acceptance case is a
sphere–sphere intersection lens.

The numeric marcher already exists in `src/numeric.rs` and is tested standalone,
but it is not yet a b-rep edge. This run makes it one, discovers seeds on a
curved–curved face pair, clips a closed numeric section, and produces a
watertight boolean result.

# Starting state

- `/workspace`, devcontainer, branch `agent/run-2026-10-20`, tip `e8b7e4c`.
- `cargo test`: 85 passed, 0 failed, 0 ignored. `pytest`: 67 passed, 0 xfailed.
  fmt clean; clippy warning-free. Experiment spend to date ≈ **$5.93**.
- Tier 2 is re-earned on exact surfaces. Analytic `Curve3::Ssi` /
  `Ellipse3` and projected `Curve2::Ssi` pcurves are landed. Plane–curved SSI
  and curved-face splitting pass the curved §8 acceptance cases.
- `src/numeric.rs` has a deterministic 3D marcher (`march`) with cached nodes,
  Newton correction, closed/tangent/stall handling, and standalone tests. It is
  not wired into `Curve3`, `Curve2`, or `boolean()`.
- `Curve3` is currently `Copy`; `Surface::Extrusion` stores a `Curve2` inline.
  This is the blocker for carrying numeric nodes.

# Required reading

1. `notes/unsupervised-2026-10-20b.md` — run-8 summary and next steps.
2. `notes/run-status.md` — full test and spend ledger.
3. `notes/design-decisions.md` — SSI curve taxonomy, projected pcurves, curved
   splitting, pole topology, deterministic boolean maps.
4. `spec/geometry.md`:
   - §2.2–2.3 3D curves and curve-global `t`;
   - §3 surfaces, §4 pcurves;
   - §6 curve taxonomy, §6.1 numeric SSI (seeds, marching, cached nodes,
     determinism, degeneracy).
5. `spec/boolean-ops.md`:
   - §2 the phase pipeline; §3.2 the pair-selection table and the no-polyline
     rule for curved–curved; §3.3 edge–face/edge–edge intersection points;
   - §4 arrangement/splitting; §7.1/§7.3/§7.4 coincidence;
   - §10 PIS, §11 degeneracy policy.
6. `spec/meshing-export.md` §3 (boundary sampling) and §4.3 (standard patch
   grid); `spec/acceptance.md` §8 and §11; `spec/python-api.md`.
7. `src/geom.rs`, `src/numeric.rs`, `src/boolean.rs`, `src/brep.rs`,
   `src/patch.rs`, `src/mesher.rs`, `src/pis.rs`, `src/raycast.rs`.

# Work plan

## Step 1 — numeric curve as a first-class edge and pcurve

The current `Copy` curve types cannot carry numeric nodes. Refactor without
changing authored-profile semantics:

- Split the authored profile subset into a copyable `Profile2`
  (`Line2`/`Arc2`/`QuadBezier2`/`CubicBezier2`). `Surface::Extrusion.profile`
  becomes `Profile2`, so `Surface` stays `Copy`. `Path2D` may keep the richer
  curve type internally; converting to `Profile2` is where an SSI/numeric
  pcurve is rejected as a profile.
- Make `Curve2` and `Curve3` `Clone` rather than `Copy` (update the handful of
  `*ctx.curve3(...)` / profile dereference sites; `Edge` still stores ids, not
  curves).
- Add `Curve3::Numeric(Arc<NumericCurve>)` with `domain`, `eval`, `dt`, `bbox`,
  `closest_point`, and `type_name`. `eval(t)` uses the cached nodes exactly as
  `NumericCurve::eval` does; `dt` may use the cached/neighbouring node
  direction or a finite difference.
- Add `Curve2::Numeric(NumericPcurve2 { surface: ProjectSurface, curve:
  Arc<NumericCurve> })`; `eval(t)` projects `curve.eval(t)` onto the surface,
  matching the exact 3D edge.
- Keep `Curve2::Ssi` unchanged. Do not introduce a sampled/polyline edge.
- Add Rust tests: numeric curve eval/bbox, pcurve round-trip on both surfaces,
  and preservation of all existing 85 Rust tests.

**Acceptance:** a numeric curve can be stored in the b-rep as an edge, has a
pcurve on each incident surface, and no authored-profile or planar test changes
behaviour.

## Step 2 — seed discovery and closed numeric cuts in the boolean

- Make the numeric module expose a deterministic seed finder for a face pair:
  sample one face's `uv` grid (fixed deterministic resolution), compare the
  signed distance to the other surface at neighbouring samples, bisect sign
  changes, Newton-correct, and deduplicate. Return a seed and a non-zero tangent
  direction; report `Degenerate` for tangency and `Unsupported` when no seed is
  found.
- Add a closed-march path: call `numeric::march` from a seed, require
  `closed == true`, and split the cached nodes at half arc length into two
  numeric arcs between the same two endpoint vertices (the same construction
  used for plane–sphere circles). The edge stays exact; both arcs carry
  projected numeric pcurves.
- Attach the two cut edges to both incident faces so the existing arrangement
  can form the disk and outer-with-hole candidates. Keep every edge at exactly
  two coedges.
- For this run, an open numeric curve or one that crosses a face boundary
  (cylinder/cone seams) returns a clean `Unsupported`, not a polyline and not a
  silently clipped approximation. Record that in the summary.
- Add Rust tests for deterministic seed selection, closed arc endpoints,
  two-coedge incidence, and a numeric pcurve that matches the 3D edge.

**Acceptance:** a closed numeric section is accepted by the face arrangement;
a no-seed or open case returns `Unsupported`/`Degenerate` cleanly.

## Step 3 — sphere–sphere boolean acceptance and regression

Wire the closed numeric cut into `boolean()` for a curved–curved pair with no
analytic entry.

Use two exact spheres:

- A: radius `8`, centre `(0,0,0)`;
- B: radius `4`, centre `(1, 2.5, 3)`.

The surface-intersection circle is small and lies entirely inside one
half-`u` face and one hemisphere of both spheres, so its pcurve is a closed
loop away from the seams/equator. The intersection volume is analytically

`π (r1+r2-d)^2 [d^2 + 2d(r1+r2) - 3(r1-r2)^2] / (12d)
 = 268.05843877687386` with `d = sqrt(16.25)`.

Add a Python acceptance test:

- `js.intersection(A, B)` → one solid, watertight, manifold;
- volume `268.058 ± 1%`;
- bbox `(-3,-1.5,-1)..(5,6.5,7)`;
- no polyline edge; all existing 67 Python tests remain green.

Implementation note: the original z-offset example in the approved draft put
the circle on a sphere latitude, which maps to a full-`u` line in that face's
uv domain. The builder was split into four half-`u` sphere faces (keeping the
same closed-surface topology) and the acceptance centre was chosen so the
numeric pcurve is a proper closed loop. This is the same curved-curved case,
not a weaker one.

Also add Rust tests for the closed boolean topology and the two-coedge
invariant. Keep the Tier-2 curved, planar, glyph and contact acceptance green.

**Acceptance:** the sphere–sphere lens is watertight and manifold, with the
analytic volume/bbox above; the numeric cut is an exact edge with projected
pcurves and no tessellation.

# Definition of done

- Step 1–3 acceptance green.
- `cargo test` green with **zero ignored**; `pytest` green with **zero xfailed**.
- All prior Tier-2 curved acceptance and planar/glyph/contact cases stay green.
- A numeric curved–curved edge is carried by the b-rep and consumed by the
  boolean arrangement for a closed section.
- Open/boundary-crossing numeric sections remain an explicit `Unsupported`, not
  a polyline and not a hidden approximation.
- `cargo fmt --check` clean; `cargo clippy --all-targets` warning-free.
- No tessellated builder and no polyline SSI edge anywhere.

# Tier declaration

**Tier 2 retained.** The numeric curved–curved boolean is a Tier-3 enabler, but
Tier 3 is not claimed because M6 (torus, NURBS fallback, deflection sweep) is
absent. Report "Tier 3 enabler present, Tier 3 not claimed" if Step 3 lands.
If any Step 1–3 acceptance fails, report Tier 2 and name the missing numeric
wiring rather than overstating the result.

# Test contract

- Tier (a) inline Rust tests may be rewritten as internals change. Tier (b)
  `tests/` Python tests may be weakened only by an approved strict-`xfail`
  conversion, which this goal does not contemplate.
- Oracles: watertightness from triangle incidence, manifold orientation,
  divergence-theorem volume against analytic values, bbox, solid count,
  containment probes, and pcurve/edge round-trips.
- Ambiguities: choose the simplest option consistent with the cited spec
  sections, record it in `notes/design-decisions.md`, and continue.

# Process guards

- **No tessellation in the b-rep.** The numeric edge is exact through its cached
  nodes; only pcurve projection is allowed.
- **No polyline SSI.** Open numeric sections return `Unsupported` for this run.
- Do not add a weld/repair pass; do not unify coincident geometry across solids
  that stay separate.
- Every edge-creation path must reuse existing vertices/edges where they
  coincide; every edge must end with exactly two coedges.
- Keep each step in its own commit. Do not change planar/glyph meshes while
  adding numeric wiring.
- If the `Profile2` refactor or the first numeric cut does not validate quickly,
  stop and report the failing curve/edge and surface parameters rather than
  iterating blindly.
- Do not edit `goal.md` or `AGENTS.md` (except an outright error, noted).

# Non-goals

- Open numeric SSI crossing cylinder/cone face seams (cylinder × cylinder).
- Curved coincident partial-domain algebra.
- Torus, NURBS fallback, M6, STEP, viewer changes, performance work.
- `revolve`, non-uniform-scaled curved surfaces, reflection transforms.
- A second curved–curved acceptance case; add it only if the first is green and
  budget remains.

# Budget and stop rules

- Cap **$4.00** this session; use `uv run ~/tools/spend.py --cap 4.00` (or
  `--cap 9.93` if the counter continues from ≈$5.93).
- Check spend after each step.
- At **$3.00** start the summary alongside the current step; start no new step.
- At **$3.25** freeze: finish the current step, consolidate, write the summary.
- At **$3.75** stop feature work: fix only breakage, write, push.
- At **$4.00** or a non-zero `spend.py`, stop immediately and report.

# Stop and report

1. Run the full suite; record exact counts, the tier statement, and whether the
   sphere–sphere numeric boolean is green.
2. Update `notes/run-status.md`; write `notes/unsupervised-<date>.md` with tier,
   steps completed, what works, what does not, counts, final spend, decisions,
   surprises, and next steps.
3. Commit on `agent/run-2026-10-20` and push it.
4. Email **jefwagner@gmail.com only**, subject
   `[jefscad2] unsupervised run <date>`, same content plus the final spend line,
   via `msmtp -t < summary-email.txt`. If it fails, say so in the committed
   summary and stop.

# First action

Confirm the baseline on `agent/run-2026-10-20`: `cargo test` 85 passed /
0 ignored, `pytest` 67 passed / 0 xfailed, fmt and clippy clean. Record the
starting commit and spend baseline in `notes/run-status.md`, then begin Step 1
with the `Profile2` split and `Curve3::Numeric`.
