# Design decisions made during the run

- **`Extrusion.profile` stores the profile `Curve2` inline** rather than a
  `Curve2Id`. This keeps `geom` independent of the b-rep arenas; the compiler
  still registers pcurves separately when needed. `geometry.md` names a
  `Curve2Id`, but the observable behaviour is identical.
- **Bottom caps use a mirrored plane basis** (`u, -v`) with `FaceSense::Aligned`
  so that authored CCW contours remain CCW in the surface's natural uv frame,
  as invariant 6 requires. This makes the bottom pcurve a mirror of the profile.
- **Arc profile segments in extrusions are `Unsupported` in Tier 1.** Mirroring
  an arc reparameterizes it (`t -> -t`), which `Curve2::Arc` cannot express
  while preserving the edge's t-domain. Tier 1 (dice) needs only lines and
  quadratics; an arc-capable mirrored curve is deferred.
- **Ruled lateral faces are triangulated as a strip** between paired bottom/top
  edge samples. Generic ear clipping connects mismatched profile parameters and
  cuts through the ruled surface, producing percent-level volume errors.
- **Transform of a Boolean/Select node is `Unsupported` before M2.** Tier 1
  acceptance only transforms primitives (translate/rotate the cuboid, translate
  the glyph extrusion), and applying an affine map to a finished b-rep needs the
  surface-substitution rules from `geometry.md` §5.
- **STL/OBJ readers weld identical vertex coordinates** on import. Export is
  indexed from shared samples; the formats are not, so welding is needed for
  the round-trip watertightness oracle.
- **Cavity faces reverse both sense and loop order.** For difference, B faces
  kept inside A get `FaceSense::AntiAligned` *and* their loops are traversed in
  reverse, so shared edges pair with the opposite orientation. The validator
  therefore checks winding against the outward normal (Aligned: outer CCW;
  AntiAligned: outer CW) rather than against the raw surface frame. This is the
  geometrically consistent reading of `boolean-ops.md` §8.3.
- **Boolean validation is per solid set.** A working context keeps the operand
  sets; `validate_set` checks only entities reachable from the result set.
- **Planar ruled surfaces participate in plane SSI.** Cuboid side faces are
  `Surface::Extrusion` of a line profile; `planar_surface` treats them as planes
  for the intersection line, while pcurves/domain tests use the surface's
  natural `(s,t)` coordinates (unclamped line projection so off-segment points
  are outside the face).
- **Union/intersection with coplanar faces is deferred.** Overlapping boxes that
  share a face plane need the Phase 4.5 coincidence rules; M2 tests only
  difference (and disjoint union/intersection).
- **Spec inconsistency (box placement).** `acceptance.md` says
  `cuboid(5,5,10).translate(0,0,5)` spans z=0..10 and removes 125, but that box
  is 10 deep inside the cube (250). The tests use `translate(0,0,10)` (box spans
  z=5..15, sunk 5), matching the stated oracle 7875 and `boolean-ops.md`'s
  "centered on the top face".
- **Plane–extrusion SSI reparameterizes the clipped profile segment.** The
  intersection curve is an affine image of the profile; after clipping we take
  the sub-curve on [0,1] (de Casteljau) so the edge curve and both pcurves share
  one t-domain. Ruled pcurves are built from the sub-curve's control points,
  which an affine height map carries directly (no chord sampling).
- **Ruled strip triangulation only for Aligned faces.** For reversed
  (AntiAligned) ruled faces the strip pairing traverses edges opposite to the
  stored loop, so the mesher falls back to uv ear clipping there; this keeps
  cap/wall orientation consistent.
- **Flush coincidence is difference-only.** Union/intersection with coincident
  faces still returns `Unsupported`; the Tier 1 flush case (aligned difference)
  and the anti-aligned touch rule are handled. A-cells whose sample lies inside
  the coincident B face are dropped by the shared-patch rule, not by PIS
  (which would report OnBoundary).
- **Viewer payloads are plain Python dicts.** `Path2D.to_payload()` exposes
  segment types and control points so the JS renderer can emit analytic SVG
  (`A`/`Q`/`C` commands). Mesh payloads use the existing `Mesh` getters; no
  numpy. This keeps anywidget serialization portable and offline.
- **The 2D-canvas MeshViewer uses painter sorting, not a z-buffer.** Adequate
  for inspection and avoids WebGL/three.js; the manual checklist is the only
  visual acceptance.
