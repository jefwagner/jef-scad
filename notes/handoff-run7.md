# Handoff for run 7 (fresh session start here)

Written at the end of run 6, 2026-10-19. Read this with `spec/` — the spec is
normative and this note only records state and decisions.

## Where the tree is

- Branch `agent/run-2026-10-19`, tip after run 6: the summary commit for
  "convention landed; exact primitives deferred".
- `cargo test`: 64 passed, 0 failed, 0 ignored. `pytest`: 66 passed, 0 xfailed.
  fmt clean, clippy warning-free.
- Spend so far on the experiment: about **$5.49** across six legs.

## What is already true

- Boolean/CSG core is solid: planar and extrusion booleans, the coplanar-group
  pass with the §7.4 identity table (`src/patch.rs`), contact-by-dimension rules
  (§7.5), multi-solid reassembly, selection operators.
- Convention: linear dimensions `0 → L`, circular dimensions centred. `cuboid`
  spans `0..L`. Spec: `python-api.md`, `acceptance.md`.
- Curved primitives are still **tessellated**: `js.cylinder`/`js.cone` are 64-gon
  extrusions/pyramids, `js.sphere` is a 1280-triangle icosahedron. They work in
  booleans *because* they are planar-faced. Removing them is run 7's job and will
  temporarily cost the §8 curved booleans (see below).
- Specs are ahead of the code: `geometry.md` §3.2–3.4 defines the exact surfaces,
  §6/§6.1 the curve taxonomy and the numeric SSI curve; `boolean-ops.md` §3.2 the
  conic SSI cases plus the surface-pair selection table; `meshing-export.md` §3
  and §4.3 the pole handling and the standard patch grid.

## Run 7 plan (in order)

1. `build_cylinder_exact` / `build_cone_exact` — 2 lateral half-faces + caps,
   half-arc rims, seam edges (topology in `notes/design-decisions.md`). Replace
   the 64-gon Python wrappers. Convert the §8 curved tests to
   `xfail(strict=True)` ("curved SSI not implemented; Tier 2 re-earned on exact
   surfaces").
2. `meshing-export.md` §4.3 **step 0**: standard patch grid per face type
   (structured grid for lateral/revolution patches, rim-plus-fan for disks,
   pole-collapsed grid for hemispheres), boundary row exactly the §3 edge
   samples, seams unconstrained, features by dihedral angle.
3. `build_sphere_exact` — two hemispheres, degenerate pole edges — and pole
   meshing. This is why step 2 comes first.
4. Curved-surface PIS/raycast unit tests (hits, misses, tangency, on-boundary)
   plus builder-topology assertions (face/edge counts, every edge two coedges).
5. Only with budget to spare: `project_to_surface` for the three surfaces
   (seam-aware). Not the SSI itself.

## Traps this branch has already paid for

- **Never weld or repair identity after the fact.** `src/patch.rs` decides
  identity up front (one vertex per point, one edge per vertex pair). Do not add
  a weld pass; do not unify coincident geometry across solids that stay separate
  (§7.4/§7.5).
- **Every edge-creation path must reuse an existing edge between the same
  vertices.** Three separate duplicate-edge bugs in run 5 came from this.
- **Snapping is conditional.** Step-1 vertex snapping is enabled only when a
  straight-line coplanar group exists, and only when the operands share a
  positive-area patch; otherwise it unifies vertices across solids that should
  stay separate.
- **A seam is not a special edge.** Features and wireframe come from the dihedral
  angle, never from b-rep edge identity.
- **Curved boundaries are not meshed by ear clipping alone.** A face whose uv
  domain has a collapsed side (the sphere pole) needs the standard patch grid.
