# Planar triangulation slivers in glyph pockets

Status: known issue, deferred  
Reported: during WebGL viewer acceptance (V2)  
Related: `notes/viewer-plan.md`, `spec/meshing-export.md` §4.1,
`notes/mesh-dcel-plan.md` Phase 5

## Symptom

In the engraved `Q` die pocket, long thin triangles are visible in the
full-triangle debug wireframe. They are not mostly vertical. Around the `O` part
of the `Q`, a triangle connects the top of the outer vertical edge near 12
o'clock to the lower part of the `Q` near 1–2 o'clock.

This was initially suspected to be a WebGL viewer problem. It is not.

## Evidence

Analyzed mesh: `cuboid(20,20,20) - extrude(Q glyph, depth=1)` with the glyph
centered on the top face, using `target_size=20`, `margin=0.15`.

Mesh statistics:

- 146 vertices
- 288 triangles
- 154 feature edges
- watertight and manifold
- volume checks pass

Triangle-quality scan:

- 20 triangles have aspect ratio > 20.
- All 20 are horizontal planar triangles at `z=19` (pocket floor) or `z=20`
  (die top face).
- All have normal `(0, 0, 1)`.
- None are on the vertical pocket walls.

Examples:

| face | aspect | z | vertices |
|---:|---:|---|---|
| 84 | 827.7 | 19 | (6.06,15.35), (9.19,15.63), (10.01,15.71) |
| 83 | 189.6 | 19 | (6.06,15.35), (10.01,15.71), (13.15,16.07) |
| 14 | 108.0 | 20 | (0,0), (10.27,4.85), (10.01,4.84) |
| 13 | 81.8 | 20 | (0,0), (10.67,4.88), (10.27,4.85) |
| 22 | 60.8 | 20 | (0,20), (4.95,8.43), (4.67,9.6) |

The long diagonals are not feature edges; they are interior cap-triangulation
edges. Feature-only wireframe should hide them. Full debug wireframe exposes
them.

Screenshots from the manual viewer check are committed alongside this note as
evidence for the cleanup pass:

![Die mesh with cap triangulation slivers](die-mesh.png)

![Steinmetz mesh for comparison](steinmetz-mesh.png)

(The active model could not ingest images; the measurements above come from
direct mesh analysis.)

## Root cause

The planar path in `src/mesher.rs` uses:

1. bridge each hole to the outer loop by choosing visible outer vertices;
2. ear-clip the resulting simple polygon in uv.

For the die top face, the outer loop is the square and the hole is the glyph.
Bridging to a cube corner produces very long triangles spanning the face. For the
pocket floor, ear clipping around the `Q` contour and its counter produces long
slivers along contour sections and around the bridge.

Topology, watertightness, and volume are still correct; this is a mesh-quality
and debug-visualization issue, not a b-rep or WebGL correctness issue.

## Proposed fix

Add a planar triangulation quality pass after the initial ear-clipped mesh:

- Work per planar/source face using the half-edge DCEL.
- Consider interior, non-locked edges only.
- Use per-half-edge uv coordinates.
- Flip an edge when the Delaunay/min-angle criterion improves and the resulting
  quad is convex in uv.
- Never flip feature, locked, or b-rep boundary edges.
- Preserve watertightness, manifoldness, volume, and feature classification.
- Add an acceptance test on the `Q` die: no cap triangle above a chosen aspect
  ratio (or a maximum-angle threshold), while existing topology/volume checks
  remain green.

The existing `Mesh::flip_edge()` is the intended primitive. It currently rejects
b-rep boundary edges and requires uv-space convexity, so the quality pass should
operate on interior cap diagonals only.

## When to revisit

After the viewer track, as a mesh-quality task. It does not block WebGL viewing
or feature-edge rendering.
