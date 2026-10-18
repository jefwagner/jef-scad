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
