# Mesh triangulation and legalization performance

Status: complete — B0/B1, A0, A1/A1b core, A2/A2b, B2/B3, and final acceptance done
Related: `spec/meshing-export.md` §3–§4, `notes/mesh-refinement-plan.md`,
`notes/mesh-triangulation-slivers.md`, `notes/handoff-steinmetz.md`

## Goal

Two related meshing problems:

1. **Steinmetz/trimmed curved faces are massively over-triangulated**, and their
   mesh area is far above the analytic surface area. Find out whether the coarse
   triangulation, the refinement policy, or both are responsible, then fix the
   trimmed curved-face path.
2. **The first flips-only Delaunay legalization pass is impractically slow on
   large curved meshes.** Identify the hot paths and replace the current
   pass-scanning/global-rebuild approach with something that scales.

The two tracks share the same acceptance surface: watertight/manifold output,
correct volume, sane triangle counts, and finite run times on the die, sphere,
cylinder, and Steinmetz meshes.

## Current measurements

Environment: `cargo test` debug build, Python extension via `uv run` /
`maturin`, default `MeshParams` from the model bbox.

### Baseline mesh sizes

| Mesh | Triangles | Min angle° | Max R/edge | Max aspect | Area | Notes |
|---|---:|---:|---:|---:|---:|---|
| die-Q | 288 | 0.087 | 328.05 | 827.72 | 2480.31 | planar/ruled, known cap slivers |
| Steinmetz bicylinder (r=1) | 60,264 | 0.025 | 1135.66 | 4106.98 | 119.51 | analytic area ≈ 16 |
| sphere r=5 | 3,968 | 5.565 | 5.16 | 10.87 | 313.53 | analytic area ≈ 314.16 |
| cylinder r=3 h=10 | 252 | — | — | — | 244.88 | analytic lateral+cap area ≈ 244.90 |

### Steinmetz decomposition

The bicylinder result has **8 kept cylinder face pieces** (4 from each
cylinder). The mesh order groups 7,533 triangles per source piece:

```text
60,264 / 8 = 7,533
7,533 = 31 × 3^5 = 31 × 243
```

That matches the code path exactly:

- each trimmed curved face has a 3-coedge loop (one seam plus two numeric SSI
  arcs);
- `try_mesh_curved_patch` rejects it because it is not a rectangular standard
  patch;
- `mesh_face` falls back to UV ear clipping, producing **31 coarse triangles**
  per piece;
- `refine_curved_faces` then applies **five unconditional centroid splits** to
  every triangle, adding no deflection test and no size criterion.

Per face piece:

- correct UV-domain area ≈ **1.998** (expected quarter-patch area **2.0**);
- actual 3D area ≈ **14.94**;
- triangle area is concentrated in a small number of long slivers: most final
  triangles have UV/3D area ratios near 0.92, but a few hundred per face span
  curvature with near-collinear UV vertices and contribute most of the excess
  area.

The UV partition is valid; the 3D triangulation is not. Ear clipping produces
long, nearly collinear UV slivers around the densely sampled arc/seam boundary.
Centroid subdivision preserves their aspect ratio, so they keep chording across
the curved surface. That both inflates area and multiplies triangle count
without improving the surface approximation.

### Legalization timing (pre-B1 baseline)

Measured with `Mesh.legalize(planar_only=...)` before the B1 fix:

| Case | Result |
|---|---|
| die-Q, `planar_only=True` | 0.087 s, 279 flips, 2 illegal remaining |
| sphere r=5, `planar_only=True` | 0.013 s, skipped 4 non-planar patches |
| sphere r=5, `planar_only=False` | 0.449 s, 0 flips, 808 rejected, 808 illegal remaining |
| Steinmetz, `planar_only=True` | 0.211 s, 8 skipped patches |
| Steinmetz, `planar_only=False`, `max_flips=0` | 0.898 s, 24,016 illegal remaining |
| Steinmetz, `planar_only=False`, `max_flips=1` | did not finish within 150 s |

