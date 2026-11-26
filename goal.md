# Approval status

**Approved**
2026-11-26 10:52 local time
jef

Branch: `agent/gap-closeout` (create it from `main` before the first commit if it
does not exist). Work on this branch. Do not merge to `main`; push the branch.

Budget (Claude Code on jef's Pro plan — dollar spend is not observable; see
`AGENTS.md` → Budget): **6 ordered steps, at most 14 commits, at most 3 hours
wall-clock** from the recorded start time. Do not use `~/tools/spend.py`.

# Goal

Close three known failures left over from the last runs. Each has an existing test
that is an xfail or a named-error expectation, so "done" is concrete: the test
passes (and any other cell of its matrix that the fix unlocks). The three items are
independent; do them in the order below, and apply the stall rule per item.

1. **Conic parameter shift** — a rotation followed by a non-uniform scale of circles and
   cylinders is a named error (`ValueError`: "non-uniform scale of a cylinder (the map is
   not diagonal in its frame: it shears it)", "…a circular arc turns its axes oblique…",
   "a shear turns a circle or ellipse's axes oblique (a parameter shift is needed)").
   Tests: `tests/test_boolean_transform.py`, the `ERRORS[(part, "rotate-then-scale-x")]`
   cells of `cylinder-bore`, `revolve-with-a-cut`, `stadium-with-a-hole`, `steinmetz`
   (the Steinmetz curve on an elliptic wall stays a named error, see below).
2. **A disc whose centre is on a plate's wall** — `tests/test_coincident_partial.py`
   `KNOWN`: `('disc-on-square-side-aligned', 'a-b')` and `'intersection'` (open result,
   "edge N has 1 coedges"), and `('disc-on-plate-edge-aligned', 'a-b' | 'intersection',
   0.001)` (the same failure at scale 1e-3).
3. **Sphere and torus partial sweeps cut by a plane through the axis** —
   `tests/test_coincident_partial.py::test_partial_sweeps_cut_flush_with_an_end_cap`
   for `shape in ("sphere", "torus")` (the cone and the tube already pass).

# Item 1 — the conic parameter shift (design, to verify)

The kernel's rule table (`geom.rs`: `Surface::transformed`, `Curve3::transformed`,
`Curve2::transformed`, `Profile2::mapped`, `AxisFrame`, `Ellipse3::transformed`) keeps the
edge parameter `t`, so an arc maps to a conic *with the same parameter* only when the
images of its `ref_dir` and `perp` stay orthogonal. A rotation followed by an unequal
scale makes them oblique: the image is `c + A cos t + B sin t` with `A`, `B` conjugate
(non-orthogonal) semi-diameters. Its principal-axis form (`Ellipse3 { a, b, ref_dir,
normal }`, `Ellipse2`) has eccentric anomaly `tau = t - phi` (`Ellipse2::from_conjugate`
already computes the shift in 2D: use or extend it for 3D). So:

- a curve map returns the new curve **and a parameter shift** `phi` (`t' = t + shift`);
  `Curve3::transformed` -> `(Curve3, f64)`; the shift is 0 for everything that already
  works;
- every edge on that curve gets `t0 += shift`, `t1 += shift` (`Context::transform_set`; an
  edge's curve id is shared by the pieces of a split edge, so shift all of them by the same
  amount and key the new curve by `(old id)`);
- every coedge pcurve on such an edge follows: `Curve2::Arc` / `Ellipse` re-phase (an arc
  with a phase is an `Ellipse2` with `rot`, `rx == ry`: check the code that consumes
  `Curve2::Arc` before relying on `Ellipse2` for a circle), `Curve2::Ssi` / `Numeric`
  are rebuilt from the new curve, `Line2` / `Quad` / `Cubic` have a fixed domain `[0, 1]`
  and only ever sit on line/Bézier edges whose shift is 0 (assert it);
- surfaces: the natural `u` of a mapped cylinder (-> elliptic `Extrusion`), of an
  extrusion wall with an arc/ellipse profile and of a shear-remapped plane shifts by the
  same `phi` (`UvRemap { e: phi }`; the remap already has offsets), and a cone / sphere /
  torus with a shear is still the named error (ellipsoid etc.);
- the conic cap pcurves on planes: `Curve2::Arc` under a shearing `UvRemap` (`b != 0`)
  becomes an `Ellipse2` with a shift — the remap carries a shear for planes whose images
  are not orthogonal.

