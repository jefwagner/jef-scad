# R2: non-manifold results — options and decision

> Brief `brief-2026-12-16-r2-policy.md`, Part 2, on `agent/r2-policy` from
> `dev` at `670ffbc`. Written 2026-12-16 in a `pair` session with jef.
> No kernel change: this note and the spec text it led to only.

## Decision (jef, 2026-12-16)

**Option B, split, with option A's named error as the fallback.** A result
that touches itself or another solid along a curve or at a point is returned
as manifold solids that share geometry but not topology: an edge used by
2k faces becomes k edges, and loops that touch at a point get coincident but
distinct vertices. Where the kernel cannot pair the faces unambiguously, it
fails with a named "non-manifold result" error that gives the contact's
location; it never fails with "open result" for this. Recorded in
`spec/boolean-ops.md` §7.5 and `notes/spec-decisions.md`; the goal that
implements it is order item 5 in `notes/remaining-work.md`.

## The evidence

Probes in this session (run from stdin, nothing kept); grid cells from
`tests/grid_xfail.toml` (30 pinned on R2); xfails from `notes/state-2026-12.md`
1c ("Non-manifold contact", 8).

### Contacts that already work as §7.5 says

| Example | Result | OCP read-back |
|---|---|---|
| `union(box(0,1)³, box([1,2]²×[0,1]))`: two cubes share an edge | 2 solids | 2 solids, valid |
| the same, sharing only a vertex | 2 solids | 2 solids, valid |
| a cube standing on its edge on a box top; a cylinder lying on a box; a cone's apex on a box | 2 solids | valid (cylinder case read back) |
| two external cylinders touching along a line (`test_coincident[cylinders-external-union]`) | 2 solids | — |
| a cube minus two blocks that meet at one vertex: one solid touching itself at a point | 1 solid | 1 solid, valid |
| a box minus a blind cylinder tangent to a side: a zero-thickness wall along a line | 1 solid | 1 solid, valid |

So the operand-contact rule and the self-touch identity rule of §7.5 hold
whenever the contact is not *made by the operation's own cuts*. What fails is
below.

### What fails, by kind

**Kind 1. A difference leaves two pieces that touch along a curve.** One
cut edge is used by all four faces around the contact.
- Minimal: `difference(box([0,2]²×[0,1]), union(box([0,1]²×[-1,2]), box([1,2]²×[-1,2])))`
  should be two unit cubes touching along x = y = 1. Today: "open result:
  edge 58 has 4 coedges", the edge from (1,1,0) to (1,1,1).
- Grid: the 16 X-COCY cells (`equal-radii`, all `a-b` or `b-a`): e.g.
  `cylinder:cone:a-b:equal-radii` leaves a ring that touches the slab below
  only along the cone's base circle. 12 say "4 coedges", 4 rotated ones
  "3 coedges" (the same contact, one coedge lost to roundoff).
- xfails: `test_sweeps_cut_through_the_axis_at_other_angles[{cone,sphere}-x<0-1.83]`,
  two wedges touching along the axis.

**Kind 2. A difference leaves one solid touching itself along a curve.**
- Minimal: a 3×3×1 plate minus two unit square holes meeting at the line
  x = y = 1.5. Today: "edge 31 has 4 coedges".
- Same mechanism as kind 1; whether the pieces are one solid or two depends
  only on what connects them elsewhere.

**Kind 3. A tangent contact cuts the other operand's face.** A curved face
tangent to a plane along a curve that is also its own edge: the section
finds the tangent curve, splits the plane's face there, and the split edge is
unified with the curved solid's edge.
- Grid: the 7 X-KISS cells, all `union:touch` with `rv-arc-off` (a half torus
  whose top circle is tangent to the plane it stands on or carries):
  `box:rv-arc-off:union:touch` gives "edge 12 has 4 coedges" along the circle
  r = 0.3. The same pair under `difference` passes.
- Contrast: a cube's edge or a cylinder's line on a box face (above) is not
  cut in, and works.

**Kind 4. A face whose loops touch at a point.**
- xfails: `test_coincident[cylinder-in-cylinder-{difference,union}]` × 3
  scales: a cylinder internally tangent to a larger one pinches each cap (the
  hole's circle touches the outer circle at one point), and the difference
  touches itself along the tangent line. Today: "face loops 0 and 1
  intersect", raised by the mesher, not by b-rep validation: the touch point
  is a vertex of neither loop, so the polylines cross there.

**Not R2: the 7 X-COPL-C cells.** `cylinder:ex-arc:intersection:coincident`
and kin fail with "edge has 3 coedges": a coplanar patch with a curved
outline (dimension 2), which §7.1 Tier 2 leaves to the keep/drop rule. They
belong with the curved coplanar merge, not with this policy; the
implementing goal should re-tag them.

### What §7.5 and the design records say today

- `spec/boolean-ops.md` §7.5: the rule goes by the contact's dimension. For
  dimension ≤ 1 the operands stay separate (union keeps two solids,
  difference leaves A unchanged, intersection is empty), realised by two
  local rules: a cut on a face's own boundary contributes no split, and
  classification keeps or drops on strict `Inside` only. A solid touching
  itself keeps two distinct face and edge objects; it is not split into
  shells.
- `notes/design-decisions.md`: contact is resolved by the coplanar pass —
  abutting coplanar faces merge only when the operands also share a
  positive-area patch (the **coplanar merge gate**); and **step-1 vertex
  snapping** is gated on positive-area contact, so touching operands keep
  separate vertices.
- Where the code rejects:
  - reassembly (`src/boolean.rs`, `reassemble`): every edge of the kept
    faces must have exactly two coedges, otherwise "open result: edge N has
    k coedges" (kinds 1–3);
  - `Brep::check_edge_manifold` (`src/brep.rs`): the same invariant on a
    finished solid;
  - the mesher's loop check (`src/mesher.rs`): "face loops i and j
    intersect" (kind 4).

The policy gap is narrow: §7.5 states the outcome, but says nothing about
contacts the operation creates, where one edge object ends up shared by four
faces.

## The options

### A. Refuse

A named error, "non-manifold result", with the contact's location (and the
faces), stable and listed in the matrix.

