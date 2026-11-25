# Approval status

**Approved**
2026-11-24 16:34 local time
jef

Branch: `agent/coincident-faces` (create it from `main` before the first commit
if it does not exist). Work on this branch. Do not merge to `main`; push the
branch.

Budget (Claude Code on jef's Pro plan — dollar spend is not observable; see
`AGENTS.md` → Budget): **6 ordered steps, at most 14 commits, at most 4 hours
wall-clock** from the recorded start time. Do not use `~/tools/spend.py`.

# Goal

Make booleans work when two solids share a face or a surface: a boss standing on
a plate, stacked cylinders, a part unioned with a copy of itself, a cylinder
minus a coaxial cylinder of the same radius, two spheres or cylinders touching
along a line. Today all of these fail with a clean error (nothing is silently
wrong), but they are the commonest things a user draws. This is the open core of
roadmap track 4 ("coincident curved faces", `notes/remaining-work.md`) and the
cells `X-COPL-C`, `X-COCY`, `X-COCY-CAP`, `X-TANG-CC`, `S-CY-CY-ST` in
`notes/coverage/05-special-cases.md` and `03-surface-pairs.md`.

Failures at **unit scale** today (probes already exist in `tests/test_probes.py`
as `xfail`, and `tests/test_plane_arc_extrusion.py::test_arc_extrusion_as_tool[boss-on-top-*]`):

- **Touching faces with a curved outline** (union, intersection): a stadium or
  circular boss on a plate top, stacked equal cylinders
  (`cylinders-stacked-union`, `boss-on-top`):
  `boolean: coincident faces in union/intersection are not implemented`.
- **Coincident quadric surfaces**: identical cylinder / sphere / cone as both
  operands (difference, union, intersection), a coaxial equal-radius cylinder
  that is longer, shorter, or covers a sub-range (`cylinder-minus-identical`,
  `cylinder-minus-same-radius-longer`, `cylinder-minus-same-radius-middle`,
  `sphere-minus-identical`, `sphere-union-identical`, `sphere-intersect-identical`,
  `cone-minus-identical`):
  `classification sample lies on the other solid's boundary`.
- **Tangent cylinders**: cylinder inside a cylinder tangent along a line
  (`cylinder-in-cylinder-internal-tangent`: classification error) and two
  cylinders tangent externally (`cylinders-external-tangent-union`: open result,
  edge with 1 coedge). Tangent spheres already work.

What already works and must keep working: coplanar faces with **straight**
outlines (the coplanar-group pass, spec §7.3–7.4, `src/coplanar.rs`), flush tool
caps with curved outlines in *difference* (glyph engraving, `slot-flush-top`),
tangent spheres, point and edge contact (`tests/test_tier2.py`).

# Starting state

- `/workspace`, branch from `main` (`a990636`). Baseline: `cargo test` 199 passed
  / 2 ignored; `cargo test --features extension-module --lib` 206 / 2; `pytest`
  665 collected = 643 passed / 22 xfailed (~5m25s); fmt and clippy clean.
  Re-measure and record numbers and the start time (`date`) in
  `notes/run-status.md`.
- Read `notes/coverage/` first (README, 03, 05): the matrices say where each case
  stands. Update them as cells change.
- Relevant code (search by name; lines drift):
  - `src/boolean.rs`: the "2b. Coincident planar faces (Phase 4.5)" block
    (`coincident_a`, `coincident_b`, `dropped`, `has_straight_coincident_pair`,
    the keep/drop rule for curved boundaries) and, in the candidate loop, the
    `coincident faces in union/intersection are not implemented` and
    `classification sample lies on the other solid's boundary` returns;
    `point_on_face`, `pis::classify_set`; the surface-pair SSI dispatch
    (a pair of identical/coaxial quadrics currently goes to the numeric marcher,
    which has nothing to march).
  - `src/coplanar.rs` (outline algebra, `combine`), `spec/boolean-ops.md` §7
    (coincident faces; read all of §7.1–7.5), §8 (classification, keep table).
  - `src/pis.rs` (`classify_set`: a sample on the other boundary is `OnBoundary`).