Before B1, the first real flip was the cliff. `Mesh::flip_edge` called
`refresh_outgoing`, which rebuilt every vertex’s outgoing pointer by scanning
all half-edges for each vertex:

```text
O(V × H) ≈ 30,134 × 180,792 ≈ 5.4 billion index checks per flip
```

`flip_edge` also called `find_edge_between`, which scanned every edge to test
whether the replacement diagonal already exists. Legalization additionally
rescans all candidate edges on every pass and rebuilds connected patches per
seed; the per-pass scan remains as B2 work.

## Track A — trimmed curved-face triangulation

### Direction (decided during pair review)

Treat a trimmed face as a planar straight-line graph (PSLG) in a single
unwrapped UV chart. The numeric SSI pcurve contributes shared boundary samples;
it is not a special triangulation case. Use UV for topology/conformity and 3D
geometry for quality and deflection.

Order of work:

1. build and validate the UV domain (periodic unwrap, loop orientation, holes,
   self-intersection checks, pole/collapsed-row handling);
2. clean the ear-clipped coarse triangulation with a **boundary-only constrained
   Delaunay flip pass**;
3. refine in 3D by deflection/quality;
4. add interior seeding only if the boundary-only CDT still leaves pathological
   3D slivers.

Do not use a fixed subdivision count as the density control.

### A0. Diagnostics first

Add a focused diagnostic test/helper (or an ignored debug test) that reports,
per source b-rep face:

- coarse triangle count before `refine_curved_faces`;
- final triangle count;
- UV polygon area and sum of triangle UV areas;
- sum of lifted 3D triangle areas;
- expected/analytic patch area where known;
- min angle, max aspect ratio, min/max edge length;
- boundary sample count and loop coedge count;
- whether the UV pcurve eval agrees with `project_uv(edge_curve.eval(t))`.

Run it on the bicylinder and the truncated Steinmetz case. Also run a sweep over
`linear_deflection` and `angular_deflection` to confirm that the current output
does **not** respond to deflection in the trimmed curved-face path.

The first comparison after A0 is the same coarse mesh before and after a
boundary-only UV Delaunay pass. If the 3D area drops from ~14.94 toward ~2 and
the long slivers disappear, the root cause is confirmed and A2 can control
density. If not, interior seeding (A3) is required.

#### A0 result (complete)

Implemented as ignored test `a0_trimmed_curved_face_diagnostics` in
`src/mesher.rs`. Default bicylinder, per cylinder face piece:

| Quantity | Value |
|---|---:|
| loop coedges | 3 |
| boundary samples | 33 |
| outer UV area | 1.998135 |
| coarse triangles | 31 |
| coarse UV triangle area | 1.998135 |
| **coarse 3D area** | **2.134122** |
| coarse min angle | 2.2246° |
| coarse max aspect | 27.593 |
| coarse edge range | 0.119242 .. 2.000000 |
| final triangles per face | 7,533 |
| **final 3D area per face** | **14.939** |
| pcurve-vs-projection UV error | ≤ 1.11e-16 |

The bicylinder has 8 such pieces: coarse total area ≈ 17.07, final total area
**119.51** vs analytic 16.

Important correction to the earlier diagnosis: the **coarse** ear-clipped mesh
is already close to the expected area (2.134 vs 2.0 per piece). The 7.5x area
inflation happens during the five centroid splits. The coarse mesh still has
bad slivers (min angle 2.2°, aspect 27.6), and splitting those slivers at UV
centroids makes the 3D chord area grow instead of converge.

The deflection sweep confirms the fixed subdivision is not a convergence
mechanism:

| Bicylinder variant | samples | coarse tris | final tris | final area |
|---|---:|---:|---:|---:|
| default | 33 | 31 | 7,533 | 119.51 |
| half linear deflection | 43 | 41 | 9,963 | 138.06 |
| half angular deflection | 41 | 39 | 9,477 | 136.56 |
| half both | 43 | 41 | 9,963 | 138.06 |

