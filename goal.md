# Approval status

**Approved**
2026-11-26 08:41 local time
Jef

Branch: `agent/boolean-transform` (create it from `main` before the first commit
if it does not exist). Work on this branch. Do not merge to `main`; push the
branch.

Budget (Claude Code on jef's Pro plan — dollar spend is not observable; see
`AGENTS.md` → Budget): **6 ordered steps, at most 14 commits, at most 3 hours
wall-clock** from the recorded start time. Do not use `~/tools/spend.py`.

# Goal

Make `translate`, `rotate`, `scale` (and the other transform methods of `Node`)
work on the **result of a boolean or a selection**, by transforming the compiled
b-rep. Today they raise `Unsupported: transform of a boolean result is not
implemented` / `... of a select result ...` (the `NodeData::Boolean` and
`NodeData::Select` arms of `compile_node_uncached` in `src/py.rs`). Everything
else works because `compile_node(id, xform)` hands the accumulated `Mat4` down to
the primitive builders (`build_cuboid`, `build_cylinder_exact`, …), which apply it
once.

## Design (decided up front)

1. **One rule table in `src/geom.rs`**: how each geometric entity transforms under
   an affine map `M`. It is the single source of truth (spec `geometry.md` §5), used
   now by the b-rep transform and later by STEP export and the NURBS fallback:
   - `Surface::transformed(&self, m: &Mat4) -> Result<(Surface, UvRemap)>` where
     `UvRemap` says how the natural `(u, v)` of the new surface relates to the old
     (per-axis scale and offset, a sign for a reversed direction). The *point* map
     is always `S'(remap(u, v)) = M · S(u, v)`; a surface that cannot be
     represented gives `Err(Unsupported("non-uniform scale of <surface kind>"))`
     naming the kind (and, where useful, the reason).
   - `Curve3::transformed(&self, m: &Mat4) -> Result<Curve3>` for every variant
     (`Line`, `Arc`, `Quad`, `Cubic`, `Ssi` — both `SsiKind::Line` and
     `SsiKind::Ellipse`, an `Arc` under a non-conformal map becoming an exact `Ssi`
     ellipse — and `Numeric`, whose stored samples/tangents are transformed). The
     parameter `t` of an edge never changes, so edges keep `t0`/`t1`.
   - `Curve2::remapped(&self, r: &UvRemap) -> Curve2` for every variant (`Line`,
     `Arc` — becoming `Ellipse` under an unequal axis scale —, `Ellipse`, `Quad`,
     `Cubic`, `Ssi`, `Numeric`).
2. **`Context::transform_set(set, m)`** (`src/brep.rs` or a new `src/transform.rs`):
   transforms the vertices, every edge's curve, every surface (once, not per face),
   every coedge's pcurve (remapped by its face's surface), the face senses (flipped
   when `det m < 0`: the surface normal `∂u × ∂v` maps to `det(M) · M⁻ᵀ n`), and
   scales the tolerance fields that are lengths. Colors, provenance, edge classes,
   topology and ids are untouched. It returns a new `Context`/`SolidSet` view
   (clone, then transform in place).
3. **Wiring**: the `Boolean` and `Select` arms compile their operands with the
   *identity* (so the compiled result is cached once and shared by all placements)
   and, when `xform != identity`, clone the result and `transform_set` it. Transforms
   of transforms already collapse to one `Mat4` and are applied once.
4. **No leaf push-down fallback.** When the rule table cannot represent a surface of
   the *result*, the error is the named `Unsupported("non-uniform scale of
   <surface>")` (pre-Tier-3 rule of spec §5). A surface the boolean removed does not
   count: `scale(difference(sphere, big_box), …)` works because no sphere face
   remains, while the same scale applied to the sphere primitive itself is an error.