- `JEF_DEBUG=1` prints candidate classification (`CAND`, `ONBOUND`), cuts (`CUT`)
  and plane–plane intervals (`PLPL`); use it before guessing.
- The spec in `spec/` is normative; the original jefscad repo is unavailable.
- Scale rules (`spec/boolean-ops.md` §11.1): tolerances relative to the geometry,
  per-axis uv tolerances, dimensionless thresholds never multiplied by a length,
  angles never used as lengths. New code must follow them; every new case must
  also pass at 1e-3 and 1e3.

# Required reading

`AGENTS.md`, `notes/coverage/*`, `notes/remaining-work.md` (track 4),
`notes/unsupervised-2026-11-25-arc-extrusion.md` (open items),
`notes/tolerance-audit.md`, `spec/boolean-ops.md` (§3, §5–8, §11.1),
`tests/test_probes.py`, `tests/test_tier2.py` (flush/kissing/contact cases),
`tests/test_plane_arc_extrusion.py`.

# Steps (do in order; each ends with a green, committed tree)

Green means: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
`cargo test --features extension-module --lib`, and, after
`uv run maturin develop --features extension-module`, `pytest -v` all pass
(existing xfails may stay). New tests expected to fail until a later step are
marked `xfail`/`#[ignore]` with a reason naming that step and un-marked in it.

## Step 1 — Failure matrix (tests first, no kernel changes)

New `tests/test_coincident.py`, parametrized, each case with an analytic expected
volume (1% curved-mesh tolerance), watertight + manifold + expected `num_solids`
(0 solids: `num_solids() == 0`, `mesh()` raises). Cases, each as
union / intersection / difference where meaningful:

- touching curved-outline faces: circular boss on a plate top (union; and
  difference of plate minus nothing-changing), stadium boss, boss partly
  overhanging the plate edge, two stacked cylinders, a cylinder on a cylinder of
  a different radius (partial contact disc), stadium on a stadium shifted so the
  outlines overlap partially, intersection of such touching solids (empty);
- coincident quadrics: identical copies (cylinder, sphere, cone), coaxial
  equal-radius cylinders (longer, shorter, sub-range, offset along the axis with
  partial overlap, touching end to end), cone and sphere variants where the
  geometry allows, a cylinder minus a cylinder that shares only half the lateral
  face;
- tangency: cylinder inside cylinder (internal), two cylinders (external),
  cylinder tangent to a plane face from inside and outside;
- must keep working (green controls): straight-outline coplanar cases, flush
  curved tool in difference, tangent spheres, kissing cubes.

Mark every failing case `xfail` with its exact error text and write a table
case → error in `notes/run-status.md`, **grouped by root cause** (touching
curved outline; coincident quadric surface; tangent contact line; other) so that
Steps 2–4 can target causes. Reuse the probe cases already in `test_probes.py`
instead of duplicating them: move them to the new file (or import them) and keep
the cell references in `notes/coverage/` up to date.

## Step 2 — Touching and overlapping coplanar faces with curved outlines

Extend the coplanar handling of Phase 4.5 so that union and intersection (and
difference, already partly working) of faces whose outlines contain curves are
resolved by outline algebra in the shared plane, as spec §7.3 does for straight
outlines: the coplanar faces are replaced by the merged/clipped region(s), with
shared boundary edges identified. Read how `src/coplanar.rs::combine` handles
segments and how the flush-cap rule keeps curved outlines; prefer reusing the
existing identity/patch machinery over a second mechanism. Typical first target:
`boss-on-top` (union), `cylinders-stacked-union`, intersection of touching solids
(empty result, no error), partial overhang. If curved-outline `combine` is too
big, a documented partial answer is acceptable: e.g. support the cases where one
outline contains the other or they are disjoint (boss fully on the plate, stacked
equal cylinders), and leave partial curved overlaps `xfail` with a diagnosis.
Un-xfail what it fixes.

## Step 3 — Coincident quadric surfaces

