# Approval status

**Approved**
2026-11-26 07:10 local time
jef

Branch: `agent/coincident-partial` (create it from `main` before the first commit
if it does not exist). Work on this branch. Do not merge to `main`; push the
branch.

Budget (Claude Code on jef's Pro plan — dollar spend is not observable; see
`AGENTS.md` → Budget): **6 ordered steps, at most 16 commits, at most 4 hours
wall-clock** from the recorded start time. Do not use `~/tools/spend.py`.

# Goal

Make booleans correct when a face of one operand is **coplanar with part of a
face of the other operand and the two overlap only partly** — the *flush* and
*partial-overlap* cases — and make the result a watertight, manifold solid or a
clean named error, never an open shell.

Two failures drive this run, both currently open:

1. A cutter face flush with part of a face of the target while the cutter also
   crosses the interior elsewhere. Example: an L-shaped box minus a half-space
   whose face lies in the plane of the L's inner wall; and the revolve case
   `tests/test_revolve.py::test_partial_tube_cut_flush_with_a_cap_plane`
   (a 270° tube minus a box whose face is coplanar with one end cap), currently
   `xfail` with an open result ("edge N has 1 coedges").
2. A coplanar partial overlap where one outline has **curves** (a round boss
   over the edge of a plate; two overlapping stadiums), which §7 of
   `spec/boolean-ops.md` still lists as `Unsupported`.