Truncated Steinmetz at default: 29,224 final triangles, area 39.95; its
cylindrical pieces have 23 or 7 coarse triangles each, and the planar caps 32.
The large 23-triangle pieces go from coarse 1.46 area to final ~10.93. Numeric
pcurve UV errors are at round-off (≤ 4.44e-16), so pcurve/projection mismatch is
not the cause.

Next: A1 boundary-only UV constrained Delaunay on these same coarse meshes.

### A1. Boundary-only UV constrained Delaunay — core implemented

This is the first implementation step after diagnostics:

- build the unwrapped PSLG from the shared boundary samples, with outer loop and
  holes in a single face UV chart;
- keep the existing ear clipping as the initial valid triangulation;
- flip interior, non-boundary edges using `incircle2d` in UV;
- lock b-rep boundary/feature edges and never move shared vertices;
- do not add vertices in this phase.

A valid ear-clipped triangulation already contains every boundary edge, so
Lawson flips on the unconstrained interior edges are enough to reach a
constrained Delaunay triangulation. If hole bridges become a problem, either
mark the bridge edges as constraints or replace bridging with a proper PSLG CDT;
do not let a flip open the hole boundary.

Acceptance for this phase is a per-face comparison against the old ear-clipped
coarse mesh: lower 3D area inflation, better minimum angle/aspect, same
boundary sample identities, and no new crossings.

#### A1 result (core complete)

Implemented in `src/refine.rs` as `delaunayize_face_uv`, with the chart mode
split out of the existing legalization pass. `mesh_face` now runs it on every
trimmed curved face before the old `refine_curved_faces` centroid split. The
flip decision uses `incircle2d` on the face half-edge UVs, explicitly handling
clockwise (anti-aligned) triangles; boundary/feature/source edges remain locked
and no vertices are added.

New tests cover a non-Delaunay UV quad and UV-legalization idempotence. The
existing Steinmetz refinement test needed a smaller target edge length because
the cleaned mesh is already denser in 3D.

Effect on the bicylinder, with the old five centroid splits still in place:

| Quantity | Before A1 | After A1 | Analytic/expected |
|---|---:|---:|---:|
| total final area | 119.51 | **16.214** | 16 |
| area per curved face | 14.939 | **2.0268** | 2.0 |
| total final triangles | 60,264 | 60,264 | — |
| min angle | 0.025° | 0.0277° | — |
| max aspect | 4121 | 4121.9 | — |

The area fix is the important result: the UV CDT removes the long sliver
diagonals that were causing the centroid splits to chord across the cylinder.
Triangle count and quality are still bad because A2 has not replaced the fixed
five-level centroid split yet. The truncated Steinmetz final area dropped from
39.95 to 12.68 with the same 29,224 triangles.

### A1b. Explicit domain validation — core implemented

`normalize_face_domain` now runs for every fallback face triangulation and:

- removes duplicate consecutive samples and zero-length loop edges;
- unwraps the periodic `u` branch for single-loop cylinder/cone/sphere faces;
- normalizes outer/hole winding;
- rejects zero-area loops, holes outside the outer loop, and self-intersections
  for non-periodic domains;
- checks every coedge pcurve against `project_uv(edge_curve.eval(t))`, modulo
  the periodic `u` branch and accepting pole-equivalent 3D points.

Tests cover seam unwrapping, self-intersection rejection, a valid square-with-
hole, and a hole outside the outer loop.

Remaining limitation: multi-loop periodic faces (including the sphere–sphere
pole face) keep their legacy pcurve branch and skip strict UV intersection /
hole-containment checks. Unwrapping those loops changed a valid hole winding and
broke ear clipping, so that is deliberately deferred to the full periodic PSLG
builder. Single-loop trimmed pieces such as the Steinmetz patches are covered.

### A2. Deflection-driven 3D refinement — done

