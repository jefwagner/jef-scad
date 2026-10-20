# Approval status

**Approved**
2026-10-19 19:41 local time
jef

Spend cap: **$11.00** total. Freeze at **$9.50**. Stop at **$10.25**.
Summary trigger at **$8.50**. Spend baseline at start: **$5.09**.
Branch: `agent/run-2026-10-19` (continuation; do not cut a new branch).

Context: run 4 landed M5.c. Overlapping-cube union/intersection/difference are
exact, watertight and manifold; `cargo test` has no ignored tests. What remains
are three contact/loop-topology gaps plus the acceptance page:
kissing-*face* union (one `xfail`), edge/curve contact (§7.5, specified but not
implemented), and nested regions (currently a silent fallback to the legacy
rule).

---

# Goal

Close the contact and loop-topology gaps so the §7.1–§7.5 rules hold for every
configuration we claim:

1. the acceptance page carries the contact and nested-region cases;
2. nested loops are assigned by containment depth, removing the >2-loop
   fallback;
3. abutting coplanar neighbours join a coplanar group, so kissing-face union
   yields **one** solid and the `xfail` goes;
4. §7.5 (curve/point contact) is realised by the two local rules — no cut that
   lies on a face's own boundary may split it, and classification witnesses
   overlap on strict `Inside` only.

Only with all four green, and with budget to spare, continue to **M5.d**
(native cylinder/cone, uv-grid curved meshing), which is not a Tier 2 gate.

# Starting state

- `/workspace`, devcontainer, branch `agent/run-2026-10-19`.
- `cargo test`: 64 passed, 0 failed, **0 ignored**.
- `pytest`: 62 passed, 1 xfailed (`test_kissing_cubes_union`).
- `cargo fmt --check` clean; `cargo clippy --all-targets` warning-free.
- Run-4 commits: `064b64a` (patch table), `39b6584` (crossings), `bd05bdf`
  (group pass wired), plus the spec commit for §7.5.

# Required reading

1. `spec/boolean-ops.md` §7.1–§7.5, especially §7.5's two local rules.
2. `spec/acceptance.md` §8 (what Tier 2 requires today).
3. `notes/design-decisions.md`: the run-4 entry (identity table; nested-region
   fallback; kissing-union diagnosis).
4. `src/patch.rs` and the Phase 4.5 helpers in `src/boolean.rs`.

# Work plan

## Step 1 — acceptance page first

Add to `spec/acceptance.md` §8:

- **Face contact**: two 10³ cubes, one translated `(10,0,0)` — union is **one
  solid** of volume 2000, watertight; intersection empty.
- **Curve contact**: one translated `(10,10,0)` — union `num_solids() == 2`,
  each component watertight; intersection empty; difference volume unchanged.
- **Point contact**: one translated `(10,10,10)` — same as curve contact.
- **Nested region**: a solid with an island inside a hole (planar analogue of a
  glyph counter) — volume and solid count correct, watertight.

Keep them as black-box cases with the existing oracles. No implementation in
this step.

## Step 2 — containment depth in the emitter

Replace the `region.loops.len() > 2 → NotHandled` bail-out in
`emit_patch_face` with depth assignment:

- for each loop, count how many other loops contain a probe point;
- a loop is an **outer** when its depth is even, a **hole** when odd;
- attach each hole to the innermost containing outer; emit one face per outer.

Probe points must be offset into the loop's interior, not a vertex (a shared
vertex is ambiguous when loops touch).

**Acceptance**: a planar island case (square outer, square hole, smaller square
island inside the hole) emits two faces with correct winding; the flush-pocket
and contained-outline cases stay green; the `A`-glyph flush case still passes
(it may still use the legacy path — that is fine and expected until curved
groups land).

## Step 3 — abutting coplanar neighbours

Group detection currently requires `faces_overlap` (a point of one outline
inside the other), which misses coplanar faces that merely abut along an edge.
Extend detection to coplanar cross-operand pairs whose domains abut, and let the
existing 2D algebra produce the merged outline (union of abutting rectangles is
one rectangle).

This is what makes kissing-face union come out as **one solid**: the shared
contact face becomes interior (§7.1 anti-aligned union) and the two operands'
coplanar side faces merge, so the crease edge is no longer a boundary edge.

**Acceptance**: kissing cubes union → `num_solids() == 1`, volume 2000,
watertight/manifold; delete the `xfail` marker. Kissing intersection stays empty.