The existing coedge consistency check (`validate_set`: "coedge pcurve is
inconsistent with its 3D curve") is the oracle for every pcurve remap: it must keep
passing, with no loosened tolerance, after any transform.

## Rule table to implement (check it against `spec/geometry.md` §5 and fix the spec where the code finds it wrong)

| Entity | Rigid + uniform scale (always exact) | Non-uniform / general linear |
|---|---|---|
| Plane | `p0`, `u_dir`, `v_dir` transformed (uv remap carries the scale) | same, exact |
| Extrusion | as in §5: profile mapped by the 2x2 part, height by the image of `z` | exact when the extrusion direction stays perpendicular to the images of the profile axes; an oblique image gives `Unsupported` naming the reason |
| Cylinder | axis/ref/radius, `v` scaled | stays a cylinder for `diag(s, s, sz)` times a rotation; otherwise an elliptic-wall `Extrusion` (same `u`: eccentric anomaly = angle) |
| Cone | axis/ref/half-angle, apex | cylinder-like `diag(s, s, sz)` keeps a cone (half-angle changes); otherwise `Unsupported("non-uniform scale of cone")` |
| Sphere | centre/radius | `Unsupported("non-uniform scale of sphere")` |
| Torus | centre/axis/radii | `Unsupported("non-uniform scale of torus")` |
| Mirror (`det < 0`) | an orientation-reversing similarity; keep `(u, v)`, flip the face sense | per the rows above; extrusions whose frame becomes left-handed: try reversing the profile; if not cheap, the spec's existing `Unsupported("reflection of an extrusion")` |

(An NURBS fallback would make every row exact later: an affine image of a rational
surface is a rational surface with the same weights. Do not build it in this run, but
keep `Surface::transformed`'s signature able to return one.)

# Starting state

- `/workspace`, branch from `main` (`e63f1b7`). Baseline: `cargo test` 205 passed
  / 2 ignored; `pytest` 1860 collected, 0 failures, 35 xfailed, ~4 min (the
  extension is built optimised, `pyproject.toml` sets `profile = "release"`; the
  first `uv run maturin develop --features extension-module` takes ~35 s); fmt and
  clippy clean. Re-measure and record numbers and the start time (`date`) in
  `notes/run-status.md`.
- Read first: `notes/coverage/README.md` and `02-primitives-transforms.md`,
  `notes/design-decisions.md`, `notes/remaining-work.md`, `spec/geometry.md` §3–§6
  (surfaces, uv conventions, §5 transforms), `spec/python-api.md` (transforms,
  selection), the run reports `notes/unsupervised-2026-11-26-non-uniform-scale.md`
  and `…-revolve-torus.md`.
- Relevant code (search by name; lines drift): `src/geom.rs` (`Surface`, `Plane`,
  `Extrusion`, `Profile2`, `Cylinder`, `Cone`, `Sphere`, `Torus`, `Curve3`,
  `SsiCurve3`/`SsiKind`, `NumericCurve`, `Curve2`, `SsiPcurve2`, `NumericPcurve2`,
  `ProjectSurface` (derived from a surface at use; check whether anything stores one),
  `Ellipse2`/`Ellipse3`), `src/brep.rs` (`Context` arenas, `rebuild_indices`,
  `validate_set`, `import_context`), `src/compiler.rs` (`build_*_exact`,
  `uniform_frame`, `build_extrusion`: the existing per-primitive handling of `xform`
  that the rule table must agree with), `src/py.rs` (`compile_node*`, `CompileKey`,
  `SelectKind`), `src/tolerance.rs`.
- The b-rep result of a primitive built directly at `M` (`build_xxx(…, M)`) is the
  oracle for the b-rep transform of the same primitive built at the identity: they
  must agree (face count, surface kinds, point evaluations at sample `(u, v)` under
  the remap, volume, bbox).
- Tests that mention the limitation: grep for `transform of a`, `not implemented`.
  Some earlier tests build operands at a scale instead of scaling a boolean
  (`tests/test_coincident_partial.py` uses a module-level `_S`); once this works,
  simplify them where clearly cleaner but do not weaken them.
- Scale rules (`spec/boolean-ops.md` §11.1): tolerances relative to the geometry,
  dimensionless thresholds never multiplied by a length. Every new case must also
  pass at 1e-3 and 1e3 (planar-only cases also at 1e-6 and 1e6).

# Steps (do in order; each ends with a green, committed tree)

Green means: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`,
`cargo test --features extension-module --lib`, and, after
`uv run maturin develop --features extension-module`, `pytest -v` all pass
(existing xfails may stay). New tests expected to fail until a later step are
marked `xfail`/`#[ignore]` with a reason naming that step and un-marked in it.

## Step 1 — Probes and the rule table (tests and spec first, no kernel changes)

New `tests/test_boolean_transform.py`: for each of a set of parts — planar (L-shape,
box minus box, union of three boxes), curved (cylinder minus a bore, sphere minus a
box, a revolve with a groove, an extruded stadium with a hole, a Steinmetz
bicylinder), engraved (a die face with a glyph via `dice.engrave_on_face`), selection
results (`select_largest` of a two-body union, `select_closest_to`,
`select_contains`) — apply `translate`, `rotate` (about x, y, z and an oblique axis),
uniform `scale`, non-uniform scales (`(2,1,1)`, `(1,1,3)`, `(2,3,1)` and a rotation
followed by one) and a mirror, and compare with **the same part built at its place
directly** where that is possible (transform the operands, then boolean): volume
(1% for curved), bounding box, watertight/manifold, solid count, face count. Also a
transformed boolean as an operand of a further boolean, a transform of a transform,
colors, `repr`/`str`. Mark all xfail with the observed error; record the table
(case → error) in `notes/run-status.md`; add rows to
`notes/coverage/02-primitives-transforms.md`.

Rewrite the `spec/geometry.md` §5 table and text as the full rule table above
(surface, curve, pcurve remap, sense, tolerance), including which results need which
named error. A Rust test module for the rules is added in Step 2.

## Step 2 — `geom.rs` rules

`UvRemap`, `Surface::transformed`, `Curve3::transformed`, `Curve2::remapped`, with
unit tests: for each surface kind and each of {rotation, translation, uniform scale,
`diag(s, s, sz)`, general non-uniform scale, mirror} the transformed surface evaluated
at the remapped `(u, v)` equals `M · S(u, v)` at a grid of points; normals agree up to
the sign rule; each `Curve3` variant under each map equals the mapped points of the
original at sampled `t`; each `Curve2` remap equals the mapped uv of the original at
sampled `t`; the unsupported rows return the named error. No b-rep wiring yet.

## Step 3 — `Context::transform_set`, rigid and uniform scale

Implement the b-rep transform and wire the `Boolean` and `Select` arms (compile at the
identity, clone, `transform_set`). Check: `validate_set` passes; sets of every shape
in the probe matrix under rigid + uniform maps equal the same part built in place;
`Select` picks in the child's frame (placement-independent). Un-xfail what this
fixes; update the tests that asserted the old error.

## Step 4 — Non-uniform scale and mirror

The non-uniform rows (cylinder → elliptic wall, extrusion maps, cone with
`diag(s, s, sz)`) and the mirror (sense flip; extrusion handedness per the table).
Named errors for the unsupported rows, naming the surface kind. Cases where the b-rep
transform must succeed although building the part at its place cannot: a sphere minus
a big box (no sphere face remains), a Steinmetz bicylinder stretched along an axis,
a ball with a cylindrical bore through the axis that is stretched along the bore
axis (no: a stretched sphere face remains → named error; keep it as an explicit
test of the error). Fix what the probes show; never a wrong solid.

## Step 5 — Scale sweep, patterns, cost, end to end

Parts placed at scales 1e-6..1e6 (planar) and 1e-3..1e3 (curved); a pattern (the
same engraved part placed 12 times on a circle) with timings: one compile plus 12
transforms must be close to one compile, recorded; a transformed boolean unioned
with another placement of itself (touching and coplanar placements exercise the
coincident rules); two end-to-end parts. Make sure the compile cache hands out
the identity-compiled boolean to every placement and that transforming does not mutate
the cached `Context` (clone first).

## Step 6 — Docs, notes, report, push, email

Update `spec/python-api.md` (transforms of boolean and select results; which
non-uniform maps are accepted), `spec/geometry.md` (the final rule table, the
b-rep-level transform), `notes/coverage/*`, `notes/remaining-work.md` (baseline,
track 5: the rule table is where a NURBS fallback plugs in), `AGENTS.md` status counts,
`notes/run-status.md`, and the run report
`notes/unsupervised-<date>-boolean-transform.md` (what changed, matrix before/after,
decisions, timings, stalls, open items, suggested next work, including whether the
primitive builders should be reduced to "canonical primitive + `transform_set`"). Final
green check. Commit, push `agent/boolean-transform`, write `summary-email.txt` (steps,
commits and wall-clock used) and send it with `msmtp -t < summary-email.txt`
(subject "[jefscad2] unsupervised run <date> — b-rep transform of boolean results").
Do not commit `summary-email.txt`. Do not merge to `main`.

# Constraints

- Keep the tree green after every step; commit after each step (more commits
  allowed up to the limit). Commit identity is the bot; message style: short
  summary line plus body.
- Stall rule: after two failed attempts at the same sub-problem, record the
  findings in `notes/`, mark the cases `xfail` with the reason, and move on.
- Never trade correctness for a passing test: an unsupported case must give a
  named error, not a wrong solid. A `Curve3`/`Surface`/`Curve2` variant that the
  transform does not handle must be a compile-time-exhaustive `match` arm returning
  an error, never a catch-all that passes the entity through unchanged.
- Do not change the semantics of existing tests; do not loosen tolerances to pass.
- Do not change the public Python signatures; the transform methods stay the same.
  Do not refactor the primitive builders in this run (they keep applying `xform`
  themselves); the new rule table must agree with them, and the comparison tests
  enforce it.
- If a usage-limit message appears, stop starting new work, commit, and write the
  summary email immediately.

# Definition of done

- `translate`, `rotate`, `scale` (uniform and, where the table allows it,
  non-uniform) and a mirror work on boolean and select results, and the results equal
  the same part built at its place directly (volume, bbox, solid count, watertight,
  manifold, face count) over the probe matrix at the stated scales.
- Every row of the rule table that is unsupported gives a clean named error naming the
  surface kind; cases where the boolean removed the unscalable surface succeed.
- The rule functions are in `geom.rs`, unit-tested against point evaluation, and
  exhaustive over every `Surface`, `Curve3` and `Curve2` variant.
- A 12-placement pattern of an engraved part works, with timings reported; the cached
  compiled boolean is not mutated.
- Docs, coverage matrices and the run report are updated; the branch is pushed; the
  summary email is sent; and the final counts are reported honestly, including every
  remaining xfail and open item.
