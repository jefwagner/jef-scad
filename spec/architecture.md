# Architecture

This page defines the Rust data model and lifecycle. Geometry details are in
`geometry.md`; the boolean algorithm is in `boolean-ops.md`.

## 1. Module boundaries

| Module | Owns | Must not own |
|---|---|---|
| `linalg` | `Point2`, `Point3`, `Mat4`, vector ops | topology, tolerance policy |
| `geom` | curve/surface/pcurve enums and eval | IDs, arenas |
| `predicates` | sign decisions (`orient2d`, `orient3d`) | tolerance bands |
| `tolerance` | `Tolerance`, `fuzzy_eq`, `ref_scale` helpers | per-entity tolerance |
| `path` | `PathData` persistent contour-set builder + path arena | b-rep |
| `brep` | `Context`, ID newtypes, topological structs, side-tables | algorithms |
| `compiler` | CSG node → `Model` + `SolidSet`; primitive builders | boolean evaluation |
| `pip2d` | 2D containment | b-rep |
| `dcel` | half-edge graph + cycle enumeration | triangle meshing policy |
| `raycast` | ray vs surface | PIS parity policy |
| `pis` | point-in-solid | selection policy |
| `boolean` | SSI, split, classify, reassemble | mesh triangulation |
| `mesh` | half-edge DCEL, mesh validation, indexed output | b-rep construction |
| `mesher` | b-rep → mesh, refinement | export formatting |
| `export` | STL/OBJ text/binary | geometry decisions |
| `font` | font outline → `PathData` | CSG |
| `py` | PyO3 conversion and errors | kernel logic |

The public Rust API is re-exported from `lib.rs`. Python sees only `py.rs` and the
thin `python/jef_scad/` wrapper.

## 2. Identity and arenas

Every persistent struct lives in exactly one `Context` arena and is referred to
by a typed index newtype. Raw references and pointers never cross module
boundaries.

```rust
macro_rules! id_type { ($name:ident) => { #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub struct $name(pub usize); } }

id_type!(VertexId);  id_type!(EdgeId);    id_type!(CoEdgeId); id_type!(LoopId);
id_type!(FaceId);    id_type!(ShellId);   id_type!(SolidId);
id_type!(SolidSetId);id_type!(SurfaceId); id_type!(Curve3Id);  id_type!(Curve2Id);
```

`Context` owns:

```rust
pub struct Context {
    pub tolerance: Tolerance,
    vertices: Arena<Vertex>,
    edges: Arena<Edge>,
    coedges: Arena<CoEdge>,
    loops: Arena<Loop>,
    faces: Arena<Face>,
    shells: Arena<Shell>,
    solids: Arena<Solid>,
    solidsets: Arena<SolidSet>,
    surfaces: Arena<Surface>,
    curves3: Arena<Curve3>,
    curves2: Arena<Curve2>,
    // derived side-tables, rebuilt by rebuild_indices()
    shell_of_face: Vec<Option<ShellId>>,
    solid_of_shell: Vec<Option<SolidId>>,
    solidset_of_solid: Vec<Option<SolidSetId>>,
    coedges_of_edge: Vec<Vec<CoEdgeId>>,
    faces_of_edge: Vec<Vec<FaceId>>,
    face_of_coedge: Vec<Option<FaceId>>,
    face_of_loop: Vec<Option<FaceId>>,
    edges_of_shell: Vec<Vec<EdgeId>>,
    vertices_of_shell: Vec<Vec<VertexId>>,
}
```

Arenas are `Vec<T>` plus `push`/`get`/`get_mut`/`len`/`iter` accessors. IDs are
never reused within a `Context`; a defining change abandons the old ID and creates
a new struct.

**A `Context` is the model.** A compiled CSG node is:

```rust
pub struct CompiledNode {
    pub model: Context,
    pub root: SolidSetId,
}
```

`Context` is `Clone`. Cloning is the working-copy mechanism (see §7). Geometry
structs are cloned with the context; sharing geometry across contexts is not
required at this scale.

## 3. Topological schema (defining-only)

Only defining fields are struct fields. Convenience references are side-tables.

