//! Internal half-edge triangle mesh.
//!
//! The persistent mesh is a DCEL. Indexed triangle lists are produced only at
//! output boundaries (`to_indexed`) and consumed only when importing a mesh
//! (`from_indexed`).

use std::collections::HashMap;

use crate::brep::{
    EdgeClass, EdgeId as BrepEdgeId, FaceId as BrepFaceId, VertexId as BrepVertexId,
};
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

#[derive(Clone, Debug, PartialEq)]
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
    pub uvs: Option<Vec<[f64; 2]>>,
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
        });

        for k in 0..3 {
            let a = idx[k];
            let b = idx[(k + 1) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            if let Some(&existing) = self.edge_map.get(&key) {
                let (existing_twin, existing_origin, existing_edge) = {
                    let h = &self.mesh.half_edges[existing.0];
                    (h.twin, h.origin, h.edge)
                };
                if existing_twin.is_some() {
                    return topology(format!(
                        "mesh edge ({a}, {b}) has more than two incident faces"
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
            builder.add_triangle(tri, None)?;
        }
        let mesh = builder.finish();
        mesh.validate()?;
        Ok(mesh)
    }

    /// Produce the output-only indexed triangle representation.
    pub fn to_indexed(&self) -> IndexedMesh {
        let mut triangles = Vec::with_capacity(self.faces.len());
        for (face_id, face) in self.faces.iter().enumerate() {
            let mut h = face.half_edge;
            let mut tri = [0u32; 3];
            for k in 0..3 {
                let he = &self.half_edges[h.0];
                debug_assert_eq!(he.face, Some(MeshFaceId(face_id)));
                tri[k] = he.origin.0 as u32;
                h = he.next;
            }
            debug_assert_eq!(h, face.half_edge);
            triangles.push(tri);
        }
        IndexedMesh {
            vertices: self.vertices.iter().map(|v| v.position).collect(),
            triangles,
            normals: None,
            uvs: None,
        }
    }

    fn triangle_positions(&self, face_id: MeshFaceId) -> [Point3; 3] {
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
            if (b - a).cross(c - a).length() <= 1e-14 {
                return topology(format!("mesh face {face_index} has zero area"));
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
                return topology(format!("mesh edge {edge_index} is on an open boundary"));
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
}
