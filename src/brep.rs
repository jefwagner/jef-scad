//! Boundary-representation topology, arenas, and derived side-tables.
//!
//! Only defining fields live on the structs; convenience references are rebuilt
//! by `Context::rebuild_indices()`.

use crate::error::{JefscadError, Result, topology};
use crate::geom::{Curve2, Curve3, Surface};
use crate::linalg::{Aabb, Point2, Point3};
use crate::tolerance::Tolerance;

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

#[derive(Clone, Debug)]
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
    ) -> EdgeId {
        self.indices_valid = false;
        EdgeId(self.edges.push(Edge {
            curve,
            v0,
            v1,
            t0,
            t1,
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
        self.indices_valid = false;
        FaceId(self.faces.push(Face {
            surface,
            outer,
            inners,
            sense,
            prov,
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

    /// Check the structural invariants that Tier 1 relies on.
    pub fn validate(&mut self) -> Result<()> {
        self.rebuild_indices();
        self.check_edge_manifold()?;
        self.check_loops_contiguous()?;
        self.check_curve_consistency()?;
        self.check_winding()?;
        self.check_no_dangling_vertices()?;
        Ok(())
    }

    fn check_edge_manifold(&self) -> Result<()> {
        for (ei, edge) in self.edges() {
            let cs = self.coedges_of_edge(ei);
            if cs.len() != 2 {
                return topology(format!("edge {ei:?} has {} coedges", cs.len()));
            }
            let o0 = self.coedge(cs[0]).orientation;
            let o1 = self.coedge(cs[1]).orientation;
            if o0 == o1 {
                return topology(format!("edge {ei:?} has two {:?} coedges", o0));
            }
            if self.face_of_coedge(cs[0]) == self.face_of_coedge(cs[1]) {
                return topology(format!("edge {ei:?} has both coedges in one face"));
            }
            // Endpoints must agree with the geometric curve.
            let p0 = self.curve3(edge.curve).eval(edge.t0);
            let p1 = self.curve3(edge.curve).eval(edge.t1);
            let r = (p1 - p0).length().max(1.0);
            if self.vertex(edge.v0).point.distance(p0) > self.tolerance.eps_rel * r
                || self.vertex(edge.v1).point.distance(p1) > self.tolerance.eps_rel * r
            {
                return topology(format!("edge {ei:?} endpoints do not match its vertices"));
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

    fn check_loops_contiguous(&self) -> Result<()> {
        for (li, l) in self.loops() {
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
        // Sample each coedge's pcurve in traversal direction and shoelace.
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
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            area += 0.5 * a.cross(b);
        }
        area
    }

    fn check_winding(&self) -> Result<()> {
        for (li, l) in self.loops() {
            let area = self.loop_area_uv(li);
            let scale = match self.face_of_loop(li) {
                Some(f) => self.face_uv_scale(f),
                None => 1.0,
            };
            let eps = 1e-9 * scale.max(1.0);
            if l.is_outer {
                if area < -eps {
                    return topology(format!("outer loop {li:?} is clockwise"));
                }
            } else if area > eps {
                return topology(format!("inner loop {li:?} is counter-clockwise"));
            }
        }
        Ok(())
    }

    fn face_uv_scale(&self, f: FaceId) -> f64 {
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
        hi.distance(lo)
    }

    fn check_curve_consistency(&self) -> Result<()> {
        for (ci, c) in self.coedges() {
            let face_id = match self.face_of_coedge(ci) {
                Some(f) => f,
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
                let r = (curve3.eval(e.t1) - curve3.eval(e.t0)).length().max(1.0);
                if p3.distance(want) > 1e-7 * r + 1e-12 {
                    return topology(format!(
                        "coedge {ci:?} pcurve is inconsistent with its 3D curve"
                    ));
                }
            }
        }
        Ok(())
    }

    fn check_no_dangling_vertices(&self) -> Result<()> {
        let mut used = vec![false; self.vertices.len()];
        for (_, e) in self.edges() {
            used[e.v0.0] = true;
            used[e.v1.0] = true;
        }
        for (i, u) in used.iter().enumerate() {
            if !u {
                return topology(format!("vertex {i} is not referenced by any edge"));
            }
        }
        Ok(())
    }

    /// Bounding box of a solid set, from its vertices.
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

/// Convenience for building one solid set containing one shell/solid.
pub fn add_single_solid(ctx: &mut Context, faces: Vec<FaceId>, source_csg_id: u64) -> SolidSetId {
    let shell = ctx.add_shell(faces, true);
    let solid = ctx.add_solid(shell, Vec::new());
    ctx.add_solid_set(vec![solid], source_csg_id)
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

pub fn err_invalid_input<T>(msg: impl Into<String>) -> Result<T> {
    Err(JefscadError::InvalidInput(msg.into()))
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
        assert!(bbox.min.distance(Point3::new(-10.0, -10.0, -10.0)) < 1e-9);
        assert!(bbox.max.distance(Point3::new(10.0, 10.0, 10.0)) < 1e-9);
        // Every edge has exactly two coedges, in different faces.
        for (e, _) in ctx.edges().collect::<Vec<_>>() {
            let cs = ctx.coedges_of_edge(e);
            assert_eq!(cs.len(), 2);
            assert_ne!(ctx.face_of_coedge(cs[0]), ctx.face_of_coedge(cs[1]));
        }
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