```rust
pub struct Vertex { pub point: Point3 }

pub enum EdgeClass {
    Feature, // real tangent discontinuity: hard crease
    Smooth,  // same surface or tangent continuation: seam / fillet
}

pub struct Edge {
    pub curve: Curve3Id,
    pub v0: VertexId,
    pub v1: VertexId,
    pub t0: f64,          // curve-global parameter at v0
    pub t1: f64,          // curve-global parameter at v1
    pub class: EdgeClass,
}

pub struct CoEdge {
    pub edge: EdgeId,
    pub orientation: Orientation, // Forward: t0→t1; Reverse: t1→t0
    pub pcurve: Curve2Id,         // same t-domain as edge.curve
}

pub struct Loop {
    pub coedges: Vec<CoEdgeId>,   // ordered, contiguous cycle
    pub is_outer: bool,
}

pub struct Face {
    pub surface: SurfaceId,
    pub outer: LoopId,
    pub inners: Vec<LoopId>,      // holes
    pub sense: FaceSense,         // Aligned | AntiAligned
    pub prov: Provenance,
    pub color: Option<Color>,     // appearance metadata; None = default blue
}

pub struct Shell {
    pub faces: Vec<FaceId>,       // defining; face senses live on faces
    pub is_outer: bool,
}

pub struct Solid {
    pub outer: ShellId,
    pub inners: Vec<ShellId>,     // void boundaries
}

pub struct SolidSet {
    pub solids: Vec<SolidId>,
    pub source_csg_id: u64,
}
```

`FaceSense::Aligned` means the outward normal is the surface normal;
`AntiAligned` means it is the negated surface normal. `Orientation` is purely
topological. A face’s uv loop winding is **always** outer CCW / inner CW in the
surface’s natural uv frame; sense does not change that convention.
`Face.color` is appearance metadata copied through context import, face
splitting, and boolean reassembly. When coincident faces merge, the left/first
operand’s color wins, including `None`.

`EdgeClass` is defining model data. It records whether the edge is a real
feature (tangent discontinuity) or a smooth seam/tangent continuation. Primitive
builders set it explicitly; booleans classify new cut edges from the exact
surface normals on both sides; split edges inherit the parent class. It is not a
mesh dihedral threshold.

`Provenance` records the source CSG node and geometry id for diagnostics and
selection. It is defining but never affects geometry:

```rust
pub struct Provenance { pub source_csg_id: u64, pub geom_id: u64 }
```

Degenerate edges (sphere poles, cone apex) are legal: `Edge.curve` may be a
constant 3D curve while its pcurve is a full line segment in uv, so topology
stays traversable.

## 4. Geometric schema (summary)

Full definitions are in `geometry.md`.

```rust
pub enum Surface {
    Plane(Plane),
    Cylinder(Cylinder),
    Cone(Cone),
    Sphere(Sphere),
    Torus(Torus),              // Tier 3
    Extrusion(Extrusion),
    Revolution(Revolution),
    Nurbs(NurbsSurface),       // Tier 3, constrained fallback only
}

pub enum Curve3 {
    Line(Line3),
    Arc(Arc3),
    QuadBezier(QuadBezier3),
    CubicBezier(CubicBezier3),
    Ssi(SsiCurve3),            // kernel-produced, never authored
}

pub enum Curve2 { Line(Line2), Arc(Arc2), QuadBezier(QuadBezier2), CubicBezier(CubicBezier2) }
```

`Color` is an opaque appearance value stored on faces and mesh triangles. Its
internal tagged component vector is private; consumers use `space`,
`components`, `rgb`, `rgb01`, and `hex`. This keeps additional color spaces out
of the b-rep, mesh, and viewer interfaces.

Each surface and curve exposes `eval`, `dt`/`du`/`dv`, `normal` (surfaces;
`Option` at degeneracies), and a natural parameter domain. Pcurves use the same
`Curve2` enum and the same t-domain as their 3D edge curve.

## 5. Invariants

These MUST hold for every committed model. They are asserted in debug builds and
in `Context::validate()` (a test helper).

1. **Manifold edges.** Every edge has exactly two coedges, one `Forward` and one
   `Reverse`.
2. **Watertight shells.** Every coedge has exactly one twin (the other coedge of
   the same edge, in the same or another face). A shell is closed.
3. **Contiguous loops.** In a loop, the end vertex of coedge *i* equals the start
   vertex of coedge *i+1* (modulo orientation), and the last closes onto the
   first. Endpoints are compared by `VertexId`, not coordinates.
4. **Curve consistency.** For every coedge and every `t` in the edge range,
   `surface.eval(pcurve.eval(t)) == curve3.eval(t)` within `fuzzy_eq` at the
   local `ref_scale`. This is the load-bearing link between topology and geometry.
5. **Face domains.** Each loop’s pcurves lie inside the surface’s natural domain
   (with periodic wrap accepted on cylinders). No self-intersections.
6. **Winding.** Outer loops CCW, inner loops CW in the uv frame.
7. **Solid closure.** Each outer shell has positive signed volume; each inner
   shell (void) has negative signed volume and is contained in the outer.
