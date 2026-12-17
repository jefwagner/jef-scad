# Unsupervised run 2026-12-17: R3, tangency and degeneracy

Branch `agent/2026-12-17-r3-tangency` from `dev` at `72dc9bf`; goal
`notes/goal-2026-12-17-r3-tangency.md`. First commit 14:20 UTC, code done
15:40, closed about 16:30, about 2 h 10 of the 10 h allowed; 7 commits of the 30 allowed.

**Status: done.** All five groups pass: tangent contact, kind 4, the 8 R3
grid cells and the cone apex (the bar), plus the optional extreme-scale pair.

## What was done

| Step | Commit | What |
|---|---|---|
| 0 | `05a7fd2` | The base recorded (`notes/r3-tangency-base.md`); the half-cylinders probe as a strict xfail |
| 1 | `df3fd98` | Tangent sections are real edges; a coaxial section along an existing edge attaches that edge to the other face |
| 2 | `9811740` | Kind 4: tangent cylinders cut along their contact line; cuts split at other cuts' ends; DCEL ties ordered by bend; one STEP vertex per position |
| 3 | `15b0b07` | A numeric section ends at a cone's apex on the other surface |
| 4 | `d088cde` | A dimensionless plane ∥ axis test (Steinmetz at 1e-6); exact box rejection in the mesher's loop check (cap loop at 1e3) |
| 5 | `582a0b9` | Roadmap, grid report, state §1c, coverage, backlog, AGENTS.md |

