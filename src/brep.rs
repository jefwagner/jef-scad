//! Boundary-representation topology, arenas, and derived side-tables.
//!
//! Only defining fields live on the structs; convenience references are rebuilt
//! by `Context::rebuild_indices()`.

use crate::color::Color;
use crate::error::{JefScadError, Result, topology};
use crate::geom::{Curve2, Curve3, Surface};
use crate::linalg::{Aabb, Point2, Point3};
use crate::tolerance::{TANGENT_ANGLE_EPS, Tolerance, VERTEX_SNAP_REL};

macro_rules! id_type {
    ($name:ident) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
        pub struct $name(pub usize);

        impl $name {
            pub fn index(self) -> usize {
                self.0
            }
        }
    };
}

id_type!(VertexId);
id_type!(EdgeId);
id_type!(CoEdgeId);
id_type!(LoopId);
id_type!(FaceId);
id_type!(ShellId);
id_type!(SolidId);
id_type!(SolidSetId);
id_type!(SurfaceId);
id_type!(Curve3Id);
id_type!(Curve2Id);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Forward,
    Reverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceSense {
    Aligned,
    AntiAligned,
}

/// Geometric role of a b-rep edge. `Feature` is a real hard crease;
/// `Smooth` is a continuity-preserving seam or tangent continuation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeClass {
    Feature,
    Smooth,
}

impl EdgeClass {
    pub fn is_feature(self) -> bool {
        matches!(self, Self::Feature)
    }

    pub fn from_angle(angle_rad: f64) -> Self {
        if angle_rad <= TANGENT_ANGLE_EPS {
            Self::Smooth
        } else {
            Self::Feature
        }
    }

    pub fn from_tangents_2d(a: Point2, b: Point2) -> Self {
        match (a.normalize(), b.normalize()) {
            (Some(a), Some(b)) => Self::from_angle(a.cross(b).atan2(a.dot(b)).abs()),
            _ => Self::Feature,
        }
    }
}