8. **No dangling vertices.** Every vertex is referenced by at least one edge;
   every edge by at least one face.

If an invariant fails after a boolean, the boolean MUST return an error rather
than emit a broken model. Tests assert all eight on acceptance cases.

## 6. Defining vs convenience

| Struct | Defining (in struct) | Convenience (Context side-table) |
|---|---|---|
| `SolidSet` | solids, source CSG id | — |
| `Solid` | outer shell, inner shells | owning `SolidSet` |
| `Shell` | faces, `is_outer` | owning `Solid`; edges; vertices |
| `Face` | surface, outer loop, inner loops, sense, provenance | owning `Shell` |
| `Loop` | coedges, `is_outer` | owning `Face` |
| `CoEdge` | edge, orientation, pcurve | owning `Face` |
| `Edge` | curve, t-range, start/end vertices | incident coedges, incident faces |
| `Vertex` | point | incident edges, faces, shells |

Rule of thumb: if changing a field means “this is a different entity,” it is
defining; if it can be recomputed from the whole model, it is convenience.

`Context::rebuild_indices()` walks defining content once and rebuilds every
side-table in deterministic insertion order. It MUST be called after any
topological mutation and before any read of a convenience accessor. Side-tables
may be stale **during** an operation; algorithms that mutate must use their own
local structures, not side-tables.

Iteration order of side-tables MUST match defining insertion order. The mesher
depends on stable traversal order for watertight stitching and deterministic
output.

## 7. Model lifecycle and working-copy booleans

- **Compile** a CSG node bottom-up. Each node produces a `CompiledNode`. Results
  are cached by node id; a shared subtree is cloned if a second parent consumes
  it.
- **Boolean inputs are never consumed.** `boolean(model_a, set_a, model_b, set_b,
  op) -> Result<CompiledNode>`:
  1. Clone both models into one fresh working `Context`, remapping all IDs.
  2. Run the boolean entirely in the working context, creating new defining
     structs for anything changed. Old structs that are replaced are abandoned
     (not reused).
  3. Build the output `SolidSet`, call `rebuild_indices()`, validate.
  4. Return the working context as the result. Inputs remain untouched.
- **Transient data** (uv arrangements, candidate-parent tags, SSI tables) lives
  in local structs inside `boolean.rs`, not in `Context`.
- **Meshing** takes `&Context` + `SolidSetId` and produces a `Mesh`; it never
  mutates the model.

## 8. CSG model

The CSG tree is an immutable DAG of `NodeData` entries in the authoring arena
(§11). A node is one of:

```rust
pub enum NodeData {
    Primitive(Primitive),
    Transform { child: NodeId, op: TransformOp },
    Boolean { op: BoolOp, children: Vec<NodeId> },
    Select { child: NodeId, policy: SelectPolicy },
}

pub enum TransformOp {
    Translate { dx: f64, dy: f64, dz: f64 },
    RotateX { angle: f64 },
    RotateY { angle: f64 },
    RotateZ { angle: f64 },
    Rotate { axis: Point3, angle: f64 },
    Scale { sx: f64, sy: f64, sz: f64 },
}

pub enum Primitive {
    Cuboid { dx: f64, dy: f64, dz: f64 },
    Sphere { r: f64 },
    Cylinder { r: f64, h: f64 },
    Cone { r: f64, h: f64 },
    Extrude { path: PathId, height: f64 },
    Revolve { path: PathId, angle_rad: f64 }, // radians, (0, TAU]
}
```

`NodeId` and `PathId` are typed indices into the hidden `AuthoringArena`. A
Python `Node`/`Path2D` is just such a handle. Nodes are immutable after
construction; transforms and booleans allocate new nodes and return new handles.
`Transform` stores the authored command, not a matrix. The compiler constructs a
`Mat4` only at the AST-to-b-rep boundary and accumulates it as `xform *
op.to_matrix()` before applying it to primitive geometry. This keeps diagnostics
able to reproduce the exact call chain.

Authored entries store `color: Option<Color>` alongside `NodeData`. Color is
metadata, not a `NodeData` variant. `Node.color(...)` clones the entry’s
operation data, replaces/sets the color, and appends a new entry. The compiler
applies the entry color to every face in that node’s result after compiling the
operation, so a color on a boolean or select overrides its result faces.