**Step 1, tangent sections** (`spec/boolean-ops.md` §3.2, "Tangent
sections"). A plane tangent to a cylinder or an elliptical wall along a
ruling gave no cut. The face's classification sample sits at the middle of
its u range, which for a half cylinder is the crown, exactly on the contact,
so it could read Inside: "edge has 1 coedges", at 90° and 270° only. The
ruling is now a line cut in both faces (`tangent_ruling_cut`), decided by
`TANGENT_REL = 1e-9` of the radius. A coaxial section circle that lies along
a boundary edge of one face (a cone through a torus's equator, the half
torus's corner circle on a tube of the same radius, which was the grid's 8
cells) is never strictly inside that face, so the clip found nothing. That
face's own edges along the circle are now attached to the other face as
cuts (`attach_boundary_edges_on_conic`).

**Step 2, kind 4** (decision 2: split along the tangent line; the mesher
unchanged). Three things were needed, found one after another:

1. Two cylinders with parallel axes whose circles touch now cut each other
   along the tangent ruling.
2. That ruling ends on the hole circle cut into each cap, at the point
   where the hole touches the rim. The circle wasn't split there, so the
   ruling dangled in B's wall. Cuts are now split at other cuts' end
   vertices that lie inside them, where the two share a face
   (`split_cuts_at_cut_ends`).
3. At the touch point the rim and the hole leave with the same tangent. The
   DCEL's angular sort tied and built a zero-area cycle, so rays tied within
   `1e-9` rad (`dcel::TANGENT_TIE`) are now ordered by bend, to second
   order. A unit test checks a crescent in both insertion orders, and it
   fails with the tie-break disabled.

Then OCP read the difference back as invalid. Its STEP reader heals the
cap's figure eight by merging the two coincident vertices at the touch, but
it leaves the wall's copy of the ruling on the old vertex, so the wall's
wire is open. The STEP writer now writes one `VERTEX_POINT` per position
within a solid (`spec/meshing-export.md` §6.4). The b-rep keeps its distinct
vertices (§7.5).

**Step 3, apex.** The bore whose wall passes through the apex has a section
that reaches the apex, where the cone has no normal. The march's correction
failed there and the whole branch was dropped. A branch that nears an apex
lying on the other surface (within 1.5 steps, heading toward it, or 3 steps
if correction fails) now ends there with a boundary stop. OCP reads the
result as valid at 3 scales, within 2e-11 of the closed form.

**Step 4, extreme scale.**

- **Truncated Steinmetz.** Five plane × cylinder tests compared `|n·axis|`,
  a dot product of unit vectors, with `1e-12 × radius`, a length. After
  `rotate_y(π/2)` the axis carries 6e-17 of roundoff, so below a radius of
  1e-4 a cap plane parallel to the axis read as oblique and got no cut. It
  failed at every scale from 1e-5 down, not only at 1e-6. The test is now
  `PARALLEL_DOT = 1e-12`, the old value at unit radius.
- **The cap loop at 1e3.** The mesher's `segments_conflict` used plain
  floating-point `orient2d`. Two collinear pieces of the cap's cut line, on
  either side of the hole, read as crossing through roundoff, at 500, 1000
  and 2000 (not only at 1000). Segments whose bounding boxes are disjoint
  are now rejected exactly, before the orientation tests.

## Test results

Each code commit was checked against the base by script (`compare.py`: every
test and grid cell, both directions). There were no regressions in pass or
fail, and the xfail file stayed consistent (no stale lines, no failing cell
without a line).

| | base (`72dc9bf`) | end of run |
|---|---|---|
| `cargo test --release` | 250 passed, 2 ignored | 251 passed, 2 ignored |
| `pytest` | 2882 passed, 32 skipped, 73 xfailed, 1 xpassed | 2911 passed, 34 skipped, 59 xfailed, 0 xpassed |
| `pytest -m grid` | 5817 passed, 2571 xfailed | 5825 passed, 2563 xfailed |

Final checks at the end of the run (code at `d088cde`): `cargo test
--release` 251 passed, 2 ignored; `cargo clippy --all-targets -- -D warnings`
clean; `cargo fmt --check` clean; after `maturin develop --release`, `pytest`
2911 passed, 34 skipped, 59 xfailed, 0 failed in 6 min 43 s (under 10);
`pytest -m grid` 5825 passed, 2563 xfailed in 5 min 51 s. Against the base:
0 failed, no grid regression, the xfail file consistent. The script's two
"regressions" are the two skips below.

**The two new skips are a change in kind, not a failure.**
`test_boolean_errors::test_classification_failure_names_operation_and_operands`
and `test_uv_domain_failure_has_operand_context` used the bore through the
apex as an input known to fail. By that file's design they skip once the
input works ("pick a new failing example"). Choosing a new input would change
an acceptance test's input and expected spans, which the goal doesn't allow.
It's in the backlog, "From the R3 tangency run", for jef.

## For the catalog

Cases and cells flipped, by group:

| Group | Before | After | Tests |
|---|---|---|---|
| Tangent contact | `ell-tangent-top` ×2 xfail (+1 xpass at 1e-3), torus equator xfail, half-cylinders probe failing | all pass | `test_plane_ellipse_extrusion`, `test_revolve`, `test_r3_tangency` (half cylinders, elliptical wall, half torus) |
| Kind 4 | `test_coincident[cylinder-in-cylinder-{difference,union}]` × 3 xfail | pass, mesh included | `test_r2_split::test_kind4_*` checks `mesh()`; `test_r3_tangency::test_cylinder_internally_tangent_to_a_cylinder` × 3 ops |
| R3 grid cells | 8 strict xfails (`rv-arc-off:rv-arc-off:*:equal-radii:{none,rotate}`) | pass, lines deleted | grid |
| Cone apex | `cone-bore-through-apex` × 3 xfail | pass | `test_r3_tangency::test_bore_whose_wall_passes_through_a_cone_apex` × 3 |
| Extreme scale | `steinmetz-trunc-1e-06`, `revolve-with-a-cut-rz05-sx2-1000.0` xfail | pass | `test_r3_tangency` Steinmetz at 1e-5 and 1e-6, half ring at 500, 1e3, 2e3 |

- The grid: 5817 → 5825 of 8388. Other placements in the matrix: 1855 → 1863
  of 3498 (53.0% → 53.3%), and 78.4% → 78.7% without the gap cells. R3 names
  no cell.
- Lessons worth keeping:
  - **A dimensioned tolerance on a dimensionless quantity fails at scale.**
    `1e-12 × radius` on a dot product held at unit scale and broke below
    1e-4. Grep for that shape when a case fails only at extreme scales.
  - **OCP's STEP healing is per face.** A wire that visits a point twice is
    merged where OCP heals it, and an edge in another face keeps the old
    vertex. Write the topology OCP will end up with.
  - **A failure reported "only at scale X" was a range both times** (1e-5 and
    below; 500, 1000 and 2000). Sweep before believing an isolated scale.
  - **Classification samples at a face's u-mid make symmetric contacts
    worst-case.** A half cylinder's crown is its sample.
- New constants, all recorded in `notes/tolerance-audit.md`:
  `boolean::TANGENT_REL` 1e-9 (relative to the radius), `boolean::PARALLEL_DOT`
  1e-12 (dimensionless), `dcel::TANGENT_TIE` 1e-9 rad,
  `numeric::APEX_ON_SURFACE_REL` 1e-9. No global tolerance changed.

## Current state and next steps

- R2 and R3 are done. The roadmap's next items are the gaps: 1 (extrusion ×
  curved), 2 (a torus against a tilted plane) and 4 (rational NURBS,
  ellipsoid, elliptic cone). Then docs (R7), CI wheels (R8a) and the release.
- For jef:
  - The `test_boolean_errors` skips need a new failing input.
  - Spec §3.2's "unsupported" sentence on a section tangent to a sphere's
    equator or seam is stale for the tested cases (backlog).
