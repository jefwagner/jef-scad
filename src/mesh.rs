//! Internal half-edge triangle mesh.
//!
//! The persistent mesh is a DCEL. Indexed triangle lists are produced only at
//! output boundaries (`to_indexed`) and consumed only when importing a mesh
//! (`from_indexed`).

use std::collections::HashMap;

use crate::brep::{
    EdgeClass, EdgeId as BrepEdgeId, FaceId as BrepFaceId, VertexId as BrepVertexId,
};
use crate::color::Color;
use crate::error::{Result, topology};
use crate::linalg::{Aabb, Point2, Point3};

macro_rules! mesh_id {
    ($name:ident) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub usize);

        impl $name {
            pub fn index(self) -> usize {
                self.0
            }
        }
    };
}

mesh_id!(MeshVertexId);
mesh_id!(HalfEdgeId);
mesh_id!(MeshEdgeId);
mesh_id!(MeshFaceId);

#[derive(Clone, Debug, PartialEq)]
pub struct MeshVertex {
    pub position: Point3,
    pub outgoing: Option<HalfEdgeId>,
    pub source: Option<BrepVertexId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HalfEdge {
    pub origin: MeshVertexId,
    pub twin: Option<HalfEdgeId>,
    pub next: HalfEdgeId,
    pub prev: HalfEdgeId,
    pub face: Option<MeshFaceId>,
    pub edge: MeshEdgeId,
    pub uv: Option<Point2>,
    pub normal: Option<Point3>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshEdge {
    pub half_edge: HalfEdgeId,
    pub feature: bool,
    pub locked: bool,
    pub source: Option<BrepEdgeId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeshFace {
    pub half_edge: HalfEdgeId,
    pub source: Option<BrepFaceId>,
    pub normal: Option<Point3>,
    pub color: Option<Color>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    vertices: Vec<MeshVertex>,
    half_edges: Vec<HalfEdge>,
    edges: Vec<MeshEdge>,
    faces: Vec<MeshFace>,
}

/// Output-only indexed triangle representation. Never stored inside `Mesh`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct IndexedMesh {
    pub vertices: Vec<Point3>,
    pub triangles: Vec<[u32; 3]>,
    pub normals: Option<Vec<Point3>>,
    /// Per-face-vertex normals, three per triangle in triangle/corner order.
    /// `None` unless every corner has a populated normal.
    pub corner_normals: Option<Vec<Point3>>,
    pub uvs: Option<Vec<[f64; 2]>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaceSplit {
    pub vertex: MeshVertexId,
    pub faces: [MeshFaceId; 3],
}

#[derive(Clone, Debug, Default)]
pub struct MeshBuilder {
    mesh: Mesh,
    edge_map: HashMap<(usize, usize), HalfEdgeId>,
    boundary_edges: HashMap<(usize, usize), (EdgeClass, Option<BrepEdgeId>)>,
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_vertex(&mut self, position: Point3, source: Option<BrepVertexId>) -> u32 {
        let id = self.mesh.vertices.len() as u32;
        self.mesh.vertices.push(MeshVertex {
            position,
            outgoing: None,
            source,
        });
        id
    }

    /// Mark a mesh edge as lying on a source b-rep edge. This is normally done
    /// before the incident triangles are added, but updating an existing mesh
    /// edge is also supported.
    pub fn mark_boundary_edge(
        &mut self,
        a: u32,
        b: u32,
        class: EdgeClass,
        source: Option<BrepEdgeId>,
    ) {
        if a == b {
            return;
        }
        let key = if a < b {
            (a as usize, b as usize)
        } else {
            (b as usize, a as usize)
        };
        self.boundary_edges.insert(key, (class, source));
        if let Some(&h) = self.edge_map.get(&key) {
            let edge = self.mesh.half_edges[h.0].edge;
            let e = &mut self.mesh.edges[edge.0];
            e.feature = class.is_feature();
            e.locked = class.is_feature();
            e.source = source;
        }
    }

    pub fn add_triangle(
        &mut self,
        tri: [u32; 3],
        source_face: Option<BrepFaceId>,
        color: Option<Color>,
    ) -> Result<MeshFaceId> {
        let idx = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
        for &i in &idx {
            if i >= self.mesh.vertices.len() {
                return topology(format!("mesh triangle references missing vertex {i}"));
            }
        }
        if idx[0] == idx[1] || idx[1] == idx[2] || idx[2] == idx[0] {
            return topology("mesh triangle is degenerate");
        }

        let face_id = MeshFaceId(self.mesh.faces.len());
        let base = self.mesh.half_edges.len();
        let ids = [HalfEdgeId(base), HalfEdgeId(base + 1), HalfEdgeId(base + 2)];
        for k in 0..3 {
            self.mesh.half_edges.push(HalfEdge {
                origin: MeshVertexId(idx[k]),
                twin: None,
                next: ids[(k + 1) % 3],
                prev: ids[(k + 2) % 3],
                face: Some(face_id),
                edge: MeshEdgeId(usize::MAX),
                uv: None,
                normal: None,
            });
            let vertex = &mut self.mesh.vertices[idx[k]];
            if vertex.outgoing.is_none() {
                vertex.outgoing = Some(ids[k]);
            }
        }
        self.mesh.faces.push(MeshFace {
            half_edge: ids[0],
            source: source_face,
            normal: None,
            color,
        });

        for k in 0..3 {
            let a = idx[k];
            let b = idx[(k + 1) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            // An entry is stale when a later edit of the mesh (a uv Delaunay flip of
            // a curved face's diagonal) moved its half-edge to other vertices: the
            // chord is gone, and a face on the same two vertices makes a new edge
            // (gap 2: a plane face on a torus's two section curves).
            let stale = self.edge_map.get(&key).is_some_and(|&h| {
                let he = &self.mesh.half_edges[h.0];
                let (o, d) = (he.origin.0, self.mesh.half_edges[he.next.0].origin.0);
                !((o == a && d == b) || (o == b && d == a))
            });
            if stale {
                self.edge_map.remove(&key);
            }
            if let Some(&existing) = self.edge_map.get(&key) {
                let (existing_twin, existing_origin, existing_edge) = {
                    let h = &self.mesh.half_edges[existing.0];
                    (h.twin, h.origin, h.edge)
                };
                if existing_twin.is_some() {
                    let (pa, pb) = (
                        self.mesh.vertices[a].position,
                        self.mesh.vertices[b].position,
                    );
                    return topology(format!(
                        "mesh edge ({a}, {b}) has more than two incident faces (from \
                         ({:.6e}, {:.6e}, {:.6e}) to ({:.6e}, {:.6e}, {:.6e}); new triangle from {:?})",
                        pa.x, pa.y, pa.z, pb.x, pb.y, pb.z, source_face
                    ));
                }
                if existing_origin.0 == a {
                    return topology(format!(
                        "mesh edge ({a}, {b}) is traversed twice in the same direction"
                    ));
                }
                let new_id = ids[k];
                self.mesh.half_edges[existing.0].twin = Some(new_id);
                self.mesh.half_edges[new_id.0].twin = Some(existing);
                self.mesh.half_edges[new_id.0].edge = existing_edge;
            } else {
                let edge_id = MeshEdgeId(self.mesh.edges.len());
                let (feature, source) = self
                    .boundary_edges
                    .get(&key)
                    .map(|(class, source)| (class.is_feature(), *source))
                    .unwrap_or((false, None));
                self.mesh.edges.push(MeshEdge {
                    half_edge: ids[k],
                    feature,
                    locked: feature,
                    source,
                });
                self.mesh.half_edges[ids[k].0].edge = edge_id;
                self.edge_map.insert(key, ids[k]);
            }
        }
        Ok(face_id)
    }

    pub fn set_face_uvs(&mut self, face: MeshFaceId, uvs: [Option<Point2>; 3]) -> Result<()> {
        self.mesh.set_face_uvs(face, uvs)
    }

    pub fn face_uvs(&self, face: MeshFaceId) -> Result<[Option<Point2>; 3]> {
        self.mesh.face_uvs(face)
    }

    pub(crate) fn vertex_position(&self, id: u32) -> Point3 {
        self.mesh.vertices[id as usize].position
    }

    pub(crate) fn mesh_mut(&mut self) -> &mut Mesh {
        &mut self.mesh
    }

    pub fn split_face(
        &mut self,
        face: MeshFaceId,
        position: Point3,
        uv: Option<Point2>,
    ) -> Result<FaceSplit> {
        self.mesh.split_face(face, position, uv)
    }

    pub fn finish(self) -> Mesh {
        self.mesh
    }
}

impl Mesh {
    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    pub fn half_edge_count(&self) -> usize {
        self.half_edges.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn face_count(&self) -> usize {
        self.faces.len()
    }

    pub fn vertex(&self, id: MeshVertexId) -> &MeshVertex {
        &self.vertices[id.0]
    }

    pub fn vertex_mut(&mut self, id: MeshVertexId) -> &mut MeshVertex {
        &mut self.vertices[id.0]
    }

    pub fn half_edge(&self, id: HalfEdgeId) -> &HalfEdge {
        &self.half_edges[id.0]
    }

    pub fn half_edge_mut(&mut self, id: HalfEdgeId) -> &mut HalfEdge {
        &mut self.half_edges[id.0]
    }

    pub fn edge(&self, id: MeshEdgeId) -> &MeshEdge {
        &self.edges[id.0]
    }

    pub fn edge_mut(&mut self, id: MeshEdgeId) -> &mut MeshEdge {
        &mut self.edges[id.0]
    }

    pub fn face(&self, id: MeshFaceId) -> &MeshFace {
        &self.faces[id.0]
    }

    /// Per-triangle face colors in triangle order.
    pub fn face_colors(&self) -> Vec<Option<Color>> {
        self.faces.iter().map(|face| face.color.clone()).collect()
    }

    pub fn vertices(&self) -> impl Iterator<Item = (MeshVertexId, &MeshVertex)> {
        self.vertices
            .iter()
            .enumerate()
            .map(|(i, v)| (MeshVertexId(i), v))
    }

    pub fn half_edges(&self) -> impl Iterator<Item = (HalfEdgeId, &HalfEdge)> {
        self.half_edges
            .iter()
            .enumerate()
            .map(|(i, h)| (HalfEdgeId(i), h))
    }

    pub fn edges(&self) -> impl Iterator<Item = (MeshEdgeId, &MeshEdge)> {
        self.edges
            .iter()
            .enumerate()
            .map(|(i, e)| (MeshEdgeId(i), e))
    }

    pub fn faces(&self) -> impl Iterator<Item = (MeshFaceId, &MeshFace)> {
        self.faces
            .iter()
            .enumerate()
            .map(|(i, f)| (MeshFaceId(i), f))
    }

    pub fn edge_endpoints(&self, edge: MeshEdgeId) -> Option<(MeshVertexId, MeshVertexId)> {
        let h = self.edges.get(edge.0)?.half_edge;
        let he = self.half_edges.get(h.0)?;
        let next = self.half_edges.get(he.next.0)?;
        Some((he.origin, next.origin))
    }

    pub fn feature_edges(&self) -> Vec<MeshEdgeId> {
        self.edges
            .iter()
            .enumerate()
            .filter(|(_, e)| e.feature)
            .map(|(i, _)| MeshEdgeId(i))
            .collect()
    }

    pub fn feature_edge_pairs(&self) -> Vec<[u32; 2]> {
        self.feature_edges()
            .into_iter()
            .filter_map(|e| {
                self.edge_endpoints(e)
                    .map(|(a, b)| [a.0 as u32, b.0 as u32])
            })
            .collect()
    }

    pub fn set_edge_feature(&mut self, edge: MeshEdgeId, feature: bool) {
        self.edges[edge.0].feature = feature;
    }

    pub fn set_edge_locked(&mut self, edge: MeshEdgeId, locked: bool) {
        self.edges[edge.0].locked = locked;
    }

    /// Build a DCEL from an indexed triangle soup. The input is consumed only
    /// for construction; it is not retained.
    pub fn from_indexed(vertices: &[Point3], triangles: &[[u32; 3]]) -> Result<Self> {
        let mut builder = MeshBuilder::new();
        for &position in vertices {
            builder.add_vertex(position, None);
        }
        for &tri in triangles {
            builder.add_triangle(tri, None, None)?;
        }
        let mesh = builder.finish();
        mesh.validate()?;
        Ok(mesh)
    }

    /// Produce the output-only indexed triangle representation.
    pub fn to_indexed(&self) -> IndexedMesh {
        let mut triangles = Vec::with_capacity(self.faces.len());
        let mut corner_normals = Vec::with_capacity(self.faces.len() * 3);
        let mut all_corner_normals = true;
        for (face_id, face) in self.faces.iter().enumerate() {
            let mut h = face.half_edge;
            let mut tri = [0u32; 3];
            for k in 0..3 {
                let he = &self.half_edges[h.0];
                debug_assert_eq!(he.face, Some(MeshFaceId(face_id)));
                tri[k] = he.origin.0 as u32;
                if let Some(normal) = he.normal {
                    corner_normals.push(normal);
                } else {
                    all_corner_normals = false;
                }
                h = he.next;
            }
            debug_assert_eq!(h, face.half_edge);
            triangles.push(tri);
        }
        let corner_normals = if all_corner_normals && !corner_normals.is_empty() {
            Some(corner_normals)
        } else {
            None
        };
        IndexedMesh {
            vertices: self.vertices.iter().map(|v| v.position).collect(),
            triangles,
            normals: None,
            corner_normals,
            uvs: None,
        }
    }

    pub(crate) fn triangle_positions(&self, face_id: MeshFaceId) -> [Point3; 3] {
        let face = &self.faces[face_id.0];
        let h0 = face.half_edge;
        let h1 = self.half_edges[h0.0].next;
        let h2 = self.half_edges[h1.0].next;
        [
            self.vertices[self.half_edges[h0.0].origin.0].position,
            self.vertices[self.half_edges[h1.0].origin.0].position,
            self.vertices[self.half_edges[h2.0].origin.0].position,
        ]
    }

    pub fn signed_volume(&self) -> f64 {
        let mut volume = 0.0;
        for (face_id, _) in self.faces() {
            let [a, b, c] = self.triangle_positions(face_id);
            volume += a.dot(b.cross(c));
        }
        volume / 6.0
    }

    pub fn volume(&self) -> f64 {
        self.signed_volume().abs()
    }

    pub fn bbox(&self) -> Aabb {
        Aabb::from_points(&self.vertices.iter().map(|v| v.position).collect::<Vec<_>>())
    }

    /// One normal per triangle face, in face order. Degenerate faces produce
    /// the zero vector; validated meshes contain no such faces.
    pub fn face_normals(&self) -> Vec<Point3> {
        self.faces()
            .map(|(face, _)| {
                let [a, b, c] = self.triangle_positions(face);
                (b - a).cross(c - a).normalize().unwrap_or(Point3::ZERO)
            })
            .collect()
    }

    /// Set the normal stored on each half-edge (face corner) of `face`.
    ///
    /// Corner normals are per face-vertex, not per shared geometric vertex: a
    /// vertex used by several faces can carry a different normal in each one.
    pub fn set_face_corner_normals(
        &mut self,
        face: MeshFaceId,
        normals: [Point3; 3],
    ) -> Result<()> {
        let half_edges = self.face_half_edges(face)?;
        for (half_edge, normal) in half_edges.into_iter().zip(normals) {
            self.half_edges[half_edge.0].normal = Some(normal);
        }
        Ok(())
    }

    /// Corner normals for one face, in half-edge/winding order.
    pub fn face_corner_normals(&self, face: MeshFaceId) -> Result<[Option<Point3>; 3]> {
        let half_edges = self.face_half_edges(face)?;
        Ok(half_edges.map(|half_edge| self.half_edges[half_edge.0].normal))
    }
    /// Set all three corner normals of `face` to its geometric facet normal.
    ///
    /// This is exact for planar triangles and a safe flat fallback after a
    /// topology operation that invalidates per-corner normals.
    pub fn set_face_flat_normals(&mut self, face: MeshFaceId) -> Result<()> {
        let [a, b, c] = self.triangle_positions(face);
        let normal = (b - a).cross(c - a).normalize().unwrap_or(Point3::ZERO);
        self.set_face_corner_normals(face, [normal; 3])
    }

    /// Corner normals for every face, three per face in triangle order. `None`
    /// means the corner normal has not been populated.
    pub fn corner_normals(&self) -> Vec<Option<Point3>> {
        let mut out = Vec::with_capacity(self.faces.len() * 3);
        for face in &self.faces {
            let mut half_edge = face.half_edge;
            for _ in 0..3 {
                let he = &self.half_edges[half_edge.0];
                out.push(he.normal);
                half_edge = he.next;
            }
        }
        out
    }

    fn face_half_edges(&self, face: MeshFaceId) -> Result<[HalfEdgeId; 3]> {
        let Some(f) = self.faces.get(face.0) else {
            return topology(format!("mesh face {face:?} does not exist"));
        };
        let h0 = f.half_edge;
        let Some(he0) = self.half_edges.get(h0.0) else {
            return topology(format!("mesh face {face:?} has a missing half-edge"));
        };
        let h1 = he0.next;
        let Some(he1) = self.half_edges.get(h1.0) else {
            return topology(format!("mesh face {face:?} has a missing half-edge"));
        };
        let h2 = he1.next;
        let Some(he2) = self.half_edges.get(h2.0) else {
            return topology(format!("mesh face {face:?} has a missing half-edge"));
        };
        if he2.next != h0 {
            return topology(format!("mesh face {face:?} is not a triangle"));
        }
        Ok([h0, h1, h2])
    }

    pub fn set_face_uvs(&mut self, face: MeshFaceId, uvs: [Option<Point2>; 3]) -> Result<()> {
        let hs = self.face_half_edges(face)?;
        for (h, uv) in hs.into_iter().zip(uvs) {
            self.half_edges[h.0].uv = uv;
        }
        Ok(())
    }

    pub fn face_uvs(&self, face: MeshFaceId) -> Result<[Option<Point2>; 3]> {
        let hs = self.face_half_edges(face)?;
        Ok(hs.map(|h| self.half_edges[h.0].uv))
    }

    /// Find the edge between two vertices by walking the fan around `a`.
    ///
    /// Legalization calls this before every flip to reject a replacement
    /// diagonal that already exists, so it must not scan the whole edge table.
    /// The fan is walked in both directions because an open mesh may start the
    /// walk on a boundary half-edge.
    fn find_edge_between(&self, a: MeshVertexId, b: MeshVertexId) -> Option<MeshEdgeId> {
        let start = self.vertices.get(a.0)?.outgoing?;
        let max_steps = self.half_edges.len() + 1;

        let mut h = start;
        for _ in 0..max_steps {
            let he = &self.half_edges[h.0];
            if he.origin != a {
                break;
            }
            if self.half_edges[he.next.0].origin == b {
                return Some(he.edge);
            }
            // `he.prev` points into `a`; its twin is the next outgoing
            // half-edge on this side of the fan.
            let Some(twin) = self.half_edges[he.prev.0].twin else {
                break;
            };
            h = twin;
            if h == start {
                return None;
            }
        }

        // The first direction hit a boundary; walk the other way from start.
        let mut h = start;
        for _ in 0..max_steps {
            let he = &self.half_edges[h.0];
            if he.origin != a {
                break;
            }
            if self.half_edges[he.next.0].origin == b {
                return Some(he.edge);
            }
            let Some(twin) = he.twin else {
                break;
            };
            let next = self.half_edges[twin.0].next;
            if self.half_edges[next.0].origin != a {
                break;
            }
            h = next;
            if h == start {
                break;
            }
        }
        None
    }

    fn refresh_outgoing(&mut self) {
        for vertex in &mut self.vertices {
            vertex.outgoing = None;
        }
        for (i, half_edge) in self.half_edges.iter().enumerate() {
            let vertex = &mut self.vertices[half_edge.origin.0];
            if vertex.outgoing.is_none() {
                vertex.outgoing = Some(HalfEdgeId(i));
            }
        }
    }

    /// Split one triangle into three by inserting a vertex at `position`.
    /// Boundary edges and their feature/locked state are preserved; the three
    /// new interior edges are unfeatured.
    pub fn split_face(
        &mut self,
        face: MeshFaceId,
        position: Point3,
        uv: Option<Point2>,
    ) -> Result<FaceSplit> {
        let [h0, h1, h2] = self.face_half_edges(face)?;
        let a = self.half_edges[h0.0].origin;
        let b = self.half_edges[h1.0].origin;
        let c = self.half_edges[h2.0].origin;
        let uv_a = self.half_edges[h0.0].uv;
        let uv_b = self.half_edges[h1.0].uv;
        let uv_c = self.half_edges[h2.0].uv;
        let source = self.faces[face.0].source;
        let normal = self.faces[face.0].normal;
        let color = self.faces[face.0].color.clone();

        let m = MeshVertexId(self.vertices.len());
        self.vertices.push(MeshVertex {
            position,
            outgoing: None,
            source: None,
        });

        let base = self.half_edges.len();
        let h_bm = HalfEdgeId(base);
        let h_ma = HalfEdgeId(base + 1);
        let h_cm = HalfEdgeId(base + 2);
        let h_mb = HalfEdgeId(base + 3);
        let h_am = HalfEdgeId(base + 4);
        let h_mc = HalfEdgeId(base + 5);

        let e_ma = MeshEdgeId(self.edges.len());
        let e_mb = MeshEdgeId(self.edges.len() + 1);
        let e_mc = MeshEdgeId(self.edges.len() + 2);
        for (half_edge, _) in [(h_ma, e_ma), (h_mb, e_mb), (h_mc, e_mc)] {
            self.edges.push(MeshEdge {
                half_edge,
                feature: false,
                locked: false,
                source: None,
            });
        }

        let f1 = MeshFaceId(self.faces.len());
        let f2 = MeshFaceId(self.faces.len() + 1);
        self.faces.push(MeshFace {
            half_edge: h1,
            source,
            normal,
            color: color.clone(),
        });
        self.faces.push(MeshFace {
            half_edge: h2,
            source,
            normal,
            color,
        });

        self.half_edges.push(HalfEdge {
            origin: b,
            twin: Some(h_mb),
            next: h_ma,
            prev: h0,
            face: Some(face),
            edge: e_mb,
            uv: uv_b,
            normal: None,
        });
        self.half_edges.push(HalfEdge {
            origin: m,
            twin: Some(h_am),
            next: h0,
            prev: h_bm,
            face: Some(face),
            edge: e_ma,
            uv,
            normal: None,
        });
        self.half_edges.push(HalfEdge {
            origin: c,
            twin: Some(h_mc),
            next: h_mb,
            prev: h1,
            face: Some(f1),
            edge: e_mc,
            uv: uv_c,
            normal: None,
        });
        self.half_edges.push(HalfEdge {
            origin: m,
            twin: Some(h_bm),
            next: h1,
            prev: h_cm,
            face: Some(f1),
            edge: e_mb,
            uv,
            normal: None,
        });
        self.half_edges.push(HalfEdge {
            origin: a,
            twin: Some(h_ma),
            next: h_mc,
            prev: h2,
            face: Some(f2),
            edge: e_ma,
            uv: uv_a,
            normal: None,
        });
        self.half_edges.push(HalfEdge {
            origin: m,
            twin: Some(h_cm),
            next: h2,
            prev: h_am,
            face: Some(f2),
            edge: e_mc,
            uv,
            normal: None,
        });

        self.half_edges[h0.0].next = h_bm;
        self.half_edges[h0.0].prev = h_ma;
        self.half_edges[h1.0].next = h_cm;
        self.half_edges[h1.0].prev = h_mb;
        self.half_edges[h1.0].face = Some(f1);
        self.half_edges[h2.0].next = h_am;
        self.half_edges[h2.0].prev = h_mc;
        self.half_edges[h2.0].face = Some(f2);

        self.vertices[m.0].outgoing = Some(h_ma);
        Ok(FaceSplit {
            vertex: m,
            faces: [face, f1, f2],
        })
    }

    /// Split an edge and both incident triangles at `position`. New sub-edges
    /// of a source b-rep edge inherit feature/locked/source; new interior
    /// diagonals are unfeatured.
    pub fn split_edge(
        &mut self,
        edge: MeshEdgeId,
        position: Point3,
        uv: [Option<Point2>; 2],
    ) -> Result<MeshVertexId> {
        let Some(edge_data) = self.edges.get(edge.0).copied() else {
            return topology(format!("mesh edge {edge:?} does not exist"));
        };
        let h0 = edge_data.half_edge;
        let h0_next = self.half_edges[h0.0].next;
        let h0_prev = self.half_edges[h0.0].prev;
        let a = self.half_edges[h0.0].origin;
        let b = self.half_edges[h0_next.0].origin;
        if a == b {
            return topology("cannot split a degenerate mesh edge");
        }
        let c = self.half_edges[h0_prev.0].origin;
        let face0 = self.half_edges[h0.0]
            .face
            .ok_or_else(|| crate::error::JefScadError::Topology("split edge has no face".into()))?;
        let uv_c = self.half_edges[h0_prev.0].uv;
        let h1 = self.half_edges[h0.0].twin;
        let (d, face1, uv_d, h1_next, h1_prev) = if let Some(h1) = h1 {
            let h1_next = self.half_edges[h1.0].next;
            let h1_prev = self.half_edges[h1.0].prev;
            let face1 = self.half_edges[h1.0].face;
            let d = self.half_edges[h1_prev.0].origin;
            let uv_d = self.half_edges[h1_prev.0].uv;
            (Some(d), face1, uv_d, Some(h1_next), Some(h1_prev))
        } else {
            (None, None, None, None, None)
        };

        let m = MeshVertexId(self.vertices.len());
        self.vertices.push(MeshVertex {
            position,
            outgoing: None,
            source: None,
        });

        let base = self.half_edges.len();
        let h_mb = HalfEdgeId(base);
        let h_mc = HalfEdgeId(base + 1);
        let h_cm = HalfEdgeId(base + 2);
        let h_ma = h1.map(|_| HalfEdgeId(base + 3));
        let h_md = h1.map(|_| HalfEdgeId(base + 4));
        let h_dm = h1.map(|_| HalfEdgeId(base + 5));

        let e_mb = MeshEdgeId(self.edges.len());
        let e_mc = MeshEdgeId(self.edges.len() + 1);
        let e_md = h1.map(|_| MeshEdgeId(self.edges.len() + 2));
        self.edges.push(MeshEdge {
            half_edge: h1.unwrap_or(h_mb),
            feature: edge_data.feature,
            locked: edge_data.locked,
            source: edge_data.source,
        });
        self.edges.push(MeshEdge {
            half_edge: h_mc,
            feature: false,
            locked: false,
            source: None,
        });
        if let Some(e_md) = e_md {
            self.edges.push(MeshEdge {
                half_edge: h_md.unwrap(),
                feature: false,
                locked: false,
                source: None,
            });
            let _ = e_md;
        }

        let f0b = MeshFaceId(self.faces.len());
        let f1b = h1.map(|_| MeshFaceId(self.faces.len() + 1));
        let source0 = self.faces[face0.0].source;
        let normal0 = self.faces[face0.0].normal;
        let color0 = self.faces[face0.0].color.clone();
        self.faces.push(MeshFace {
            half_edge: h_mb,
            source: source0,
            normal: normal0,
            color: color0,
        });
        if let (Some(face1), Some(f1b)) = (face1, f1b) {
            let source1 = self.faces[face1.0].source;
            let normal1 = self.faces[face1.0].normal;
            let color1 = self.faces[face1.0].color.clone();
            self.faces.push(MeshFace {
                half_edge: h_ma.unwrap(),
                source: source1,
                normal: normal1,
                color: color1,
            });
            let _ = f1b;
        }

        self.half_edges.push(HalfEdge {
            origin: m,
            twin: h1,
            next: h0_next,
            prev: h_cm,
            face: Some(f0b),
            edge: e_mb,
            uv: uv[0],
            normal: None,
        });
        self.half_edges.push(HalfEdge {
            origin: m,
            twin: Some(h_cm),
            next: h0_prev,
            prev: h0,
            face: Some(face0),
            edge: e_mc,
            uv: uv[0],
            normal: None,
        });
        self.half_edges.push(HalfEdge {
            origin: c,
            twin: Some(h_mc),
            next: h_mb,
            prev: h0_next,
            face: Some(f0b),
            edge: e_mc,
            uv: uv_c,
            normal: None,
        });
        if let (Some(h1), Some(h_ma), Some(h_md), Some(h_dm), Some(face1), Some(f1b)) =
            (h1, h_ma, h_md, h_dm, face1, f1b)
        {
            self.half_edges.push(HalfEdge {
                origin: m,
                twin: Some(h0),
                next: h1_next.unwrap(),
                prev: h_dm,
                face: Some(f1b),
                edge,
                uv: uv[1],
                normal: None,
            });
            self.half_edges.push(HalfEdge {
                origin: m,
                twin: Some(h_dm),
                next: h1_prev.unwrap(),
                prev: h1,
                face: Some(face1),
                edge: e_md.unwrap(),
                uv: uv[1],
                normal: None,
            });
            self.half_edges.push(HalfEdge {
                origin: d.unwrap(),
                twin: Some(h_md),
                next: h_ma,
                prev: h1_next.unwrap(),
                face: Some(f1b),
                edge: e_md.unwrap(),
                uv: uv_d,
                normal: None,
            });
            self.half_edges[h1.0].twin = Some(h_mb);
            self.half_edges[h1.0].next = h_md;
            self.half_edges[h1.0].prev = h1_prev.unwrap();
            self.half_edges[h1.0].face = Some(face1);
            self.half_edges[h1.0].edge = e_mb;
            self.half_edges[h1_next.unwrap().0].next = h_dm;
            self.half_edges[h1_next.unwrap().0].prev = h_ma;
            self.half_edges[h1_next.unwrap().0].face = Some(f1b);
            self.half_edges[h1_prev.unwrap().0].next = h1;
            self.half_edges[h1_prev.unwrap().0].prev = h_md;
            self.half_edges[h1_prev.unwrap().0].face = Some(face1);
            self.faces[face1.0].half_edge = h1;
        }

        self.half_edges[h0.0].twin = h_ma;
        self.half_edges[h0.0].next = h_mc;
        self.half_edges[h0.0].prev = h0_prev;
        self.half_edges[h0_next.0].next = h_cm;
        self.half_edges[h0_next.0].prev = h_mb;
        self.half_edges[h0_next.0].face = Some(f0b);
        self.half_edges[h0_prev.0].next = h0;
        self.half_edges[h0_prev.0].prev = h_mc;
        self.half_edges[h0_prev.0].face = Some(face0);

        self.edges[edge.0].half_edge = h0;
        self.faces[face0.0].half_edge = h0;
        self.vertices[m.0].outgoing = Some(h_mc);
        self.refresh_outgoing();
        Ok(m)
    }

    /// Flip an interior edge if it is not locked and the replacement diagonal
    /// lies inside the uv-space quadrilateral.
    pub fn flip_edge(&mut self, edge: MeshEdgeId) -> Result<()> {
        let Some(edge_data) = self.edges.get(edge.0).copied() else {
            return topology(format!("mesh edge {edge:?} does not exist"));
        };
        if edge_data.locked || edge_data.feature || edge_data.source.is_some() {
            return topology("cannot flip a constrained mesh edge");
        }
        let h0 = edge_data.half_edge;
        let Some(h1) = self.half_edges[h0.0].twin else {
            return topology("cannot flip a boundary mesh edge");
        };
        let h0_next = self.half_edges[h0.0].next;
        let h0_prev = self.half_edges[h0.0].prev;
        let h1_next = self.half_edges[h1.0].next;
        let h1_prev = self.half_edges[h1.0].prev;
        let a = self.half_edges[h0.0].origin;
        let b = self.half_edges[h0_next.0].origin;
        let c = self.half_edges[h0_prev.0].origin;
        let d = self.half_edges[h1_prev.0].origin;
        if self.find_edge_between(c, d).is_some() {
            return topology("cannot flip edge: replacement diagonal already exists");
        }

        let (Some(uv_a), Some(uv_b), Some(uv_c), Some(uv_d)) = (
            self.half_edges[h0.0].uv,
            self.half_edges[h0_next.0].uv,
            self.half_edges[h0_prev.0].uv,
            self.half_edges[h1_prev.0].uv,
        ) else {
            return topology("cannot flip edge without face uv coordinates");
        };
        let ac = crate::predicates::orient2d(uv_c, uv_d, uv_a);
        let bc = crate::predicates::orient2d(uv_c, uv_d, uv_b);
        if ac == crate::predicates::Sign::Zero || bc == crate::predicates::Sign::Zero || ac == bc {
            return topology("cannot flip edge: replacement quad is not convex in uv");
        }

        let face0 = self.half_edges[h0.0].face.unwrap();
        let face1 = self.half_edges[h1.0].face.unwrap();
        self.half_edges[h1.0].origin = d;
        self.half_edges[h0.0].origin = c;
        self.half_edges[h0.0].next = h1_prev;
        self.half_edges[h0.0].prev = h0_next;
        self.half_edges[h0.0].face = Some(face1);
        self.half_edges[h0.0].uv = Some(uv_c);
        self.half_edges[h1.0].next = h0_prev;
        self.half_edges[h1.0].prev = h1_next;
        self.half_edges[h1.0].face = Some(face0);
        self.half_edges[h1.0].uv = Some(uv_d);
        self.half_edges[h0_next.0].next = h0;
        self.half_edges[h0_next.0].prev = h1_prev;
        self.half_edges[h0_next.0].face = Some(face1);
        self.half_edges[h0_prev.0].next = h1_next;
        self.half_edges[h0_prev.0].prev = h1;
        self.half_edges[h0_prev.0].face = Some(face0);
        self.half_edges[h1_next.0].next = h1;
        self.half_edges[h1_next.0].prev = h0_prev;
        self.half_edges[h1_next.0].face = Some(face0);
        self.half_edges[h1_prev.0].next = h0_next;
        self.half_edges[h1_prev.0].prev = h0;
        self.half_edges[h1_prev.0].face = Some(face1);
        self.faces[face0.0].half_edge = h1_next;
        self.faces[face1.0].half_edge = h1_prev;
        self.edges[edge.0].half_edge = h0;
        self.edges[edge.0].feature = false;
        self.edges[edge.0].locked = false;
        self.edges[edge.0].source = None;

        // Only h0 and h1 changed origin. Repair an outgoing pointer if it named
        // one of them; every other vertex pointer is still valid.
        if self.vertices[a.0].outgoing == Some(h0) {
            self.vertices[a.0].outgoing = Some(h1_next);
        }
        if self.vertices[b.0].outgoing == Some(h1) {
            self.vertices[b.0].outgoing = Some(h0_next);
        }
        Ok(())
    }

    /// True when every edge has two incident half-edges. This is a cheap DCEL
    /// check used for viewer backface-culling decisions.
    pub fn is_closed(&self) -> bool {
        !self.edges.is_empty()
            && self
                .edges
                .iter()
                .all(|edge| self.half_edges[edge.half_edge.0].twin.is_some())
    }

    /// Independent watertightness oracle: rebuild edge incidence from the
    /// output triangle list rather than trusting the DCEL.
    pub fn is_watertight(&self) -> bool {
        let indexed = self.to_indexed();
        let mut counts: HashMap<(u32, u32), usize> = HashMap::new();
        for t in &indexed.triangles {
            for i in 0..3 {
                let a = t[i];
                let b = t[(i + 1) % 3];
                if a == b {
                    return false;
                }
                let key = if a < b { (a, b) } else { (b, a) };
                *counts.entry(key).or_insert(0) += 1;
            }
        }
        !counts.is_empty() && counts.values().all(|&count| count == 2)
    }

    /// Watertight plus consistent orientation, using the same independent
    /// triangle-list oracle.
    pub fn is_manifold(&self) -> bool {
        let indexed = self.to_indexed();
        let mut dirs: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &indexed.triangles {
            for i in 0..3 {
                let a = t[i];
                let b = t[(i + 1) % 3];
                if a == b {
                    return false;
                }
                let key = if a < b { (a, b) } else { (b, a) };
                let delta = if a < b { 1 } else { -1 };
                *dirs.entry(key).or_insert(0) += delta;
            }
        }
        !dirs.is_empty() && dirs.values().all(|&d| d == 0)
    }

    /// Structural DCEL validation. Open meshes are structurally valid; use
    /// `validate_closed` when a watertight solid mesh is required.
    pub fn validate(&self) -> Result<()> {
        if self.vertices.is_empty() || self.faces.is_empty() {
            return topology("mesh is empty");
        }

        for (i, vertex) in self.vertices.iter().enumerate() {
            let Some(outgoing) = vertex.outgoing else {
                return topology(format!("mesh vertex {i} is isolated"));
            };
            let Some(h) = self.half_edges.get(outgoing.0) else {
                return topology(format!("mesh vertex {i} has an invalid outgoing half-edge"));
            };
            if h.origin != MeshVertexId(i) {
                return topology(format!(
                    "mesh vertex {i} outgoing half-edge has the wrong origin"
                ));
            }
        }

        for (i, he) in self.half_edges.iter().enumerate() {
            let Some(next) = self.half_edges.get(he.next.0) else {
                return topology(format!("mesh half-edge {i} has an invalid next"));
            };
            let Some(prev) = self.half_edges.get(he.prev.0) else {
                return topology(format!("mesh half-edge {i} has an invalid prev"));
            };
            if next.prev != HalfEdgeId(i) || prev.next != HalfEdgeId(i) {
                return topology(format!("mesh half-edge {i} has inconsistent next/prev"));
            }
            if he.edge.0 >= self.edges.len() {
                return topology(format!("mesh half-edge {i} references a missing edge"));
            }
            if let Some(face) = he.face
                && face.0 >= self.faces.len()
            {
                return topology(format!("mesh half-edge {i} references a missing face"));
            }
            if let Some(twin) = he.twin {
                let Some(t) = self.half_edges.get(twin.0) else {
                    return topology(format!("mesh half-edge {i} has an invalid twin"));
                };
                if t.twin != Some(HalfEdgeId(i)) {
                    return topology(format!("mesh half-edge {i} has a non-involutive twin"));
                }
            }
        }

        for (face_index, face) in self.faces.iter().enumerate() {
            let start = face.half_edge;
            let mut h = start;
            for k in 0..3 {
                let Some(he) = self.half_edges.get(h.0) else {
                    return topology(format!(
                        "mesh face {face_index} references a missing half-edge"
                    ));
                };
                if he.face != Some(MeshFaceId(face_index)) {
                    return topology(format!("mesh face {face_index} has a foreign half-edge"));
                }
                if k == 2 {
                    if he.next != start {
                        return topology(format!("mesh face {face_index} is not a triangle"));
                    }
                } else {
                    h = he.next;
                }
            }
            let [a, b, c] = self.triangle_positions(MeshFaceId(face_index));
            // Relative to the triangle's own size, and only for genuinely zero
            // area (duplicate or exactly collinear vertices). The old absolute
            // 1e-14 over-flagged tiny models and never fired on large ones;
            // nearly-collinear slivers (relative area ~1e-16) are a mesher
            // quality matter, not a topology error.
            let longest = (b - a).length().max((c - a).length()).max((c - b).length());
            if (b - a).cross(c - a).length() <= 1e-18 * longest * longest {
                return topology(format!(
                    "mesh face {face_index} has zero area (corners {}, {}, {})",
                    crate::brep::fmt_pt(a),
                    crate::brep::fmt_pt(b),
                    crate::brep::fmt_pt(c)
                ));
            }
        }

        let mut uses: Vec<Vec<HalfEdgeId>> = vec![Vec::new(); self.edges.len()];
        for (i, he) in self.half_edges.iter().enumerate() {
            uses[he.edge.0].push(HalfEdgeId(i));
        }
        for (edge_index, edge) in self.edges.iter().enumerate() {
            let edge_id = MeshEdgeId(edge_index);
            if edge.half_edge.0 >= self.half_edges.len()
                || self.half_edges[edge.half_edge.0].edge != edge_id
            {
                return topology(format!(
                    "mesh edge {edge_index} has an invalid canonical half-edge"
                ));
            }
            let hs = &uses[edge_index];
            if hs.is_empty() || hs.len() > 2 {
                return topology(format!(
                    "mesh edge {edge_index} has {} incident half-edges",
                    hs.len()
                ));
            }
            if hs.len() == 1 {
                if self.half_edges[hs[0].0].twin.is_some() {
                    return topology(format!(
                        "mesh edge {edge_index} has one half-edge but a twin"
                    ));
                }
            } else {
                let h0 = hs[0];
                let h1 = hs[1];
                if self.half_edges[h0.0].twin != Some(h1) || self.half_edges[h1.0].twin != Some(h0)
                {
                    return topology(format!("mesh edge {edge_index} has unpaired half-edges"));
                }
                let o0 = self.half_edges[h0.0].origin;
                let o1 = self.half_edges[h1.0].origin;
                let d0 = self.half_edges[self.half_edges[h0.0].next.0].origin;
                let d1 = self.half_edges[self.half_edges[h1.0].next.0].origin;
                if o0 != d1 || o1 != d0 {
                    return topology(format!(
                        "mesh edge {edge_index} has half-edges in the same direction"
                    ));
                }
            }
        }

        Ok(())
    }

    pub fn validate_closed(&self) -> Result<()> {
        self.validate()?;
        for (edge_index, edge) in self.edges.iter().enumerate() {
            let h = edge.half_edge;
            if self.half_edges[h.0].twin.is_none() {
                let o = self.vertices[self.half_edges[h.0].origin.0].position;
                let d =
                    self.vertices[self.half_edges[self.half_edges[h.0].next.0].origin.0].position;
                return topology(format!(
                    "mesh edge {edge_index} is on an open boundary ({:.6e}, {:.6e}, {:.6e}) -> ({:.6e}, {:.6e}, {:.6e})",
                    o.x, o.y, o.z, d.x, d.y, d.z
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube() -> (Vec<Point3>, Vec<[u32; 3]>) {
        let vertices = vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(1.0, 1.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
            Point3::new(0.0, 0.0, 1.0),
            Point3::new(1.0, 0.0, 1.0),
            Point3::new(1.0, 1.0, 1.0),
            Point3::new(0.0, 1.0, 1.0),
        ];
        let triangles = vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [3, 7, 6],
            [3, 6, 2],
            [0, 4, 7],
            [0, 7, 3],
            [1, 2, 6],
            [1, 6, 5],
        ];
        (vertices, triangles)
    }

    #[test]
    fn indexed_cube_round_trips_through_dcel() {
        let (vertices, triangles) = cube();
        let mesh = Mesh::from_indexed(&vertices, &triangles).unwrap();
        assert_eq!(mesh.vertex_count(), 8);
        assert_eq!(mesh.face_count(), 12);
        assert_eq!(mesh.half_edge_count(), 36);
        assert_eq!(mesh.edge_count(), 18);
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!((mesh.volume() - 1.0).abs() < 1e-12);
        let bbox = mesh.bbox();
        assert_eq!(bbox.min, Point3::new(0.0, 0.0, 0.0));
        assert_eq!(bbox.max, Point3::new(1.0, 1.0, 1.0));

        let indexed = mesh.to_indexed();
        assert_eq!(indexed.vertices, vertices);
        assert_eq!(indexed.triangles.len(), 12);
        assert!(indexed.corner_normals.is_none());
        let again = Mesh::from_indexed(&indexed.vertices, &indexed.triangles).unwrap();
        assert_eq!(again.face_count(), mesh.face_count());
        assert!((again.volume() - mesh.volume()).abs() < 1e-12);
    }

    #[test]
    fn open_mesh_is_structurally_valid_but_not_watertight() {
        let vertices = vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
        ];
        let triangles = vec![[0, 1, 2]];
        let mesh = Mesh::from_indexed(&vertices, &triangles).unwrap();
        assert!(mesh.validate().is_ok());
        assert!(!mesh.validate_closed().is_ok());
        assert!(!mesh.is_watertight());
        assert!(!mesh.is_manifold());
    }

    #[test]
    fn rejects_non_manifold_edge() {
        let vertices = vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
            Point3::new(0.0, -1.0, 0.0),
            Point3::new(0.0, 0.0, 1.0),
        ];
        let triangles = vec![[0, 1, 2], [1, 0, 3], [0, 1, 4]];
        assert!(Mesh::from_indexed(&vertices, &triangles).is_err());
    }

    #[test]
    fn rejects_same_direction_duplicate_edge() {
        let vertices = vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
            Point3::new(0.0, -1.0, 0.0),
        ];
        let triangles = vec![[0, 1, 2], [0, 1, 3]];
        assert!(Mesh::from_indexed(&vertices, &triangles).is_err());
    }

    #[test]
    fn feature_edge_query_and_endpoints() {
        let (vertices, triangles) = cube();
        let mut mesh = Mesh::from_indexed(&vertices, &triangles).unwrap();
        let edge = MeshEdgeId(0);
        let (a, b) = mesh.edge_endpoints(edge).unwrap();
        assert_ne!(a, b);
        mesh.set_edge_feature(edge, true);
        assert_eq!(mesh.feature_edges(), vec![edge]);
        assert_eq!(mesh.feature_edge_pairs(), vec![[a.0 as u32, b.0 as u32]]);
        mesh.set_edge_locked(edge, true);
        assert!(mesh.edge(edge).locked);
    }

    #[test]
    fn split_face_preserves_closed_mesh() {
        let (vertices, triangles) = cube();
        let mut mesh = Mesh::from_indexed(&vertices, &triangles).unwrap();
        mesh.set_edge_feature(MeshEdgeId(0), true);
        let face = MeshFaceId(0);
        let [a, b, c] = mesh.triangle_positions(face);
        let position = (a + b + c) * (1.0 / 3.0);
        let split = mesh
            .split_face(face, position, Some(Point2::new(0.5, 0.5)))
            .unwrap();
        assert_eq!(split.vertex, MeshVertexId(8));
        assert_eq!(mesh.vertex_count(), 9);
        assert_eq!(mesh.face_count(), 14);
        assert_eq!(mesh.edge_count(), 21);
        assert_eq!(mesh.feature_edges().len(), 1);
        assert!(mesh.validate_closed().is_ok());
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!((mesh.volume() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn split_face_copies_color_metadata() {
        let (vertices, triangles) = cube();
        let mut mesh = Mesh::from_indexed(&vertices, &triangles).unwrap();
        let color = Color::from_hex("#ff8800").unwrap();
        mesh.faces[0].color = Some(color.clone());
        let face = MeshFaceId(0);
        let [a, b, c] = mesh.triangle_positions(face);
        let position = (a + b + c) * (1.0 / 3.0);
        let split = mesh
            .split_face(face, position, Some(Point2::new(0.5, 0.5)))
            .unwrap();
        for face in split.faces {
            assert_eq!(mesh.face(face).color.as_ref(), Some(&color));
        }
    }

    #[test]
    fn split_feature_edge_inherits_feature_class() {
        let (vertices, triangles) = cube();
        let mut mesh = Mesh::from_indexed(&vertices, &triangles).unwrap();
        let edge = MeshEdgeId(0);
        mesh.set_edge_feature(edge, true);
        mesh.set_edge_locked(edge, true);
        let (a, b) = mesh.edge_endpoints(edge).unwrap();
        let position = (mesh.vertex(a).position + mesh.vertex(b).position) * 0.5;
        mesh.split_edge(
            edge,
            position,
            [Some(Point2::new(0.0, 0.0)), Some(Point2::new(0.5, 0.0))],
        )
        .unwrap();
        assert_eq!(mesh.vertex_count(), 9);
        assert_eq!(mesh.face_count(), 14);
        assert_eq!(mesh.edge_count(), 21);
        assert_eq!(mesh.feature_edges().len(), 2);
        mesh.validate_closed().unwrap();
        assert!(mesh.is_watertight());
        assert!(mesh.is_manifold());
        assert!((mesh.volume() - 1.0).abs() < 1e-12);
    }

    fn square_patch() -> Mesh {
        let vertices = vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(1.0, 1.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
        ];
        let triangles = vec![[0, 1, 2], [0, 2, 3]];
        let mut mesh = Mesh::from_indexed(&vertices, &triangles).unwrap();
        mesh.set_face_uvs(
            MeshFaceId(0),
            [
                Some(Point2::new(0.0, 0.0)),
                Some(Point2::new(1.0, 0.0)),
                Some(Point2::new(1.0, 1.0)),
            ],
        )
        .unwrap();
        mesh.set_face_uvs(
            MeshFaceId(1),
            [
                Some(Point2::new(0.0, 0.0)),
                Some(Point2::new(1.0, 1.0)),
                Some(Point2::new(0.0, 1.0)),
            ],
        )
        .unwrap();
        mesh
    }

    #[test]
    fn flip_replaces_an_interior_diagonal() {
        let mut mesh = square_patch();
        let diagonal = mesh
            .find_edge_between(MeshVertexId(0), MeshVertexId(2))
            .unwrap();
        mesh.flip_edge(diagonal).unwrap();
        assert!(
            mesh.find_edge_between(MeshVertexId(0), MeshVertexId(2))
                .is_none()
        );
        assert!(
            mesh.find_edge_between(MeshVertexId(1), MeshVertexId(3))
                .is_some()
        );
        assert_eq!(mesh.face_count(), 2);
        assert_eq!(mesh.edge_count(), 5);
        mesh.validate().unwrap();
    }

    #[test]
    fn flip_rejects_locked_edge() {
        let mut mesh = square_patch();
        let diagonal = mesh
            .find_edge_between(MeshVertexId(0), MeshVertexId(2))
            .unwrap();
        mesh.set_edge_locked(diagonal, true);
        assert!(mesh.flip_edge(diagonal).is_err());
    }

    #[test]
    fn flip_rejects_non_convex_quad() {
        let vertices = vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(2.0, 0.0, 0.0),
            Point3::new(1.0, 0.5, 0.0),
            Point3::new(0.0, 2.0, 0.0),
        ];
        let triangles = vec![[0, 1, 2], [0, 2, 3]];
        let mut mesh = Mesh::from_indexed(&vertices, &triangles).unwrap();
        mesh.set_face_uvs(
            MeshFaceId(0),
            [
                Some(Point2::new(0.0, 0.0)),
                Some(Point2::new(2.0, 0.0)),
                Some(Point2::new(1.0, 0.5)),
            ],
        )
        .unwrap();
        mesh.set_face_uvs(
            MeshFaceId(1),
            [
                Some(Point2::new(0.0, 0.0)),
                Some(Point2::new(1.0, 0.5)),
                Some(Point2::new(0.0, 2.0)),
            ],
        )
        .unwrap();
        let diagonal = mesh
            .find_edge_between(MeshVertexId(0), MeshVertexId(2))
            .unwrap();
        assert!(mesh.flip_edge(diagonal).is_err());
    }
}