impl FaceSense {
    pub fn flipped(self) -> Self {
        match self {
            Self::Aligned => Self::AntiAligned,
            Self::AntiAligned => Self::Aligned,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Provenance {
    pub source_csg_id: u64,
    pub geom_id: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub point: Point3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub curve: Curve3Id,
    pub v0: VertexId,
    pub v1: VertexId,
    pub t0: f64,
    pub t1: f64,
    pub class: EdgeClass,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoEdge {
    pub edge: EdgeId,
    pub orientation: Orientation,
    pub pcurve: Curve2Id,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Loop {
    pub coedges: Vec<CoEdgeId>,
    pub is_outer: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub surface: SurfaceId,
    pub outer: LoopId,
    pub inners: Vec<LoopId>,
    pub sense: FaceSense,
    pub prov: Provenance,
    pub color: Option<Color>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shell {
    pub faces: Vec<FaceId>,
    pub is_outer: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    pub outer: ShellId,
    pub inners: Vec<ShellId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SolidSet {
    pub solids: Vec<SolidId>,
    pub source_csg_id: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arena<T> {
    items: Vec<T>,
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}

impl<T> Arena<T> {
    pub fn push(&mut self, value: T) -> usize {
        self.items.push(value);
        self.items.len() - 1
    }

    pub fn get(&self, index: usize) -> Option<&T> {
        self.items.get(index)
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.items.get_mut(index)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.items.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.items.iter_mut()
    }

    pub fn as_slice(&self) -> &[T] {
        &self.items
    }
}

/// ID remapping produced by `Context::import_context`.
#[derive(Clone, Debug, Default)]
pub struct IdMap {
    pub vertex: Vec<VertexId>,
    pub edge: Vec<EdgeId>,
    pub coedge: Vec<CoEdgeId>,
    pub loop_: Vec<LoopId>,
    pub face: Vec<FaceId>,
    pub shell: Vec<ShellId>,
    pub solid: Vec<SolidId>,
    pub solidset: Vec<SolidSetId>,
    pub surface: Vec<SurfaceId>,
    pub curve3: Vec<Curve3Id>,
    pub curve2: Vec<Curve2Id>,
}

impl IdMap {
    pub fn solid_set(&self, id: SolidSetId) -> SolidSetId {
        self.solidset[id.0]
    }
}

#[derive(Clone, Debug)]
pub struct Context {
    pub tolerance: Tolerance,
    /// The largest reference length a boolean that built this model snapped its vertices
    /// against (the diagonal of its operands' bounding box), carried through imports and
    /// scaled by transforms; 0 when no boolean has run. `vertex_snap_length` reads it.
    pub reference_length: f64,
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
    // Derived side-tables, rebuilt by rebuild_indices().
    shell_of_face: Vec<Option<ShellId>>,
    solid_of_shell: Vec<Option<SolidId>>,
    solidset_of_solid: Vec<Option<SolidSetId>>,
    coedges_of_edge: Vec<Vec<CoEdgeId>>,
    faces_of_edge: Vec<Vec<FaceId>>,
    face_of_coedge: Vec<Option<FaceId>>,
    face_of_loop: Vec<Option<FaceId>>,
    edges_of_shell: Vec<Vec<EdgeId>>,
    vertices_of_shell: Vec<Vec<VertexId>>,
    indices_valid: bool,
}

impl Context {
    pub fn new(tolerance: Tolerance) -> Self {
        Self {
            tolerance,
            reference_length: 0.0,
            vertices: Arena::default(),
            edges: Arena::default(),
            coedges: Arena::default(),
            loops: Arena::default(),
            faces: Arena::default(),
            shells: Arena::default(),
            solids: Arena::default(),
            solidsets: Arena::default(),
            surfaces: Arena::default(),
            curves3: Arena::default(),
            curves2: Arena::default(),
            shell_of_face: Vec::new(),
            solid_of_shell: Vec::new(),
            solidset_of_solid: Vec::new(),
            coedges_of_edge: Vec::new(),
            faces_of_edge: Vec::new(),
            face_of_coedge: Vec::new(),
            face_of_loop: Vec::new(),
            edges_of_shell: Vec::new(),
            vertices_of_shell: Vec::new(),
            indices_valid: false,
        }
    }

    // ---- arenas and constructors -----------------------------------------

    pub fn add_vertex(&mut self, point: Point3) -> VertexId {
        self.indices_valid = false;
        VertexId(self.vertices.push(Vertex { point }))
    }

    pub fn add_curve3(&mut self, curve: Curve3) -> Curve3Id {
        Curve3Id(self.curves3.push(curve))
    }

    pub fn add_curve2(&mut self, curve: Curve2) -> Curve2Id {
        Curve2Id(self.curves2.push(curve))
    }

    pub fn add_surface(&mut self, surface: Surface) -> SurfaceId {
        SurfaceId(self.surfaces.push(surface))
    }

    pub fn add_edge(
        &mut self,
        curve: Curve3Id,
        v0: VertexId,
        v1: VertexId,
        t0: f64,
        t1: f64,
        class: EdgeClass,
    ) -> EdgeId {
        self.indices_valid = false;
        EdgeId(self.edges.push(Edge {
            curve,
            v0,
            v1,
            t0,
            t1,
            class,
        }))
    }

    pub fn add_coedge(
        &mut self,
        edge: EdgeId,
        orientation: Orientation,
        pcurve: Curve2Id,
    ) -> CoEdgeId {
        self.indices_valid = false;
        CoEdgeId(self.coedges.push(CoEdge {
            edge,
            orientation,
            pcurve,
        }))
    }

    pub fn add_loop(&mut self, coedges: Vec<CoEdgeId>, is_outer: bool) -> LoopId {
        self.indices_valid = false;
        LoopId(self.loops.push(Loop { coedges, is_outer }))
    }

    pub fn add_face(
        &mut self,
        surface: SurfaceId,
        outer: LoopId,
        inners: Vec<LoopId>,
        sense: FaceSense,
        prov: Provenance,
    ) -> FaceId {
        self.add_face_with_color(surface, outer, inners, sense, prov, None)
    }

    pub fn add_face_with_color(
        &mut self,
        surface: SurfaceId,
        outer: LoopId,
        inners: Vec<LoopId>,
        sense: FaceSense,
        prov: Provenance,
        color: Option<Color>,
    ) -> FaceId {
        self.indices_valid = false;
        FaceId(self.faces.push(Face {
            surface,
            outer,
            inners,
            sense,
            prov,
            color,
        }))
    }

    pub fn add_shell(&mut self, faces: Vec<FaceId>, is_outer: bool) -> ShellId {
        self.indices_valid = false;
        ShellId(self.shells.push(Shell { faces, is_outer }))
    }

    pub fn add_solid(&mut self, outer: ShellId, inners: Vec<ShellId>) -> SolidId {
        self.indices_valid = false;
        SolidId(self.solids.push(Solid { outer, inners }))
    }

    pub fn add_solid_set(&mut self, solids: Vec<SolidId>, source_csg_id: u64) -> SolidSetId {
        self.indices_valid = false;
        SolidSetId(self.solidsets.push(SolidSet {
            solids,
            source_csg_id,
        }))
    }

    /// Copy every arena from `src` into this context, returning the ID mapping.
    /// Used to put boolean operands into one working context.
    pub fn import_context(&mut self, src: &Context) -> IdMap {
        let mut map = IdMap::default();
        self.reference_length = self.reference_length.max(src.reference_length);
        for s in src.surfaces.iter() {
            map.surface.push(self.add_surface(*s));
        }
        for c in src.curves3.iter() {
            map.curve3.push(self.add_curve3(c.clone()));
        }
        for c in src.curves2.iter() {
            map.curve2.push(self.add_curve2(c.clone()));
        }
        for v in src.vertices.iter() {
            map.vertex.push(self.add_vertex(v.point));
        }
        for e in src.edges.iter() {
            map.edge.push(self.add_edge(
                map.curve3[e.curve.0],
                map.vertex[e.v0.0],
                map.vertex[e.v1.0],
                e.t0,
                e.t1,
                e.class,
            ));
        }
        for c in src.coedges.iter() {
            map.coedge.push(self.add_coedge(
                map.edge[c.edge.0],
                c.orientation,
                map.curve2[c.pcurve.0],
            ));
        }
        for l in src.loops.iter() {
            let coedges = l.coedges.iter().map(|c| map.coedge[c.0]).collect();
            map.loop_.push(self.add_loop(coedges, l.is_outer));
        }
        for f in src.faces.iter() {
            let inners = f.inners.iter().map(|l| map.loop_[l.0]).collect();
            map.face.push(self.add_face_with_color(
                map.surface[f.surface.0],
                map.loop_[f.outer.0],
                inners,
                f.sense,
                f.prov,
                f.color.clone(),
            ));
        }
        for sh in src.shells.iter() {
            let faces = sh.faces.iter().map(|f| map.face[f.0]).collect();
            map.shell.push(self.add_shell(faces, sh.is_outer));
        }
        for so in src.solids.iter() {
            let inners = so.inners.iter().map(|s| map.shell[s.0]).collect();
            map.solid
                .push(self.add_solid(map.shell[so.outer.0], inners));
        }
        for ss in src.solidsets.iter() {
            let solids = ss.solids.iter().map(|s| map.solid[s.0]).collect();
            map.solidset
                .push(self.add_solid_set(solids, ss.source_csg_id));
        }
        map
    }

    /// Faces belonging to a solid set (all shells).
    pub fn faces_of_set(&self, set: SolidSetId) -> Vec<FaceId> {
        let mut out = Vec::new();
        for &sid in &self.solid_set(set).solids {
            let solid = self.solid(sid);
            for sh in std::iter::once(&solid.outer).chain(solid.inners.iter()) {
                out.extend(self.shell(*sh).faces.iter().copied());
            }
        }
        out
    }

    /// Edges belonging to a solid set.
    pub fn edges_of_set(&self, set: SolidSetId) -> Vec<EdgeId> {
        let mut seen = Vec::new();
        for f in self.faces_of_set(set) {
            let face = self.face(f);
            for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
                for &cid in &self.loop_(*lid).coedges {
                    let e = self.coedge(cid).edge;
                    if !seen.contains(&e) {
                        seen.push(e);
                    }
                }
            }
        }
        seen
    }

    // ---- typed getters ----------------------------------------------------

    pub fn vertex(&self, id: VertexId) -> &Vertex {
        &self.vertices.as_slice()[id.0]
    }

    pub fn vertex_mut(&mut self, id: VertexId) -> &mut Vertex {
        &mut self.vertices.items[id.0]
    }

    pub fn edge(&self, id: EdgeId) -> &Edge {
        &self.edges.as_slice()[id.0]
    }

    pub fn edge_mut(&mut self, id: EdgeId) -> &mut Edge {
        &mut self.edges.items[id.0]
    }

    pub fn coedge(&self, id: CoEdgeId) -> &CoEdge {
        &self.coedges.as_slice()[id.0]
    }

    pub fn coedge_mut(&mut self, id: CoEdgeId) -> &mut CoEdge {
        &mut self.coedges.items[id.0]
    }

    pub fn shell_mut(&mut self, id: ShellId) -> &mut Shell {
        &mut self.shells.items[id.0]
    }

    pub fn loop_mut(&mut self, id: LoopId) -> &mut Loop {
        &mut self.loops.items[id.0]
    }

    pub fn loop_(&self, id: LoopId) -> &Loop {
        &self.loops.as_slice()[id.0]
    }

    pub fn face(&self, id: FaceId) -> &Face {
        &self.faces.as_slice()[id.0]
    }

    pub fn face_mut(&mut self, id: FaceId) -> &mut Face {
        &mut self.faces.items[id.0]
    }

    pub fn shell(&self, id: ShellId) -> &Shell {
        &self.shells.as_slice()[id.0]
    }

    pub fn solid(&self, id: SolidId) -> &Solid {
        &self.solids.as_slice()[id.0]
    }

    pub fn solid_set(&self, id: SolidSetId) -> &SolidSet {
        &self.solidsets.as_slice()[id.0]
    }

    pub fn surface(&self, id: SurfaceId) -> &Surface {
        &self.surfaces.as_slice()[id.0]
    }

    pub fn curve3(&self, id: Curve3Id) -> &Curve3 {
        &self.curves3.as_slice()[id.0]
    }

    pub fn curve2(&self, id: Curve2Id) -> &Curve2 {
        &self.curves2.as_slice()[id.0]
    }

    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    pub fn shell_count(&self) -> usize {
        self.shells.len()
    }

    pub fn solid_count(&self) -> usize {
        self.solids.len()
    }

    pub fn surface_count(&self) -> usize {
        self.surfaces.len()
    }

    pub fn vertices(&self) -> impl Iterator<Item = (VertexId, &Vertex)> {
        self.vertices
            .iter()
            .enumerate()
            .map(|(i, v)| (VertexId(i), v))
    }

    pub fn edges(&self) -> impl Iterator<Item = (EdgeId, &Edge)> {
        self.edges.iter().enumerate().map(|(i, e)| (EdgeId(i), e))
    }

    pub fn coedges(&self) -> impl Iterator<Item = (CoEdgeId, &CoEdge)> {
        self.coedges
            .iter()
            .enumerate()
            .map(|(i, c)| (CoEdgeId(i), c))
    }

    pub fn loops(&self) -> impl Iterator<Item = (LoopId, &Loop)> {
        self.loops.iter().enumerate().map(|(i, l)| (LoopId(i), l))
    }

    pub fn faces(&self) -> impl Iterator<Item = (FaceId, &Face)> {
        self.faces.iter().enumerate().map(|(i, f)| (FaceId(i), f))
    }

    pub fn shells(&self) -> impl Iterator<Item = (ShellId, &Shell)> {
        self.shells.iter().enumerate().map(|(i, s)| (ShellId(i), s))
    }

    pub fn solids(&self) -> impl Iterator<Item = (SolidId, &Solid)> {
        self.solids.iter().enumerate().map(|(i, s)| (SolidId(i), s))
    }

    pub fn solid_sets(&self) -> impl Iterator<Item = (SolidSetId, &SolidSet)> {
        self.solidsets
            .iter()
            .enumerate()
            .map(|(i, s)| (SolidSetId(i), s))
    }

    // ---- side-tables ------------------------------------------------------

    pub fn rebuild_indices(&mut self) {
        let nf = self.faces.len();
        let ns = self.shells.len();
        let nsol = self.solids.len();
        let _nss = self.solidsets.len();
        let ne = self.edges.len();
        let nc = self.coedges.len();
        let nl = self.loops.len();
        let nv = self.vertices.len();

        self.shell_of_face = vec![None; nf];
        self.solid_of_shell = vec![None; ns];
        self.solidset_of_solid = vec![None; nsol];
        self.face_of_coedge = vec![None; nc];
        self.face_of_loop = vec![None; nl];
        self.coedges_of_edge = vec![Vec::new(); ne];
        self.faces_of_edge = vec![Vec::new(); ne];
        self.edges_of_shell = vec![Vec::new(); ns];
        self.vertices_of_shell = vec![Vec::new(); ns];

        for (si, shell) in self.shells.iter().enumerate() {
            for &fid in &shell.faces {
                self.shell_of_face[fid.0] = Some(ShellId(si));
            }
        }
        for (soli, solid) in self.solids.iter().enumerate() {
            for sh in std::iter::once(&solid.outer).chain(solid.inners.iter()) {
                self.solid_of_shell[sh.0] = Some(SolidId(soli));
            }
        }
        for (ssi, set) in self.solidsets.iter().enumerate() {
            for sol in &set.solids {
                self.solidset_of_solid[sol.0] = Some(SolidSetId(ssi));
            }
        }
        for (fi, face) in self.faces.iter().enumerate() {
            let f = FaceId(fi);
            for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
                self.face_of_loop[lid.0] = Some(f);
                for &cid in &self.loops.as_slice()[lid.0].coedges {
                    self.face_of_coedge[cid.0] = Some(f);
                    let e = self.coedges.as_slice()[cid.0].edge.0;
                    self.coedges_of_edge[e].push(cid);
                    if !self.faces_of_edge[e].contains(&f) {
                        self.faces_of_edge[e].push(f);
                    }
                }
            }
        }
        // Shell edge/vertex lists in deterministic defining insertion order.
        for (si, shell) in self.shells.iter().enumerate() {
            let mut edges = Vec::new();
            let mut verts = Vec::new();
            for &fid in &shell.faces {
                let face = &self.faces.as_slice()[fid.0];
                for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
                    for &cid in &self.loops.as_slice()[lid.0].coedges {
                        let coedge = &self.coedges.as_slice()[cid.0];
                        if !edges.contains(&coedge.edge) {
                            edges.push(coedge.edge);
                        }
                        let e = &self.edges.as_slice()[coedge.edge.0];
                        for v in [e.v0, e.v1] {
                            if !verts.contains(&v) {
                                verts.push(v);
                            }
                        }
                    }
                }
            }
            self.edges_of_shell[si] = edges;
            self.vertices_of_shell[si] = verts;
        }
        debug_assert!(self.coedges_of_edge.len() <= ne);
        debug_assert!(self.vertices.len() == nv);
        self.indices_valid = true;
    }

    fn ensure_indices(&self) {
        assert!(
            self.indices_valid,
            "rebuild_indices() must be called before reading side-tables"
        );
    }

    pub fn coedges_of_edge(&self, e: EdgeId) -> &[CoEdgeId] {
        self.ensure_indices();
        &self.coedges_of_edge[e.0]
    }

    pub fn faces_of_edge(&self, e: EdgeId) -> &[FaceId] {
        self.ensure_indices();
        &self.faces_of_edge[e.0]
    }

    pub fn face_of_coedge(&self, c: CoEdgeId) -> Option<FaceId> {
        self.ensure_indices();
        self.face_of_coedge[c.0]
    }

    pub fn face_of_loop(&self, l: LoopId) -> Option<FaceId> {
        self.ensure_indices();
        self.face_of_loop[l.0]
    }

    pub fn shell_of_face(&self, f: FaceId) -> Option<ShellId> {
        self.ensure_indices();
        self.shell_of_face[f.0]
    }

    pub fn edges_of_shell(&self, s: ShellId) -> &[EdgeId] {
        self.ensure_indices();
        &self.edges_of_shell[s.0]
    }

    pub fn vertices_of_shell(&self, s: ShellId) -> &[VertexId] {
        self.ensure_indices();
        &self.vertices_of_shell[s.0]
    }

    // ---- validation -------------------------------------------------------

    /// Check the structural invariants for a whole context. Use
    /// `validate_set` when a working context also retains abandoned operands.
    pub fn validate(&mut self) -> Result<()> {
        self.rebuild_indices();
        let mut faces: Vec<FaceId> = Vec::new();
        for (_, set) in self.solid_sets() {
            for &sid in &set.solids {
                let solid = self.solid(sid);
                for sh in std::iter::once(&solid.outer).chain(solid.inners.iter()) {
                    for &f in &self.shell(*sh).faces {
                        if !faces.contains(&f) {
                            faces.push(f);
                        }
                    }
                }
            }
        }
        self.validate_faces(&faces)
    }

    /// Validate only the faces reachable from one solid set.
    pub fn validate_set(&mut self, set: SolidSetId) -> Result<()> {
        self.rebuild_indices();
        let faces = self.faces_of_set(set);
        self.validate_faces(&faces)
    }

    fn validate_faces(&self, faces: &[FaceId]) -> Result<()> {
        let mut loops: Vec<LoopId> = Vec::new();
        let mut coedges: Vec<CoEdgeId> = Vec::new();
        let mut edges: Vec<EdgeId> = Vec::new();
        let mut face_of_coedge: Vec<(CoEdgeId, FaceId)> = Vec::new();
        for &f in faces {
            let face = self.face(f);
            for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
                if !loops.contains(lid) {
                    loops.push(*lid);
                }
                for &cid in &self.loop_(*lid).coedges {
                    if !coedges.contains(&cid) {
                        coedges.push(cid);
                        face_of_coedge.push((cid, f));
                    }
                    let e = self.coedge(cid).edge;
                    if !edges.contains(&e) {
                        edges.push(e);
                    }
                }
            }
        }
        self.check_edge_manifold(&edges, &coedges)?;
        self.check_loops_contiguous(&loops)?;
        self.check_curve_consistency(&coedges, &face_of_coedge)?;
        self.check_winding(&loops)?;
        Ok(())
    }

    fn check_edge_manifold(&self, edges: &[EdgeId], coedges: &[CoEdgeId]) -> Result<()> {
        for &ei in edges {
            let edge = self.edge(ei);
            let cs: Vec<CoEdgeId> = coedges
                .iter()
                .copied()
                .filter(|c| self.coedge(*c).edge == ei)
                .collect();
            if cs.len() != 2 {
                return topology(format!("edge {ei:?} has {} coedges", cs.len()));
            }
            let o0 = self.coedge(cs[0]).orientation;
            let o1 = self.coedge(cs[1]).orientation;
            if o0 == o1 {
                return topology(format!("edge {ei:?} has two {o0:?} coedges"));
            }
            // Endpoints must agree with the geometric curve.
            let p0 = self.curve3(edge.curve).eval(edge.t0);
            let p1 = self.curve3(edge.curve).eval(edge.t1);
            let r = (p1 - p0)
                .length()
                .max(p0.length())
                .max(p1.length())
                .max(crate::tolerance::MIN_SCALE);
            // A clipped arc ends at the middle of a face boundary's tolerance
            // band, up to half a band width (a few times `eps_rel`) from the
            // vertex it was snapped to.
            let end_tol = 10.0 * self.tolerance.eps_rel * r;
            if self.vertex(edge.v0).point.distance(p0) > end_tol
                || self.vertex(edge.v1).point.distance(p1) > end_tol
            {
                return topology(format!(
                    "edge {ei:?} endpoints do not match its vertices (curve ends {} and {}, \
                     vertices {} and {}, tolerance {:.3e})",
                    fmt_pt(p0),
                    fmt_pt(p1),
                    fmt_pt(self.vertex(edge.v0).point),
                    fmt_pt(self.vertex(edge.v1).point),
                    end_tol
                ));
            }
        }
        Ok(())
    }

    fn start_vertex(&self, c: CoEdgeId) -> VertexId {
        let c = self.coedge(c);
        let e = self.edge(c.edge);
        match c.orientation {
            Orientation::Forward => e.v0,
            Orientation::Reverse => e.v1,
        }
    }

    fn end_vertex(&self, c: CoEdgeId) -> VertexId {
        let c = self.coedge(c);
        let e = self.edge(c.edge);
        match c.orientation {
            Orientation::Forward => e.v1,
            Orientation::Reverse => e.v0,
        }
    }

    fn check_loops_contiguous(&self, loops: &[LoopId]) -> Result<()> {
        for &li in loops {
            let l = self.loop_(li);
            if l.coedges.is_empty() {
                return topology(format!("loop {li:?} is empty"));
            }
            for i in 0..l.coedges.len() {
                let a = l.coedges[i];
                let b = l.coedges[(i + 1) % l.coedges.len()];
                if self.end_vertex(a) != self.start_vertex(b) {
                    return topology(format!("loop {li:?} is not contiguous at coedge {i}"));
                }
            }
        }
        Ok(())
    }

    fn loop_area_uv(&self, l: LoopId) -> f64 {
        let mut pts: Vec<Point2> = Vec::new();
        for &cid in &self.loop_(l).coedges {
            let c = self.coedge(cid);
            let e = self.edge(c.edge);
            let curve = self.curve2(c.pcurve);
            let n = 12;
            let (ta, tb) = match c.orientation {
                Orientation::Forward => (e.t0, e.t1),
                Orientation::Reverse => (e.t1, e.t0),
            };
            for i in 0..n {
                let t = ta + (tb - ta) * i as f64 / n as f64;
                pts.push(curve.eval(t));
            }
        }
        let mut area = 0.0;
        for i in 0..pts.len() {
            area += 0.5 * pts[i].cross(pts[(i + 1) % pts.len()]);
        }
        area
    }

    fn check_winding(&self, loops: &[LoopId]) -> Result<()> {
        for &li in loops {
            let l = self.loop_(li);
            let area = self.loop_area_uv(li);
            let face = match self.face_of_loop(li) {
                Some(f) => self.face(f),
                None => continue,
            };
            // `area` is a uv area, so its tolerance is a fraction of the face's
            // uv bounding-box *area* (per-axis extents; uv is anisotropic).
            let (su, sv) = self.face_uv_extent(self.face_of_loop(li).unwrap());
            let eps =
                1e-9 * su.max(crate::tolerance::MIN_SCALE) * sv.max(crate::tolerance::MIN_SCALE);
            // Boundary orientation is consistent with the outward normal:
            // Aligned faces have CCW outers, AntiAligned faces CW outers.
            let sign = match face.sense {
                FaceSense::Aligned => 1.0,
                FaceSense::AntiAligned => -1.0,
            };
            let oriented = area * sign;
            if l.is_outer {
                if oriented < -eps {
                    return topology(format!(
                        "outer loop {li:?} is wound against its outward normal"
                    ));
                }
            } else if oriented > eps {
                return topology(format!(
                    "inner loop {li:?} is wound against its outward normal"
                ));
            }
        }
        Ok(())
    }

    /// Per-axis extents `(du, dv)` of the face's uv bounding box.
    fn face_uv_extent(&self, f: FaceId) -> (f64, f64) {
        let face = self.face(f);
        let mut lo = Point2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for &cid in &self.loop_(*lid).coedges {
                let c = self.coedge(cid);
                let e = self.edge(c.edge);
                let curve = self.curve2(c.pcurve);
                for k in 0..=4 {
                    let t = e.t0 + (e.t1 - e.t0) * k as f64 / 4.0;
                    let p = curve.eval(t);
                    lo = Point2::new(lo.u.min(p.u), lo.v.min(p.v));
                    hi = Point2::new(hi.u.max(p.u), hi.v.max(p.v));
                }
            }
        }
        (hi.u - lo.u, hi.v - lo.v)
    }

    fn check_curve_consistency(
        &self,
        coedges: &[CoEdgeId],
        face_of_coedge: &[(CoEdgeId, FaceId)],
    ) -> Result<()> {
        for &ci in coedges {
            let c = self.coedge(ci);
            let face_id = match face_of_coedge.iter().find(|(id, _)| *id == ci) {
                Some((_, f)) => *f,
                None => continue,
            };
            let e = self.edge(c.edge);
            let surface = self.surface(self.face(face_id).surface);
            let pcurve = self.curve2(c.pcurve);
            let curve3 = self.curve3(e.curve);
            for k in 0..=4 {
                let t = e.t0 + (e.t1 - e.t0) * k as f64 / 4.0;
                let p2 = pcurve.eval(t);
                let p3 = surface.eval(p2.u, p2.v);
                let want = curve3.eval(t);
                let mut r = (curve3.eval(e.t1) - curve3.eval(e.t0))
                    .length()
                    .max(want.length())
                    .max(crate::tolerance::MIN_SCALE);
                // A pole or an apex is an edge of no length: at the origin nothing but its face
                // says how large an error is (a sphere resting on z = 0).
                if e.v0 == e.v1 {
                    r = r.max(self.face_bbox(face_id).diagonal());
                }
                let err = p3.distance(want);
                if err > 1e-7 * r {
                    if std::env::var("JEF_DEBUG").is_ok() {
                        eprintln!(
                            "BADCOEDGE {ci:?} edge {:?} t=[{},{}] curve3 {} pcurve {} v=({:?},{:?})",
                            c.edge,
                            e.t0,
                            e.t1,
                            curve3.type_name(),
                            pcurve.type_name(),
                            e.v0,
                            e.v1
                        );
                    }
                    return topology(format!(
                        "coedge {ci:?} pcurve is inconsistent with its 3D curve \
                         (face {face_id:?} on a {}, t={t:.6}, error {err:.3e}, tolerance {:.3e}; \
                         pcurve gives uv ({:.6e}, {:.6e}) = {}, the 3D curve is at {})",
                        surface.type_name(),
                        1e-7 * r,
                        p2.u,
                        p2.v,
                        fmt_pt(p3),
                        fmt_pt(want)
                    ));
                }
            }
        }
        Ok(())
    }

    /// Bounding box of a solid set, from its vertices.
    /// How far a vertex of `set` may be from the exact point it stands for: the kernel's
    /// vertex snap, `VERTEX_SNAP_REL` times its reference length. That is the largest
    /// reference length of the booleans that built the model, and at least the set's own
    /// diagonal (the reference a boolean on it would use; a primitive's vertices are exact).
    pub fn vertex_snap_length(&self, set: SolidSetId) -> f64 {
        let diag = self.solid_set_bbox(set).diagonal();
        VERTEX_SNAP_REL * self.reference_length.max(diag)
    }

    pub fn solid_set_bbox(&self, set: SolidSetId) -> Aabb {
        let mut b = Aabb::empty();
        for &sid in &self.solid_set(set).solids {
            let solid = self.solid(sid);
            for sh in std::iter::once(&solid.outer).chain(solid.inners.iter()) {
                for &v in self.vertices_of_shell(*sh) {
                    b.grow(self.vertex(v).point);
                }
            }
        }
        b
    }

    /// Bounding box of a face, from its loops.
    pub fn face_bbox(&self, f: FaceId) -> Aabb {
        let face = self.face(f);
        let mut b = Aabb::empty();
        for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
            for &cid in &self.loop_(*lid).coedges {
                let c = self.coedge(cid);
                let e = self.edge(c.edge);
                let curve = self.curve3(e.curve);
                b = b.union(&curve.bbox());
            }
        }
        b
    }

    pub fn solid_bbox(&self, s: SolidId) -> Aabb {
        let solid = self.solid(s);
        let mut b = Aabb::empty();
        for sh in std::iter::once(&solid.outer).chain(solid.inners.iter()) {
            for &v in self.vertices_of_shell(*sh) {
                b.grow(self.vertex(v).point);
            }
        }
        b
    }
}

fn face_outward_normal_at(ctx: &Context, face_id: FaceId, point: Point3) -> Option<Point3> {
    let face = ctx.face(face_id);
    let surface = ctx.surface(face.surface);
    let uv = surface.project_uv(point)?;
    let normal = surface.normal(uv.u, uv.v)?;
    Some(match face.sense {
        FaceSense::Aligned => normal,
        FaceSense::AntiAligned => -normal,
    })
}

/// Classify an edge from the exact outward normals of its two adjacent faces.
/// Samples a few interior edge points so a singularity at one endpoint does not
/// decide the class. If no normal pair can be evaluated, classify conservatively
/// as a feature.
pub fn classify_edge_between_faces(
    ctx: &Context,
    fa: FaceId,
    fb: FaceId,
    curve: &Curve3,
    t0: f64,
    t1: f64,
) -> EdgeClass {
    let mut evaluated = false;
    let mut max_angle = 0.0_f64;
    for k in 1..=3 {
        let t = t0 + (t1 - t0) * k as f64 / 4.0;
        let point = curve.eval(t);
        let (Some(na), Some(nb)) = (
            face_outward_normal_at(ctx, fa, point),
            face_outward_normal_at(ctx, fb, point),
        ) else {
            continue;
        };
        evaluated = true;
        let angle = na.cross(nb).length().atan2(na.dot(nb));
        max_angle = max_angle.max(angle);
    }
    if evaluated {
        EdgeClass::from_angle(max_angle)
    } else {
        EdgeClass::Feature
    }
}

/// Convenience for building one solid set containing one shell/solid.
pub fn add_single_solid(ctx: &mut Context, faces: Vec<FaceId>, source_csg_id: u64) -> SolidSetId {
    let shell = ctx.add_shell(faces, true);
    let solid = ctx.add_solid(shell, Vec::new());
    ctx.add_solid_set(vec![solid], source_csg_id)
}

/// Sample a face's loops (outer first, then holes) into uv polylines.
pub fn face_uv_contours(ctx: &Context, face_id: FaceId) -> Vec<Vec<Point2>> {
    face_uv_contours_n(ctx, face_id, 64)
}

/// `face_uv_contours` with `curved_n` samples per curved pcurve (lines and
/// Béziers always 16).
pub fn face_uv_contours_n(ctx: &Context, face_id: FaceId, curved_n: usize) -> Vec<Vec<Point2>> {
    let face = ctx.face(face_id);
    let mut out = Vec::new();
    for lid in std::iter::once(&face.outer).chain(face.inners.iter()) {
        let mut pts: Vec<Point2> = Vec::new();
        let coedges = &ctx.loop_(*lid).coedges;
        // A coedge's uv point at its start and end (its orientation applied).
        let ends = |cid: CoEdgeId| {
            let c = ctx.coedge(cid);
            let e = ctx.edge(c.edge);
            let curve = ctx.curve2(c.pcurve);
            match c.orientation {
                Orientation::Forward => (curve.eval(e.t0), curve.eval(e.t1)),
                Orientation::Reverse => (curve.eval(e.t1), curve.eval(e.t0)),
            }
        };
        for (k, &cid) in coedges.iter().enumerate() {
            let c = ctx.coedge(cid);
            let e = ctx.edge(c.edge);
            let curve = ctx.curve2(c.pcurve);
            // A polygon through 16 samples of a half circle misplaces its
            // boundary by 0.5% of the radius, enough for a ray that crosses a
            // cap near a hole's rim to be classified on the wrong side. Curved
            // pcurves get a finer polygon.
            let n = match curve {
                Curve2::Line(_) | Curve2::Quad(_) | Curve2::Cubic(_) => 16,
                Curve2::Arc(_) | Curve2::Ellipse(_) | Curve2::Ssi(_) | Curve2::Numeric(_) => {
                    curved_n
                }
            };
            for i in 0..n {
                let f = i as f64 / n as f64;
                let t = match c.orientation {
                    Orientation::Forward => e.t0 + (e.t1 - e.t0) * f,
                    Orientation::Reverse => e.t1 + (e.t0 - e.t1) * f,
                };
                pts.push(curve.eval(t));
            }
            // At a singular point of the surface (a cone's apex, between its two
            // seams) consecutive coedges meet in 3D but not in uv: (2*pi, 0) and
            // (pi, 0). Each coedge is sampled without its end, so the polygon would
            // close the gap with a chord from the last sample, cutting a wedge next to
            // the apex out of the face. Keep the end: the gap is then closed along the
            // singular side of the domain.
            let (_, end) = ends(cid);
            let (next_start, _) = ends(coedges[(k + 1) % coedges.len()]);
            if end.distance(next_start) > 1e-9 * (1.0 + end.u.abs().max(end.v.abs())) {
                pts.push(end);
            }
        }
        if !pts.is_empty() {
            out.push(pts);
        }
    }
    out
}

/// Classify a uv point against a face's domain.
pub fn point_in_face(
    ctx: &Context,
    face_id: FaceId,
    uv: Point2,
    tol: &Tolerance,
) -> crate::pip2d::Containment {
    let contours = face_uv_contours(ctx, face_id);
    crate::pip2d::classify_sampled(uv, &contours, tol).unwrap_or(crate::pip2d::Containment::Outside)
}

pub fn face_area_in_uv(ctx: &Context, loop_id: LoopId) -> f64 {
    let mut area = 0.0;
    let mut pts = Vec::new();
    for &cid in &ctx.loop_(loop_id).coedges {
        let c = ctx.coedge(cid);
        let e = ctx.edge(c.edge);
        let curve = ctx.curve2(c.pcurve);
        let n = 16;
        for i in 0..n {
            let f = i as f64 / n as f64;
            let t = match c.orientation {
                Orientation::Forward => e.t0 + (e.t1 - e.t0) * f,
                Orientation::Reverse => e.t1 + (e.t0 - e.t1) * f,
            };
            pts.push(curve.eval(t));
        }
    }
    for i in 0..pts.len() {
        area += 0.5 * pts[i].cross(pts[(i + 1) % pts.len()]);
    }
    area
}

pub(crate) fn fmt_pt(p: Point3) -> String {
    format!("({:.9e}, {:.9e}, {:.9e})", p.x, p.y, p.z)
}

pub fn err_invalid_input<T>(msg: impl Into<String>) -> Result<T> {
    Err(JefScadError::InvalidInput(msg.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::{build_cuboid, build_extrusion};
    use crate::linalg::Mat4;
    use crate::path::PathData;

    #[test]
    fn arenas_and_ids_are_stable() {
        let mut ctx = Context::new(Tolerance::default());
        let a = ctx.add_vertex(Point3::new(1.0, 2.0, 3.0));
        let b = ctx.add_vertex(Point3::new(4.0, 5.0, 6.0));
        assert_eq!(a.index(), 0);
        assert_eq!(b.index(), 1);
        assert_eq!(ctx.vertex(a).point, Point3::new(1.0, 2.0, 3.0));
        ctx.vertex_mut(b).point = Point3::new(0.0, 0.0, 0.0);
        assert_eq!(ctx.vertex(b).point, Point3::ZERO);
    }

    #[test]
    fn cuboid_rebuild_and_validate() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cuboid(&mut ctx, 20.0, 20.0, 20.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate().unwrap();
        assert_eq!(ctx.solid_count(), 1);
        assert_eq!(ctx.face_count(), 6);
        assert_eq!(ctx.edge_count(), 12);
        assert_eq!(ctx.vertex_count(), 8);
        let bbox = ctx.solid_set_bbox(set);
        assert!(bbox.min.distance(Point3::new(0.0, 0.0, 0.0)) < 1e-9);
        assert!(bbox.max.distance(Point3::new(20.0, 20.0, 20.0)) < 1e-9);
        // Every edge has exactly two coedges, in different faces.
        for (e, _) in ctx.edges().collect::<Vec<_>>() {
            let cs = ctx.coedges_of_edge(e);
            assert_eq!(cs.len(), 2);
            assert_ne!(ctx.face_of_coedge(cs[0]), ctx.face_of_coedge(cs[1]));
        }
    }

    #[test]
    fn edge_class_uses_surface_continuity() {
        let mut ctx = Context::new(Tolerance::default());
        let p0 = ctx.add_surface(Surface::plane(
            Point3::ZERO,
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
        ));
        let p0_again = ctx.add_surface(Surface::plane(
            Point3::ZERO,
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
        ));
        let theta = 18.0_f64.to_radians();
        let p18 = ctx.add_surface(Surface::plane(
            Point3::ZERO,
            Point3::new(theta.cos(), 0.0, theta.sin()),
            Point3::new(0.0, 1.0, 0.0),
        ));
        let prov = Provenance {
            source_csg_id: 0,
            geom_id: 0,
        };
        let loop_ = ctx.add_loop(Vec::new(), true);
        let f0 = ctx.add_face(p0, loop_, Vec::new(), FaceSense::Aligned, prov);
        let f0_again = ctx.add_face(p0_again, loop_, Vec::new(), FaceSense::Aligned, prov);
        let f18 = ctx.add_face(p18, loop_, Vec::new(), FaceSense::Aligned, prov);
        let curve = Curve3::line(Point3::ZERO, Point3::new(0.0, 1.0, 0.0));

        assert_eq!(
            classify_edge_between_faces(&ctx, f0, f0_again, &curve, 0.0, 1.0),
            EdgeClass::Smooth
        );
        assert_eq!(
            classify_edge_between_faces(&ctx, f0, f18, &curve, 0.0, 1.0),
            EdgeClass::Feature
        );
    }

    #[test]
    fn extrusion_with_hole_validates() {
        let mut ctx = Context::new(Tolerance::default());
        let path = PathData::new()
            .start_contour(-5.0, -5.0)
            .unwrap()
            .line_to(5.0, -5.0)
            .unwrap()
            .line_to(5.0, 5.0)
            .unwrap()
            .line_to(-5.0, 5.0)
            .unwrap()
            .close()
            .unwrap()
            .start_contour(-2.0, -2.0)
            .unwrap()
            .line_to(-2.0, 2.0)
            .unwrap()
            .line_to(2.0, 2.0)
            .unwrap()
            .line_to(2.0, -2.0)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        let set = build_extrusion(&mut ctx, &path, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate().unwrap();
        let bbox = ctx.solid_set_bbox(set);
        assert!(bbox.min.distance(Point3::new(-5.0, -5.0, 0.0)) < 1e-9);
        assert!(bbox.max.distance(Point3::new(5.0, 5.0, 5.0)) < 1e-9);
    }
}