Verify against the part built in place (the oracle in `tests/test_boolean_transform.py`):
volume, bbox, solid and face counts, watertight, `validate_set`. After this, remove the
`rotate-then-scale-x` entries of `ERRORS` for the four parts (keep the Steinmetz curve
case: a numeric curve on an elliptic wall stays refused) and add two or three direct tests
(a rotated, stretched cylinder bore; an arc extrusion; a revolve), at scales 1e-3, 1, 1e3,
plus a mirrored variant. Update `spec/geometry.md` §5 ("What the rules keep and what they
cannot").

# Item 2 — the disc whose centre is on the wall (diagnosis, hypotheses)

Reproduce with `js.difference(box(-2, 2, -2, 2, 0, 1), cyl(0.5, 0, 1, 2, 0))` (a plate
`[-2,2]^2 x [0,1]` and a disc of radius 0.5 centred at (2, 0): a half disc overlaps the
plate) in `tests/test_coincident_partial.py` (`disc-on-square-side-aligned`); `JEF_DEBUG=1`
shows no cut on the plate's top/bottom (`SPLIT FaceId(0) cuts=0`). Known facts from the last
run (verify, do not trust):

- the disc's cylinder is two half faces; the plate's wall plane `x = 2` contains the disc's
  axis and cuts the half faces along two rulings, so the halves' rim arcs are crossed at their
  midpoints `(2, +-0.5, z)`;
- `plane_ellipse_clipped_cuts` (the plate top face against a cylinder half face) finds no
  interval: the section circle lies on the rim of the cylinder face, so a strict "inside both
  faces" test never holds; the code added last run attaches the cylinder face's rim edges
  that lie inside the plate face, but at that time the rim edge is still one whole half arc
  whose middle sits on the plate's boundary, so it is not "inside" and nothing is attached;
- `edge_face_intersections` / `split_edges` should have split the rim arc at the wall plane
  (an edge-face crossing), and apparently did not: find out why (the crossing lies on the
  boundary edge of the wall face? a tolerance? the arc's own face is skipped?);
- the same configuration passes when the centre is off the wall (the half disc is a whole
  cylinder face then).

The likely fixes are (a) split the rim arc at the crossing before the cuts are generated,
so that the sub-arc inside the plate is a whole edge that can be attached; or (b) use a
verdict that is loose for the curved face's own rim and strict for the plane face in
`clip_ellipse_to_faces_with`, then reuse the existing rim edge for the clipped sub-arc.
Whichever it is: no change that makes an existing passing case fail, and the same repair must
work at 1e-3 and 1e3 (the 1e-3 failure suggests an absolute tolerance somewhere: find it).
Un-xfail the four cells; add the stacked boss version (a boss centred on the plate's edge).

# Item 3 — sphere and torus sweeps cut through the axis (diagnosis, hypotheses)

Reproduce with `_SWEEPS` in `tests/test_coincident_partial.py` (a sphere / torus revolved
270 degrees minus `x > 0` or `y > 0`); both fail with "open result: edge N has 1 coedges":

- sphere sweep: the cut arc along the meridian `u = pi/2` (a great circle through the poles)
  ends at `v = -1.5217` instead of the pole `-pi/2` (the cut stops one clip step short, its
  end vertex is not the pole vertex); the cone, whose apex is a single vertex, works;
- an attempt to give the sphere's cuts exact break parameters (`sphere_boundary_params` in
  `plane_ellipse_clipped_cuts`) fixed that arc but broke `test_revolve_matches_primitive_under_a_box_cut[sphere-*]`
  (a sphere cut by a box), and was reverted: find out *why* it broke them before trying again
  (the breaks include the seam plane; the seam of a revolve sphere vs `js.sphere`; faces
  split at the equator `t = 0`);
- torus sweeps: the cut circles in the plane through the axis coincide with a span-boundary
  meridian (one of the two faces' boundary edges, which may be split into two semicircles
  at `v = 0, pi` while the clipped circle is split at the ellipse's own parameters), so the
  cut edge is not reused: check `existing_edge_for_curve` / `attach_existing_edge` for the
  split points.

Un-xfail what is fixed; if the sphere and the torus stall (two attempts each), keep them
`xfail` with a sharper reason and a note in `notes/` listing exactly what was tried.

# Starting state

- `/workspace`, branch from `main` (`abfabec`). Baseline: `cargo test` 218 passed / 2
  ignored; `pytest` 2279 collected, 0 failures, 35 xfailed, 46 skipped, ~5 min (the
  extension is built optimised, `pyproject.toml` sets `profile = "release"`; the first
  `uv run maturin develop --features extension-module` takes ~35 s); fmt and clippy clean.
  Re-measure and record numbers and the start time (`date`) in `notes/run-status.md`.
- Read first: `notes/unsupervised-2026-11-26-boolean-transform.md` (the rule table and its
  limits), `notes/unsupervised-2026-11-26-coincident-partial.md` (the per-cell rules, the
  open disc/sweep cases), `spec/geometry.md` §5, `spec/boolean-ops.md` §7, §7.6, §11.1,
  `notes/coverage/03-surface-pairs.md`.
- Debugging aids: `JEF_DEBUG=1`, `JEF_DEBUG_DCEL=1`, `JEF_DEBUG_ORIENT=1`, `JEF_DEBUG_MESH=1`,
  `JEF_DEBUG_MESH_FACE=<id>`.
- Scale rules (`spec/boolean-ops.md` §11.1): tolerances relative to the geometry, dimensionless
  thresholds never multiplied by a length, per-axis uv tolerances. Every new case must also pass
  at 1e-3 and 1e3 (planar-only cases also at 1e-6 and 1e6).

# Steps (do in order; each ends with a green, committed tree)

Green means: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
`cargo test --features extension-module --lib`, and, after
`uv run maturin develop --features extension-module`, `pytest -v` all pass (existing xfails
may stay). New tests expected to fail until a later step are marked `xfail` with a reason
naming that step and un-marked in it.

## Step 1 — Probes and diagnosis (tests first, no kernel changes)

For each item write the failing tests that do not exist yet and the diagnosis:
(1) direct tests of a rotated-then-stretched cylinder bore, arc extrusion and revolve
(volume, bbox, face counts vs the part built in place; at three scales; a mirrored variant),
`xfail` with the named error; unit tests in `geom.rs` for the conjugate-to-principal image
of a 3D arc and ellipse with a shift (point equality `C'(t + shift) = M C(t)`);
(2) the stacked boss on a plate edge, centred on the edge; (3) a sphere / torus sweep cut
by planes through the axis at other sweep angles (90°, 180°, 270° and 330°, cutters
`x>0`, `y>0`, `y<0`, `x<0`). Diagnose items 2 and 3 with the debug flags and record, in
`notes/run-status.md`, for each failing case the first wrong object (which face, which cut,
which edge has one coedge) and the root cause, as in the previous runs' diagnosis tables.

## Step 2 — Conic parameter shift (item 1)

Implement as designed above; keep every existing result unchanged (the shift is 0 whenever the
images stay orthogonal). Un-xfail the item-1 tests and remove the four `rotate-then-scale-x`
`ERRORS` entries. Update `spec/geometry.md` §5.

## Step 3 — The disc centred on a wall (item 2)

Fix per the diagnosis; all four `KNOWN` cells pass; the earlier disc / boss / stadium cells
of `tests/test_coincident_partial.py` still pass at all scales.

## Step 4 — Sphere and torus sweeps (item 3)

Fix per the diagnosis, sphere first (the pole), then the torus (the reused meridian circle).
Re-run `test_revolve`, `test_plane_curved`, `test_scale_curved` — any regression there means
the fix is wrong.

## Step 5 — Cross-checks and scales

Run the three items' matrices at 1e-3, 1 and 1e3; export the newly working parts to STEP and
check them with `tests/step_reader.py` (a rotated-stretched bore, the half disc notch, a
sweep cut through the axis); add them to the STEP corpus if cheap. Make sure no other
`xfail` was silently fixed or broken (compare the xfail/xpass counts with the baseline).

## Step 6 — Docs, notes, report, push, email

Update `spec/geometry.md` §5 and `spec/boolean-ops.md` §7 (the coplanar cases), `notes/coverage/*`,
`notes/remaining-work.md`, `AGENTS.md` status counts, `notes/run-status.md`, and the run report
`notes/unsupervised-<date>-gap-closeout.md` (what changed, which items closed, which stalled
and exactly why, matrix before/after, suggested next work). Final green check. Commit, push
`agent/gap-closeout`, write `summary-email.txt` (steps, commits and wall-clock used) and send it
with `msmtp -t < summary-email.txt` (subject "[jefscad2] unsupervised run <date> — gap
close-out"). Do not commit `summary-email.txt`. Do not merge to `main`.

# Constraints

- Keep the tree green after every step; commit after each step (more commits allowed up to
  the limit). Commit identity is the bot; message style: short summary line plus body.
- Stall rule: after two failed attempts at the same sub-problem, record the findings in
  `notes/`, mark the cases `xfail` with the reason, and move on. Items 2 and 3 are the likely
  stalls; do not let one starve item 1.
- Never trade correctness for a passing test: an unsupported case must give a named error, not
  a wrong solid. Do not change the semantics of existing tests; do not loosen tolerances to
  pass; do not delete an xfail without the case passing.
- Do not change public Python signatures. No new Rust dependencies.
- If a usage-limit message appears, stop starting new work, commit, and write the summary email
  immediately.

# Definition of done

- Rotation followed by a non-uniform scale works for circles, cylinders (elliptic walls), arc
  extrusions and revolves on boolean results, equal to the part built in place; the Steinmetz
  curve on an elliptic wall is still a named error.
- The four disc-on-wall cells pass at all scales (or the stall is documented with the exact
  findings).
- The sphere and torus sweeps cut through the axis pass (or the stall is documented per shape).
- No regression: the previous xfail/xpass set is unchanged apart from what this run fixed.
- Docs, coverage, the roadmap and the run report are updated; the branch is pushed; the summary
  email is sent; and the final counts are reported honestly, including every remaining xfail and
  open item.