Starting from the cleaned UV triangulation, implement spec §4.3-style
refinement for trimmed curved faces:

- split interior edges whose surface midpoint deviates from the chord by more
  than `linear_deflection`, or whose endpoint surface normals differ by more
  than `angular_deflection`;
- share splits between both incident triangles via an edge-keyed map;
- never split a shared b-rep boundary edge;
- replace the unconditional five centroid splits entirely.

The implementation uses **all bad interior edges per pass**, not only the
longest edge of each triangle. Longest-only selection stalled on a sphere-pole
face; refining every bad edge removed the dependency on triangle ordering.
The split point is the projection of the 3D chord midpoint onto the surface
(fallback: the UV midpoint), which handles parameter singularities better than
a straight UV interpolation. Angular checks use exact surface normals at the
edge endpoints, with facet normals only as a fallback.

#### A2 result (complete)

Bicylinder at default deflection:

| Quantity | Before A2 | After A2 | Analytic/expected |
|---|---:|---:|---:|
| total triangles | 60,264 | **248** | — |
| total area | 119.51 | **15.9776** | 16 |
| max aspect | 4121 | **17.406** | — |
| min angle | 0.025° | **3.418°** | — |
| triangles per curved piece | 7,533 | **31** | — |
| 3D area per curved piece | 14.939 | **1.9972** | 2.0 |

At default deflection the cleaned coarse mesh already satisfies the chord and
normal thresholds, so A2 performs **zero** splits on the Steinmetz pieces and
simply removes the old 60k-triangle inflation. Half-linear, half-angular, and
half-both variants produce 328/312/328 triangles respectively, all with area
within 0.15% of 16.

Truncated Steinmetz at default: 312 triangles, area 12.23445 (was 29,224 /
39.95). The final area oracle is `8π/3 + 16 - 7√3 ≈ 12.25322`; the mesh is
within 0.16% of it.

Acceptance now asserts bicylinder area within 1% of 16 and a triangle-count
ceiling below 1,000; truncated Steinmetz is bounded below 2,000.

The sphere-pole face in the sphere–sphere numeric intersection initially hit the
20-pass cap with a residue of near-pole edges. A2b replaces that with explicit
singular-edge handling.

### A2b. Singular-patch handling — done

Parameter-singular edges are detected from the surface derivatives:

- sphere: `|cos v| <= 0.15` near a pole;
- cone: `|du| <= 0.15 |dv|` near the apex;
- other surfaces: not treated as singular.

Instead of applying the recursive UV-deflection criterion, these edges use a
3D edge-length target derived from the surface curvature radius
(`h = sqrt(8 R linear_deflection)` for the sphere, local cone radius for a
cone). Splits still use the projected 3D chord midpoint. This bounds the
edge size without looping on a singular UV chart.

The sphere–sphere numeric intersection now converges in 7 passes. Its mesh is
6,332 triangles, remains watertight/manifold, and is within the 1% volume
acceptance tolerance. A regression ceiling below 10,000 triangles is asserted.

### A3. Interior seeding if needed — not needed for current corpus

If A1/A2 still leave pathological 3D slivers, add interior seed points:

- preferred: Chew/Ruppert-style insertion in UV, or surface-aware circumcenter
  insertion in 3D using the existing refinement path;
- alternative for standard surfaces: seed a UV grid clipped/stitched to the
  boundary samples;
- keep the exact boundary-sample vertex IDs so watertightness is preserved.

Do not solve this by subdividing more. The coarse sliver geometry must be
removed, not hidden under more triangles.

### A4. Tests and acceptance — done

- Bicylinder: watertight, manifold, volume ≈ `16/3`, bbox correct.
- Total area within ~1% of analytic **16**; per face piece near **2.0**.
- Truncated Steinmetz: watertight/manifold, volume ≈ `3.0976014168`, area oracle
  added alongside volume.
- Boundary-only UV CDT improves coarse 3D area/aspect without changing boundary
  vertices or topology.