Detect, in the surface-pair stage, two faces on the same quadric (cylinder:
same axis line and radius; sphere: same centre and radius; cone: same apex, axis
and half-angle), and handle them like coincident planes: no SSI cut, an overlap
region by uv-domain algebra (the faces share a chart up to an angle offset),
identity decided with the existing machinery, then the §7 keep rules (same-side:
keep one copy in union/intersection, none in difference; opposite-side: the
usual kissing rules). Cover identical operands, longer / shorter / sub-range
coaxial cylinders, and end-to-end contact. Cap faces then resolve through Step 2.
Un-xfail what it fixes. If the periodic uv overlap (seam, arbitrary angular
offset) proves hard, restrict to equal seams first and document.

## Step 4 — Tangent contact lines

Internal and external tangency of cylinders (and any other cheap pair): the
surfaces touch along a line (or a point). Decide in the SSI stage that a tangent
pair contributes a contact line, not a cut: treat as `OnBoundary` contact in
classification (the sample must not be classified from a tangent point) or emit a
degenerate cut edge, whichever the §7.5 rules (degenerate contact) already
prescribe. Targets: `cylinder-in-cylinder-internal-tangent`,
`cylinders-external-tangent-union`. Two attempts per sub-problem; if it stays
failing, keep the `xfail` and record the diagnosis.

## Step 5 — Scale and end-to-end checks

Run every fixed case at 1e-3 and 1e3 (volume scales as `s³`; pattern in
`tests/test_plane_arc_extrusion.py`) and over the wider 1e-6 … 1e6 sweep for two
or three of them (pattern in `tests/test_scale_curved.py`). Fix scale-dependent
failures as mixed-unit bugs (§11.1), not by adding epsilons. Add end-to-end
examples: a plate with a round boss, then a hole through the boss (coaxial, same
radius cuts), a dice-like body with a cylindrical boss engraved with a label on
the boss top.

## Step 6 — Docs, notes, report

- `spec/boolean-ops.md` §7: the coincident cases now supported (curved outlines,
  coincident quadrics, tangent contact), what remains unsupported.
- `notes/coverage/` (X-COPL-C, X-COCY, X-COCY-CAP, X-TANG-CC, S-CY-CY-ST and the
  README "biggest gaps"), `notes/remaining-work.md`, `notes/tolerance-audit.md`
  if thresholds changed, `notes/run-status.md`, and a run report
  `notes/unsupervised-<date>-coincident-faces.md` (what changed, matrix
  before/after, decisions, stalls, open items, suggested next work).
- Final full green check; push the branch; send the summary email.

# Definition of done

- The Step 1 matrix is green except cases explicitly documented as still
  unsupported (each an `xfail` with error text and a one-line diagnosis); at
  minimum the circular and stadium boss unions, stacked equal cylinders, and
  difference/union/intersection of an identical sphere, cylinder and cone pass.
- No previously passing test regresses (the straight-outline coplanar cases and
  the curved flush-difference cases stay green); fixed cases also pass at 1e-3
  and 1e3.
- fmt and clippy clean; docs and notes updated; branch pushed; summary email
  sent.

# Non-goals

- Curved–curved fixes unrelated to coincidence (cylinder minus a parallel
  cylinder, sphere minus a crossing cylinder, cone minus a parallel cylinder,
  symmetric sphere(5) − sphere(3), plane through a cone apex at 1e3).
- New surface types, elliptical-arc segments, non-uniform scale of extrusions,
  arc wall against curved surfaces, STEP export.
- Partial/isolating boolean reassembly; viewer changes; Python API changes other
  than error messages; performance work.
- Degenerate placements through a profile join or seam vertex (not covered by
  the previous run either).

# Constraints

- Follow `AGENTS.md` (unsupervised mode, stall rule: two failed attempts at the
  same sub-problem → record in `notes/` and move on). Keep the tree green and
  commit after each step; commit style is a short summary plus a body, ending
  with the Claude co-author line.
- Do not merge to `main`; do not rewrite history; do not touch `.devcontainer/`.
- If a usage or rate limit message appears, stop starting new work, commit, and
  send the summary email immediately.

# Stop and report

Stop when all steps are done, the budget is exhausted, or work is blocked. Write
`summary-email.txt` (what was done, what was learned, current state, next steps,
budget consumed: steps, commits, wall-clock) and send with
`msmtp -t < summary-email.txt` to jefwagner@gmail.com, subject
`[jefscad2] unsupervised run <date> — coincident faces`. Do not commit
`summary-email.txt`.