- Cases: kinds 1–4 become the named error instead of "open result" or "loops
  intersect". To be applied *everywhere*, it would also have to refuse the
  contacts that work today (two touching cubes, the self-touching pocket),
  which are correct and read back valid: a regression, unless A is limited
  to what fails now.
- STEP, mesh, printing: nothing is produced.
- Grid: the 23 kind 1 and 3 cells become expected-error cells (a pass if the
  grid grades a named error as the answer); no volume is checked.
- Size: small — classify the failing edge and change the message. Risk: low;
  but every user who stacks a part on a torus or cuts a part into touching
  halves gets an error.

### B. Split

Return manifold solids that share geometry, not topology.

- Kinds 1–3: at reassembly, an edge with 2k coedges is split into k edges.
  The faces around it are sorted by angle about the edge; each pair of
  neighbours that bounds the same material wedge keeps one edge. Touching
  pieces become separate solids (kind 1) or one solid with two coincident
  edges (kind 2), which is exactly the state §7.5 already allows.
- Kind 4: insert a vertex at the touch point on both loops, distinct
  objects at one position, and let the mesher accept loops that meet at
  coincident vertices.
- STEP: unchanged entities, one `MANIFOLD_SOLID_BREP` per solid. Probed: OCP
  reads touching solids and self-touching solids back as valid with the
  kernel's solid count.
- Mesh and printing: per-solid meshes stay watertight and manifold, as they
  are today for touching cubes. A slicer sees two shells meeting along a
  line, the same as for two parts placed in contact; one welded part needs a
  real overlap, which is the user's call.
- Grid: the 16 X-COCY and 7 X-KISS cells should pass with closed-form
  volumes; the 8 xfails should pass with the expected solid counts.
- Size: one goal. Reassembly pairing (radial sort, then duplicate the edge
  and its vertices per pair), kind 3's tangent cut, kind 4's vertex
  insertion and mesher tolerance, regression tests. Risks: the radial order
  is ambiguous where two faces are tangent along the contact (kind 3: a
  torus tangent to a plane), so pairing needs a second-order tie-break, or
  the edge cannot be paired; kind 4 touches the mesher's loop invariant.

### C. Non-manifold b-rep

Allow edges with more than two coedges (a radial-edge structure).

- Cases: all four representable as one body.
- STEP: no longer a solid — a `SHELL_BASED_SURFACE_MODEL` or
  `NON_MANIFOLD_SURFACE_SHAPE_REPRESENTATION`. OCP would read shells, not a
  valid solid with a volume; the grid's read-back and every volume check
  would fail by construction.
- Mesh and printing: `is_manifold()` fails; slicers repair or reject
  non-manifold meshes.
- Grid: none of the 30 cells would pass as graded.
- Size: the largest — the DCEL invariants, `check_edge_manifold`,
  classification, the mesher and export all change. Risk: high, and it runs
  against the spec's "a b-rep solid is a manifold" rationale.

## Recommendation (the agent's)

B, with A's named error as the fallback where the faces around an edge
cannot be paired unambiguously. B is §7.5's existing answer extended to
contacts the operation creates; it keeps every invariant, every STEP entity
and every passing result, and the probes show OCP already accepts its
output. The fallback keeps the ambiguous tangent cases honest instead of
"open result". jef chose this on 2026-12-16 (above).

## What the implementing goal must flip

- Grid: the 16 X-COCY and 7 X-KISS cells pinned on R2 pass (23 cells); the 7
  X-COPL-C cells move to the curved coplanar merge.
- xfails: `test_coincident[cylinder-in-cylinder-{difference,union}]` × 3
  scales and the two sweep wedges (`{cone,sphere}-x<0-1.83`) pass, with the
  solid counts B gives.
- `test_boolean_errors`: the skipped "open result" case is replaced by a test
  of the named "non-manifold result" error on an input the fallback refuses;
  "open result" stays an internal-error message no input reaches by design.
- New regression tests for kinds 1–4 from the minimal examples above.