- Deflection monotonicity: halving deflection may increase triangles, but the
  count stays within a reasonable factor and area converges toward analytic.
- Regression ceiling on bicylinder triangle count at default deflection, chosen
  after A1/A2/A3 measurements.
- No degenerate or inverted triangles; corner normals still unit and per-face.

## Track B — legalization performance

### B0. Benchmark harness — done

Add an ignored Rust timing test (or a small `std::time::Instant` benchmark
helper) covering:

- die-Q (planar patches);
- sphere r=5 (one curved patch);
- Steinmetz bicylinder (eight curved patches);
- a synthetic planar patch with several thousand triangles.

Report `V`, `H`, `E`, candidate count, flips, rejected, illegal remaining,
passes, and elapsed time. This is the baseline for every optimization.

### B1. Make `flip_edge` local-time — done

- Change `refresh_outgoing` to a single `O(H)` pass, or remove the global
  rebuild and update only the vertices whose outgoing half-edge can change.
- Replace `find_edge_between` with a local fan/adjacency lookup, or maintain a
  vertex-to-outgoing/adjacency index that makes the duplicate-diagonal test
  cheap.
- Defer `set_face_flat_normals` until the end of legalization; normals are not
  needed between flips. Done: planar patch normals are refreshed once after the
  flip loop.

Target: a single flip should be `O(degree)`, not `O(V × H + E)`.

#### B0/B1 result (complete)

Implemented in `src/mesh.rs` and `src/refine.rs`:

- `find_edge_between` walks the vertex fan in both directions instead of
  scanning the edge table;
- `refresh_outgoing` is one `O(V + H)` pass;
- `flip_edge` repairs only the two outgoing pointers whose half-edge origin
  changed;
- planar corner normals are refreshed once at the end of `legalize_patch`.

Post-fix benchmark (`legalize_timing_benchmark`, debug build, whole-mesh
`delaunayize_mesh`):

| Mesh | V | H | E | F | candidates | flips | rejected | illegal remaining | time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| die-Q | 146 | 864 | 432 | 288 | 261 | 279 | 0 | 2 | 21.6 ms |
| sphere-r5 | 1,986 | 11,904 | 5,952 | 3,968 | 5,824 | 0 | 808 | 808 | 44.8 ms |
| Steinmetz bicylinder | 30,134 | 180,792 | 90,396 | 60,264 | 90,264 | 140,760 | 58 | 0 | 6.58 s |
| planar-grid-40 | 1,681 | 9,600 | 4,880 | 3,200 | 4,720 | 24,087 | 0 | 376 | 434 ms |

The Steinmetz case previously did not finish one flip within 150 s; it now
converges (`illegal_remaining=0`) in the debug build. This supports keeping
curved legalization enabled for `delaunay=True`; B2 should reduce the remaining
per-pass scan cost.

### B2. Worklist legalization — done

Replace the per-pass full `candidate_edges` scan with an incremental queue:

1. Seed the queue with all flippable interior edges of the patch.
2. Pop an edge, test `should_flip`, and flip it if legal.
3. Push the edges of the two affected triangles and their immediate neighbours
   (deduplicated).
4. Stop when the queue is empty, `max_flips` is reached, or the pass/flip budget
   is exhausted.

Preserve deterministic behavior with a stable queue discipline. Keep the final
`illegal_remaining` count as a separate scan only when requested.

Also avoid rescanning all edges once per connected patch: derive candidate edges
from the patch face set, or build a face-to-edges map once.

#### B2 result (complete)

Legalization now seeds a FIFO worklist from the patch's candidate edges, pops
and tests one edge at a time, and after a flip enqueues the outer edges of the
two affected triangles. The flipped diagonal itself is not re-enqueued, which
prevents cocircular/noisy cases from flipping back and forth. `max_passes` is
now a work budget multiplier (`max_passes * initial candidate count`).

Candidate edges are derived from the patch face set instead of scanning the
whole edge table for every patch. The final `illegal_remaining` count is still a
separate scan.