## Step 4 — §7.5 realisation (curve and point contact)

Implement the two local rules:

1. **No splitting from a boundary-located cut.** When building a face's cut
   list, drop a cut whose midpoint lies on that face's rim — it cannot divide the
   face, and applying it produces dangling edges. Keep cuts whose midpoint is
   strictly interior.
2. **Strict `Inside` only.** Classification must not treat `OnBoundary` as a
   witness of overlap. Leave the current `Topology` error in place for a sample
   that lands on the boundary; only relax it if a contact case actually hits it,
   and record why.

**Acceptance**: for both the `(10,10,0)` and `(10,10,10)` cases — union
`num_solids() == 2` with each component watertight and manifold, total volume
2000; intersection `num_solids() == 0` and `mesh()` raises; difference volume
1000 with the minuend's faces intact; `select_contains` picks the component
containing a probe. No shared b-rep edge or vertex between the two components.

## Step 5 — optional M5.d, only with budget to spare

Native `build_cylinder`/`build_cone` on `Surface::Cylinder`/`Cone` plus uv-grid
curved meshing per `meshing-export.md` §4.3. Curved acceptance volumes must keep
passing with the analytic builders.

# Acceptance

- `cargo test` green, **zero ignored**; `pytest` green with **zero xfail**.
- Steps 1–4 acceptance above all green.
- Tier 2 cases from run 4 unchanged: overlapping-cube union 1500, intersection
  500, difference 500, all exact and watertight; flush and poke glyphs green.
- No `Unsupported` from a planar coincident or contact case.

# Tier declaration

**Tier 2** is already met per `spec/acceptance.md` §8. If steps 1–4 land, state
"Tier 2, contact and loop-topology gaps closed"; if a step fails, keep Tier 2 and
name the gap as "present but not accepted". M5.d is not a gate. Do not claim
Tier 3 (M6 is untouched).

# Test contract

- Tier (a) inline Rust tests may be rewritten as internals change; tier (b)
  `tests/` Python tests may not be weakened, skipped, or deleted. Removing an
  `xfail` because the code was fixed is required.
- Oracles: watertightness from triangle edge incidence, manifold orientation,
  divergence-theorem volume against analytic values, solid counts, containment
  probes. Never the kernel's mesher alone.
- If the spec is ambiguous, choose the simplest option consistent with
  §7.1–§7.5, record it in `notes/design-decisions.md`, continue.

# Process guards

- Do **not** add a weld/repair pass, and do **not** unify coincident geometry
  across solids that stay separate (§7.4/§7.5).
- Do **not** disable the `OnBoundary` error to make a test pass.
- Do **not** widen the group pass to curved boundaries; that is the deferred
  §7.4 extension.
- If step 3 regresses planar or glyph behaviour, stop and report the failing
  case rather than iterating blindly.

# Budget and stop rules

- Cap **$11.00** total; `uv run ~/tools/spend.py --cap 11`. Baseline $5.09.
- Check spend after each step.
- At **$8.50** start the summary alongside the current step; start no new step.
- At **$9.50** freeze features: finish the current step, consolidate, summary.
- At **$10.25** stop feature work: fix only breakage, write, push.
- At **$11.00** or a non-zero `spend.py`, stop immediately and report.

# Non-goals

- Curved coincident groups (surface uv map, seam windows, polyline sampling).
- M6 (torus, NURBS fallback, tangency policy), STEP, performance work, cosmetic
  refactors, viewer changes.
- Do not edit `goal.md` or `AGENTS.md` (except an outright error, noted). Do not
  write `~/wiki/`.

# Stop and report

1. Run the full suite; record exact counts and the tier statement.
2. Update `notes/run-status.md` and write `notes/unsupervised-<date>.md`: tier,
   steps completed, what works, what does not, counts, final spend, decisions and
   surprises, next steps, and what a wiki proposal would have said.
3. Commit on the work branch and push it.
4. Email **jefwagner@gmail.com only**, subject `[jefscad2] unsupervised run
   <date>`, same content plus the final spend line, via
   `msmtp -t < summary-email.txt`. If it fails, say so in the committed summary
   and stop.

# First action

Confirm the baseline (64 passed / 0 ignored, 62 passed / 1 xfailed, fmt and
clippy clean), record the starting commit and the $5.09 spend baseline in
`notes/run-status.md`, commit the approved goal, then begin Step 1 with the
acceptance page.