`SelectPolicy` is `Largest`, `ClosestTo(Point3)`, or `Contains(Point3)`. A select
node evaluates its child to a `SolidSet`, runs PIS or a size metric, and returns a
`SolidSet` with zero or one solid. `Contains` with multiple containing solids
returns an error; `ClosestTo` uses the minimum distance from the point to the
solid’s bounding box (ties broken by lowest solid index for determinism).

Compilation is a pure function `compile(arena, node_id) -> CompiledNode`; the
resulting `Context` is temporary and is never stored in the authoring node.

## 9. Errors

Kernel errors are a `JefScadError` enum (thiserror-free; implement `Display` by
hand or derive manually):

- `InvalidInput(String)` — bad dimensions, open path, wrong winding, unsupported
  transform/surface combination.
- `Unsupported(String)` — a valid design feature not implemented in this tier.
- `Degenerate(String)` — an operation could not resolve a degeneracy after all
  retries.
- `Topology(String)` — an invariant would be violated; includes the failed check.
- `Io(String)` — export/import failure.

Python maps `InvalidInput`/`Unsupported` to `ValueError`, the rest to
`RuntimeError`, with the message preserved. No `unwrap()` in library code; use
`expect("reason")` only for proven-impossible internal states, and prefer
`Result`.

## 10. Determinism

- No hash-map iteration order may affect output. Use insertion-ordered `Vec`s or
  sort keys before iterating.
- Degeneracy retry uses a fixed direction sequence.
- Mesh vertex and triangle order is deterministic for a given model and
  deflection.
- Floating-point results need not be bit-identical across platforms, but
  acceptance tolerances must be generous enough for `x86_64` and `aarch64`.

## 11. Python authoring arenas (`Node` and `Path2D`)

The Tier 1 Python API has **no user-visible `Context`**. Authoring values are
immutable handles into one hidden, append-only arena owned by the extension
module:

```rust
pub struct AuthoringArena {
    nodes: Vec<NodeData>,
    paths: Vec<PathData>,
}

pub struct PathData { pub contours: Vec<Contour> }
```

`PathData` is the immutable contour-set value; builder operations are methods on
`PathData` that return a new `PathData`, and the arena stores each result. The
Python `Path2D` object wraps a `PathId`; `font.rs` returns `PathData`, and
`pip2d` takes `&PathData`. The authoring arena is the only place that knows about
path handles.

### 11.1 Value semantics

- Every authoring operation allocates a new entry and returns a **new handle**.
  Existing handles are never mutated and remain valid forever.
- `n2 = n1.translate(...)` allocates a new `Transform` node referencing `n1`.
- `p2 = p1.line_to(...)` clones `p1`’s contour set, appends the segment, and
  returns a new `Path2D` handle. `p1` is unchanged.
- `difference(a, b)` allocates a `Boolean` node referencing `a` and `b`; it does
  not consume them.
- `mesh()` / `num_solids()` compile the handle into a temporary `Context` and
  return a value; they do not mutate the authoring graph.
- Errors do not mutate anything: a failed operation returns an exception and
  exposes no partially updated handle.

### 11.2 Why this shape

Marimo (and Jupyter) reactivity is based on **variable definitions**. With
in-place mutation, `p.line_to(...)` changes `p` without giving the notebook a new
variable to track. With handle-returning operations, `p2 = p1.line_to(...)`
defines a new value; `p1` stays stable, and marimo re-runs exactly the cells that
depend on `p2`. The same pattern applies to `Node` and eliminates the hidden
state that an implicit mutable context would expose.

The arena is semantically invisible: it is an allocator for immutable values,
not a mutable model. This is why no explicit `Context` is needed for authoring.

### 11.3 Lifetime and memory

The arena lives for the process/session and is not garbage-collected. Old
versions remain because other cells may still reference them. This is deliberate:
it buys simple, reactive value semantics. The cost is memory growth with authoring
steps; paths and CSG graphs in these notebooks are small.

If a future workflow needs to discard a whole model or manage several independent
documents in one process, add an explicit `Context`/`Document` that owns an
`AuthoringArena` (Tier 3). Do not expose one now, and do not make the existing
API depend on one.

### 11.4 Sharing and consistency

- One arena per Python module/process. Handles are not valid across processes;
  separate notebooks/kernels are separate processes.
- A `PathId` stored inside an `Extrude`/`Revolve` node is resolved through the
  same arena at compile time. Path and node arenas must therefore live together.
- `PathData` is a full contour-set snapshot. Clone-and-append is acceptable
  because paths are small; a persistent linked structure is not required.
- Optional memoization of compiled results is allowed, but it MUST be keyed by
  everything that affects the result (node handle + mesh parameters) and MUST NOT
  make authoring values mutable. Clearing the cache must never change results.