Debug-build benchmark on the current meshes:

| Mesh | Before B2 | After B2 | Final quality |
|---|---:|---:|---|
| die-Q | 21.6 ms, 279 flips | **2.36 ms, 161 flips** | min angle 2.235°, aspect 27.818 (unchanged) |
| sphere-r5 | 44.8 ms, 0 flips | 44.4 ms, 0 flips | 808 rejected/illegal unchanged |
| Steinmetz (A2 mesh) | — | 2.4 ms, 0 flips | 248 triangles, already legal |
| planar-grid-40 | 434 ms, 24,087 flips | **40 ms, 399 flips** | 376 illegal remaining |

The die's final quality and remaining-illegal count are unchanged; only the
flip worklist order and count differ, which is within the agreed determinism
contract. The planar grid was the main worklist win: one order of magnitude
less time and far fewer redundant flips.

### B3. Curved legalization policy — done

After B1/B2, re-measure `planar_only=False` on sphere and Steinmetz.

- Curved legalization stays enabled for `delaunay=True`. The observed problem
  is the UV-to-R3 aspect change, which planar legalization does not address.
- After B2, confirm that the curved criterion converges and report any remaining
  rejected/illegal edges honestly. Do not hide non-convergence behind a larger
  pass cap or silently fall back to planar-only.

#### B3 result (complete)

The B2 measurement exposed a separate defect: standard curved-patch grid
vertices had no UVs, so every illegal curved edge was rejected by the flip
convexity check. Sphere legalization reported **0 flips, 808 rejected, 808
illegal**.

The standard patch grid now records its `(u, v)` values for interior vertices,
so those faces have UVs and can be legalized. Re-measured curved legalization:

| Mesh | Before B3 | After B3 |
|---|---:|---:|
| sphere r=5, curved | 0 flips, 808 rejected, 808 illegal | **808 flips, 0 rejected, 88 illegal** |
| sphere r=5, time | 44.8 ms | 49.8 ms |
| Steinmetz (248 tris) | 0 flips | 0 flips, already legal |

Sphere quality metrics are unchanged (min angle 5.565°, max aspect 10.866);
the flips make the topology surface-Delaunay but do not improve these symmetric
grid metrics. The remaining 88 illegal edges are near pole/collapsed rows and
are reported rather than hidden.

Added `curved_legalization_flips_sphere_triangles`: it asserts flips occur,
rejections are zero, illegal remaining stays below 200, and the result remains
watertight/manifold with populated corner normals.

The policy remains: `delaunay=True` runs curved legalization; do not silently
fall back to planar-only.

### B4. Tests and acceptance — done

- One Steinmetz flip no longer stalls; full Steinmetz curved legalization has a
  measured, finite runtime.
- Die legalization result is unchanged in flips/remaining-illegal (or the
  difference is explained by worklist ordering).
- Idempotence still holds: legalizing a legal mesh is a no-op.
- Closed planar solid, sphere, cylinder, and Steinmetz remain watertight and
  manifold after legalization.
- `illegal_remaining` is computed correctly at the end.
- Timing regression threshold recorded in the note after the first optimized run.

## Implementation order

1. [x] **B0** benchmark + **B1** `flip_edge` local-time fix. This is the cheap,
   high-confidence win and makes all later timings meaningful.
2. [x] **A0** per-face diagnostics on Steinmetz, including a deflection sweep.
   Coarse area was already near analytic; the five centroid splits inflate it.
3. [x] **A1** boundary-only UV constrained Delaunay for the current face charts.
   The bicylinder final area is now 16.214 vs analytic 16.
4. [x] **A1b** domain validation core: duplicate/orientation checks, single-loop
   periodic unwrap, and pcurve/projection validation. Multi-loop periodic seam
   handling remains follow-up work.
5. [x] **A2** deflection-driven 3D refinement. Bicylinder is 248 triangles with
   area 15.978 vs analytic 16.