The straight-outline partial overlap (two overlapping cubes, union and
intersection) already works (spec §7.3, `acceptance.md` §8), as do exact
coincidence, containment and touching. **Do not assume where the failure is:**
Step 1 pins the actual failing configurations down by probing (a suspected
cause is that the coincident group's merged outline is built from the two faces
alone, ignoring cut edges that the *other* faces of the same solid pair add to
the shared plane — the L case adds a cut line across the target face and a
flush edge along the cutter's own boundary — but verify before designing).

# Starting state

- `/workspace`, branch from `main` (`d3ed714`). Baseline: `cargo test` 205 passed
  / 2 ignored; `pytest` 1333 collected = 1305 passed / 28 xfailed (~2 min; the
  extension is built optimised, `pyproject.toml` sets `profile = "release"`; the
  first `uv run maturin develop --features extension-module` takes ~35 s); fmt
  and clippy clean. Re-measure and record numbers and the start time (`date`) in
  `notes/run-status.md`.
- Read first: `notes/coverage/` (README, 01, 02, 03), the run reports in `notes/`
  (`unsupervised-2026-11-25-coincident-faces.md`, `…-2026-11-26-revolve-torus.md`),
  `notes/design-decisions.md`, `notes/remaining-work.md` (track 4),
  `spec/boolean-ops.md` (§3, §7 all subsections, §11.1), `spec/acceptance.md` §8.
- Relevant code (search by name; lines drift): `src/boolean.rs` —
  `merge_coplanar_group`, `has_straight_coincident_pair`,
  `attach_coplanar_boundary_edges`, `planes_coincident`, the coincident-group
  detection and footprint classification (`Touch`/`BInA`/`AInB`/`Equal`/`Partial`),
  the DCEL face-splitting (`reverse_cycle`, bounded cycles), the flush-tool rule
  (cuts along a face's own boundary are ignored), `ensure_not_silent_noop`;
  `src/pip2d.rs`; `src/brep.rs`; `src/mesh.rs` (open-boundary error message).
- Debugging aids: `JEF_DEBUG=1`, `JEF_DEBUG_DCEL=1`, `JEF_DEBUG_ORIENT=1`,
  `JEF_DEBUG_MESH=1`, `JEF_DEBUG_MESH_FACE=<id>`.
- The spec in `spec/` is normative; the original jefscad repo is unavailable.
- Scale rules (`spec/boolean-ops.md` §11.1): tolerances relative to the geometry,
  per-axis uv tolerances, dimensionless thresholds never multiplied by a length.
  Every new case must also pass at 1e-3 and 1e3 (planar-only cases also at
  1e-6 and 1e6).

# Steps (do in order; each ends with a green, committed tree)

Green means: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
`cargo test --features extension-module --lib`, and, after
`uv run maturin develop --features extension-module`, `pytest -v` all pass
(existing xfails may stay). New tests expected to fail until a later step are
marked `xfail`/`#[ignore]` with a reason naming that step and un-marked in it.

## Step 1 — Probe matrix and diagnosis (tests first, no kernel changes)

New `tests/test_coincident_partial.py`. A matrix of planar configurations, each
for union, difference (both orders) and intersection, with analytic volumes,
watertight + manifold + `num_solids` checks:

- two boxes overlapping in one corner/edge/face region (aligned and anti-aligned
  coplanar faces — the cases that already pass, as a regression anchor);
- an L-shaped or T-shaped solid (union of two boxes) minus a half-space or box
  that is flush with one of its walls (inner wall, outer wall, top, two walls at
  once), cutter crossing or not crossing the interior elsewhere;
- a notch cut flush with a face boundary on one side; a step (stair) pair;
- a box with a rectangular pocket, plus a block sitting partly over the pocket
  rim (face overlaps the pocket opening and the surrounding rim);
- three solids chained (`union(union(a, b), c)`) with shared coplanar faces;
- curved outlines: a round boss over a plate edge (half on, half off), two
  overlapping stadiums / D-shapes extruded to the same plane, a disc boss
  overhanging a square plate;
- the partial-sweep revolve cases from `test_revolve.py` (270° tube cut flush
  with an end cap plane, three boxes).

Mark failing cases `xfail` with the observed error. For every failing case use
`JEF_DEBUG_DCEL=1`/`JEF_DEBUG=1` to find the first wrong object (which face
group, which cycle, which edge has one coedge). Write the diagnosis table
(case → symptom → root cause) in `notes/run-status.md`, and add the matrix to
`notes/coverage/03-surface-pairs.md`.

## Step 2 — Fix the straight-outline cases

Design the fix from the Step 1 diagnosis, not before. The rule to implement is
the one in `spec/boolean-ops.md` §7.1/§7.3 — shared-plane set algebra on the
*complete* planar arrangement, including edges contributed by the operands'
other faces and by flush boundaries — not a special case per shape. Un-xfail
every straight-outline case; keep the volume, watertightness and orientation
checks. Update the spec §7.3 only if the algorithm differs from what it says.

## Step 3 — Curved coplanar outlines

Extend the same machinery to partial overlap of two coplanar outlines with
curved boundary pieces: cut each outline at its crossings with the other
(arc/line, arc/arc: exact closed form; tangent crossings are skipped as in the
existing conic code), build the merged/removed regions from the resulting
arrangement, and apply the §7.1 table. Boss over a plate edge, overlapping
stadiums, disc over a square plate, in all three operations. Where a case is
degenerate (outlines tangent along an arc, crossing at a corner exactly) return
a named error rather than a wrong solid. Remove the `Unsupported` wording for
this case from §7 / §7.6.

## Step 4 — Revolve and partial-sweep cases

Un-xfail `test_partial_tube_cut_flush_with_a_cap_plane` and add the matching
cases for other partial sweeps (90°, 180°, a torus section, a partial cone and
sphere) cut flush with an end cap and cut by the plane through the axis.
Whatever remains (e.g. the cone meridian through a torus profile vertex) stays
documented as an xfail with its reason.

## Step 5 — Scale, robustness and end-to-end

Run the whole matrix at scales 1e-6, 1e-3, 1, 1e3, 1e6 (planar) and 1e-3, 1,
1e3 (curved); fix the mixed-unit thresholds that surface (record them in
`notes/tolerance-audit.md`). Add two end-to-end examples: the dice target with a
glyph engraved flush with a bevel or step boundary, and a stepped bracket
(union of three boxes, minus a flush slot, plus a round boss overhanging the
edge). Everything left `xfail` in the matrix needs a reason naming what is
missing.

## Step 6 — Docs, notes, report, push, email

Update `spec/boolean-ops.md` §7 (status of partial overlap; algorithm if it
changed), `notes/coverage/*`, `notes/remaining-work.md` (baseline, track 4),
`AGENTS.md` status counts, `notes/run-status.md`, and the run report
`notes/unsupervised-<date>-coincident-partial.md` (what changed, matrix
before/after, decisions, stalls, open items, suggested next work). Final green
check. Commit, push `agent/coincident-partial`, write `summary-email.txt` (steps,
commits and wall-clock used) and send it with `msmtp -t < summary-email.txt`
(subject "[jefscad2] unsupervised run <date> — coincident partial overlap").
Do not commit `summary-email.txt`. Do not merge to `main`.

# Constraints

- Keep the tree green after every step; commit after each step (more commits
  allowed up to the limit). Commit identity is the bot; message style: short
  summary line plus body.
- Stall rule: after two failed attempts at the same sub-problem, record the
  findings in `notes/`, mark the cases `xfail` with the reason, and move on.
- Never trade correctness for a passing test: an unsupported case must give a
  named error, not a wrong solid.
- Do not change the semantics of existing tests; do not loosen tolerances to pass.
- Do not regress the existing coincident-face behaviour (`tests/test_coincident.py`,
  `tests/test_probes.py`, engraving and dice tests).
- If a usage-limit message appears, stop starting new work, commit, and write the
  summary email immediately.

# Definition of done

- The planar flush and partial-overlap matrix (L/T-shapes minus flush cutters,
  pockets, steps, chained unions) passes for union, difference and intersection
  at all five scales, with correct volumes and watertight manifold results.
- Coplanar partial overlap of curved outlines (boss over a plate edge,
  overlapping stadiums) works in the three operations at three scales, or the
  degenerate subcases give named errors.
- `test_partial_tube_cut_flush_with_a_cap_plane` and the other partial-sweep
  flush cases pass or are re-documented with a precise reason.
- Docs, coverage matrices and the run report are updated; the branch is pushed;
  the summary email is sent; and the final counts are reported honestly,
  including every remaining xfail and open item.