6. [x] **A2b** singular-patch handling: singular edges use a 3D length target;
   sphere–sphere converges in 7 passes with volume acceptance green.
7. [x] **A3** not needed: A1/A2 leave no pathological slivers on the current
   corpus; keep interior seeding as future work for harder trims.
8. [x] **B2** worklist legalization. Die legalization is 2.36 ms with unchanged
   final quality; planar grid drops from 434 ms to 40 ms.
9. [x] **B3** re-measure curved legalization after B2. Standard patch UVs were
   added; sphere now performs 808 flips with 0 rejections and 88 pole-region
   illegal edges remaining.
10. [x] Lock acceptance tests and thresholds; final acceptance is below.

## Final acceptance

Acceptance commands run on branch `mesh-triangulation-perf`:

- `cargo test`: **177 passed, 0 failed, 2 ignored** (the ignored tests are the
  A0 diagnostic and timing benchmark).
- `cargo fmt --check` and `cargo clippy --all-targets`: clean.
- `maturin develop --features extension-module` + `pytest`: **126 passed**.
- `examples/dice.py` for glyphs `A` and `B`: watertight/manifold, STL written;
  `A` volume matches the analytic value, `B` within 0.01%.
- Ignored legalization benchmark: die 2.3 ms, sphere curved 47.9 ms, Steinmetz
  3.2 ms, planar-grid-40 45.2 ms.

Final mesh baselines:

| Mesh | Triangles | Min angle° | Max R/edge | Max aspect | Area |
|---|---:|---:|---:|---:|---:|
| die-Q | 288 | 0.087 | 328.05 | 827.72 | 2480.31 |
| Steinmetz bicylinder | **248** | **3.418** | **8.386** | **17.406** | **15.9776** (16) |
| truncated Steinmetz | 312 | 2.869 | — | 32.317 | 12.23445 (12.25322) |
| sphere r=5 | 3,968 | 5.565 | 5.16 | 10.87 | 313.529 (314.159) |

Acceptance thresholds added by the work:

- bicylinder area within 1% of 16 and triangle count below 1,000;
- truncated Steinmetz area within 1% of `8π/3 + 16 - 7√3` and count below 2,000;
- deflection monotonicity: finer deflection increases triangles and does not
  worsen bicylinder area error;
- sphere curved legalization flips with zero rejections, fewer than 200 illegal
  edges remaining, and watertight/manifold output;
- sphere–sphere numeric intersection volume within 1% and triangle count below
  10,000;
- domain validation tests for seam unwrap, self-intersection, holes, and pcurve
  projection consistency.

Known follow-ups (not blockers for this corpus): multi-loop periodic seam
unwrapping in A1b, and future interior seeding (A3) for harder trims.

## Open questions (answered)

- **What triangle budget should the bicylinder target?** Do not use a fixed
  triangle count as the density control. Density is deflection/quality driven;
  use the A0/A1/A2 measurements to set a regression ceiling afterward.
- **Should trimmed curved faces get a general UV constrained-Delaunay path now,
  or only the simple 3-coedge Steinmetz patches?** Go general: treat every
  trimmed face as a PSLG in its UV chart. Start with a boundary-only UV CDT for
  all trimmed curved faces; add interior seeding only where the mesh still
  fails quality/deflection.
- **Should `Node.mesh(delaunay=True)` continue to run curved legalization by
  default once the cost is fixed, or become planar-only unless explicitly
  requested?** Keep curved legalization enabled. The observed defect is the
  UV-to-R3 aspect change, which planar legalization does not address.
- **Do we need to preserve the exact current flip order for determinism tests,
  or is “same final quality/topology for same input” sufficient?** Same final
  quality and topology are sufficient; exact flip order is not a contract.
- **How should numeric SSI pcurves be handled in the initial mesh?** They
  provide the shared boundary samples and the UV placement. Use UV for topology
  and 3D geometry for quality/deflection; do not special-case them as a separate
  triangulation path.
