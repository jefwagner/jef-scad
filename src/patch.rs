//! Patch identity for coplanar groups (`spec/boolean-ops.md` §7.4).
//!
//! Two operands built independently rarely agree on which vertex or edge a
//! shared patch boundary belongs to. This module decides that once, up front,
//! in a table:
//!
//! 1. one vertex per 3D point (interned by position),
//! 2. one edge per unordered vertex pair,
//! 3. splits planned from the crossings we already know,
//! 4. provenance (edge + parameter range) recorded, never a pcurve.
//!
//! Nothing here repairs identity afterwards, and nothing needs to change when
//! curved coincident surfaces arrive: vertices are keyed on 3D points, edges on
//! vertex pairs, and the surface map only supplies `uv` at emission time.

use std::collections::HashMap;

use crate::brep::{CoEdge, Context, EdgeClass, EdgeId, LoopId, Orientation, SurfaceId, VertexId};
use crate::error::Result;
use crate::geom::{Curve3, Plane, Surface};
use crate::linalg::{Point2, Point3};

/// A surface plus what is needed to map 3D points to `uv` and back.
/// `u_period` is `None` for a plane; curved surfaces will carry their period.
#[derive(Clone, Copy, Debug)]
pub struct SurfaceMap {
    pub surface: SurfaceId,
    pub u_period: Option<f64>,
}

impl SurfaceMap {
    pub fn new(surface: SurfaceId, u_period: Option<f64>) -> Self {
        Self { surface, u_period }
    }

    fn plane(&self, ctx: &Context) -> Option<Plane> {
        match ctx.surface(self.surface) {
            Surface::Plane(p) => Some(*p),
            _ => None,
        }
    }

    pub fn to_uv(&self, ctx: &Context, p: Point3) -> Option<Point2> {
        let pl = self.plane(ctx)?;
        Some(Point2::new(
            (p - pl.p0).dot(pl.u_dir),
            (p - pl.p0).dot(pl.v_dir),
        ))
    }

    pub fn from_uv(&self, ctx: &Context, uv: Point2) -> Option<Point3> {
        let pl = self.plane(ctx)?;
        Some(pl.p0 + pl.u_dir * uv.u + pl.v_dir * uv.v)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EdgeOrigin {
    /// A piece of an existing b-rep edge, over this parameter range.
    Member { edge: EdgeId, t0: f64, t1: f64 },
    /// A boundary piece the group pass has to create.
    New,
}

#[derive(Clone, Copy, Debug)]
pub struct TableEdge {
    pub a: usize,
    pub b: usize,
    pub origin: EdgeOrigin,
}

pub struct SurfaceTable {
    map: SurfaceMap,
    eps: f64,
    verts: Vec<Point3>,
    cells: HashMap<(i64, i64, i64), Vec<usize>>,
    edges: Vec<TableEdge>,
    edge_of: HashMap<(usize, usize), usize>,
}

impl SurfaceTable {
    pub fn new(map: SurfaceMap, eps: f64) -> Self {
        Self {
            map,
            eps,
            verts: Vec::new(),
            cells: HashMap::new(),
            edges: Vec::new(),
            edge_of: HashMap::new(),
        }
    }

    pub fn map(&self) -> SurfaceMap {
        self.map
    }

    pub fn eps(&self) -> f64 {
        self.eps
    }

    pub fn vertices(&self) -> &[Point3] {
        &self.verts
    }

    pub fn edges(&self) -> &[TableEdge] {
        &self.edges
    }

    pub fn edge(&self, i: usize) -> &TableEdge {
        &self.edges[i]
    }

    /// Intern a 3D point, returning its canonical vertex index. The quantised
    /// key is probed over the 26 neighbouring cells so an eps-boundary pair
    /// cannot become two vertices.
    pub fn vertex(&mut self, p: Point3) -> usize {
        let s = self.eps.max(1e-12);
        let key = (
            (p.x / s).floor() as i64,
            (p.y / s).floor() as i64,
            (p.z / s).floor() as i64,
        );
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = self.cells.get(&(key.0 + dx, key.1 + dy, key.2 + dz)) {
                        for &i in list {
                            if self.verts[i].distance(p) <= self.eps {
                                return i;
                            }
                        }
                    }
                }
            }
        }
        let idx = self.verts.len();
        self.verts.push(p);
        self.cells.entry(key).or_default().push(idx);
        idx
    }

    /// Intern the segment between two vertex indices. Keyed on the unordered
    /// pair, so `a→b` and `b→a` are one edge.
    pub fn segment(&mut self, a: usize, b: usize) -> usize {
        if a == b {
            return usize::MAX;
        }
        let key = (a.min(b), a.max(b));
        if let Some(&i) = self.edge_of.get(&key) {
            return i;
        }
        let i = self.edges.len();
        self.edges.push(TableEdge {
            a,
            b,
            origin: EdgeOrigin::New,
        });
        self.edge_of.insert(key, i);
        i
    }

    /// Register a piece of an existing b-rep edge, split at the interior
    /// vertices given. One table edge per piece, each with its exact parameter
    /// range.
    pub fn add_member_edge(
        &mut self,
        ctx: &Context,
        edge: EdgeId,
        t0: f64,
        t1: f64,
        interior: &[usize],
    ) -> Vec<usize> {
        let e = *ctx.edge(edge);
        let c3 = ctx.curve3(e.curve).clone();
        let a = self.vertex(c3.eval(t0));
        let b = self.vertex(c3.eval(t1));

        let mut inner: Vec<(f64, usize)> = Vec::new();
        for &v in interior {
            if v == a || v == b {
                continue;
            }
            let (t, d) = c3.closest_point(self.verts[v]);
            if d <= self.eps * 10.0 && t > t0 + 1e-9 && t < t1 - 1e-9 {
                inner.push((t, v));
            }
        }
        inner.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));

        let mut chain = vec![(t0, a)];
        chain.extend(inner);
        chain.push((t1, b));

        let mut out = Vec::with_capacity(chain.len() - 1);
        for w in chain.windows(2) {
            let (ta, va) = w[0];
            let (tb, vb) = w[1];
            if va == vb {
                continue;
            }
            let idx = self.segment(va, vb);
            if idx == usize::MAX {
                continue;
            }
            if matches!(self.edges[idx].origin, EdgeOrigin::New) {
                self.edges[idx].origin = EdgeOrigin::Member {
                    edge,
                    t0: ta,
                    t1: tb,
                };
            }
            out.push(idx);
        }
        out
    }

    /// Resolve the plan into arena ids: split each member edge once, create the
    /// synthetic edges, and return the maps the caller needs to build coedges.
    /// This is the only function here that mutates the context.
    pub fn commit(self, ctx: &mut Context) -> Result<Committed> {
        let mut vert: Vec<VertexId> = Vec::with_capacity(self.verts.len());
        for &p in &self.verts {
            vert.push(snap_vertex(ctx, p, self.eps));
        }

        // Group member pieces by edge so each edge is split exactly once.
        let mut by_edge: HashMap<usize, Vec<usize>> = HashMap::new();
        for (i, te) in self.edges.iter().enumerate() {
            if let EdgeOrigin::Member { edge, .. } = te.origin {
                by_edge.entry(edge.0).or_default().push(i);
            }
        }
        let mut edge_ids: Vec<Option<EdgeId>> = vec![None; self.edges.len()];
        for (eid, pieces) in by_edge {
            let edge = EdgeId(eid);
            let e = *ctx.edge(edge);
            let span = (e.t1 - e.t0).abs().max(1e-12);
            let mut ts: Vec<f64> = Vec::new();
            for &pi in &pieces {
                if let EdgeOrigin::Member { t0, t1, .. } = self.edges[pi].origin {
                    for t in [t0, t1] {
                        if t > e.t0 + 1e-9 * span && t < e.t1 - 1e-9 * span {
                            ts.push(t);
                        }
                    }
                }
            }
            let chain = split_edge(ctx, edge, &mut ts, &vert, &self.verts, self.eps)?;
            for &pi in &pieces {
                let te = self.edges[pi];
                let (va, vb) = (vert[te.a], vert[te.b]);
                let found = chain.iter().copied().find(|se| {
                    let s = ctx.edge(*se);
                    (s.v0 == va && s.v1 == vb) || (s.v0 == vb && s.v1 == va)
                });
                edge_ids[pi] = Some(match found {
                    Some(se) => se,
                    None => existing_edge(ctx, va, vb).unwrap_or_else(|| {
                        let a3 = ctx.vertex(va).point;
                        let b3 = ctx.vertex(vb).point;
                        let c3 = ctx.add_curve3(Curve3::line(a3, b3));
                        ctx.add_edge(c3, va, vb, 0.0, 1.0, e.class)
                    }),
                });
            }
        }

        // Synthetic pieces: reuse an edge the neighbouring face already has.
        for i in 0..self.edges.len() {
            if edge_ids[i].is_some() {
                continue;
            }
            let te = self.edges[i];
            let (va, vb) = (vert[te.a], vert[te.b]);
            edge_ids[i] = Some(existing_edge(ctx, va, vb).unwrap_or_else(|| {
                let a3 = ctx.vertex(va).point;
                let b3 = ctx.vertex(vb).point;
                let c3 = ctx.add_curve3(Curve3::line(a3, b3));
                // Synthetic pieces in a coplanar patch are internal splits;
                // outer feature edges are reused above when they exist.
                ctx.add_edge(c3, va, vb, 0.0, 1.0, EdgeClass::Smooth)
            }));
        }

        let mut edge = Vec::with_capacity(edge_ids.len());
        for slot in edge_ids {
            match slot {
                Some(e) => edge.push(e),
                None => {
                    return Err(crate::error::JefScadError::Topology(
                        "patch table has an unresolved edge".into(),
                    ));
                }
            }
        }
        Ok(Committed { vert, edge })
    }
}

/// Result of [`SurfaceTable::commit`].
pub struct Committed {
    pub vert: Vec<VertexId>,
    pub edge: Vec<EdgeId>,
}

// ---------------------------------------------------------------------------
// Context helpers
// ---------------------------------------------------------------------------

/// Any edge already joining these two vertices.
fn existing_edge(ctx: &Context, a: VertexId, b: VertexId) -> Option<EdgeId> {
    ctx.edges().find_map(|(id, e)| {
        let same = (e.v0 == a && e.v1 == b) || (e.v0 == b && e.v1 == a);
        if same { Some(id) } else { None }
    })
}

/// The vertex within `snap` of `p`, or a new one. Among several candidates a vertex
/// that an edge still uses wins over an orphan (a vertex an earlier boolean welded
/// away, which stays in the arena), then the nearest wins. Orphans sit within
/// rounding of the vertex they were welded to; in a rotated frame either can be the
/// nearer one, and an edge built on the orphan cannot meet its neighbours' edges.
pub(crate) fn snap_vertex(ctx: &mut Context, p: Point3, snap: f64) -> VertexId {
    let near: Vec<(VertexId, f64)> = ctx
        .vertices()
        .filter_map(|(id, v)| {
            let d = v.point.distance(p);
            (d <= snap).then_some((id, d))
        })
        .collect();
    let in_use = |id: VertexId| ctx.edges().any(|(_, e)| e.v0 == id || e.v1 == id);
    let best = match near.len() {
        0 => None,
        1 => Some(near[0].0),
        _ => near
            .iter()
            .map(|&(id, d)| (id, d, in_use(id)))
            .min_by(|a, b| {
                b.2.cmp(&a.2)
                    .then(a.1.total_cmp(&b.1))
                    .then(a.0.0.cmp(&b.0.0))
            })
            .map(|(id, _, _)| id),
    };
    match best {
        Some(id) => id,
        None => ctx.add_vertex(p),
    }
}

/// Split `edge` at `ts`, preferring the table's vertices, and return the
/// resulting sub-edge chain in order along the edge.
fn split_edge(
    ctx: &mut Context,
    edge: EdgeId,
    ts: &mut Vec<f64>,
    vert: &[VertexId],
    points: &[Point3],
    eps: f64,
) -> Result<Vec<EdgeId>> {
    let e = *ctx.edge(edge);
    let span = (e.t1 - e.t0).abs().max(1e-12);
    ts.retain(|t| *t > e.t0 + 1e-9 * span && *t < e.t1 - 1e-9 * span);
    ts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    ts.dedup_by(|a, b| (*a - *b).abs() <= 1e-12 * span);
    if ts.is_empty() {
        return Ok(vec![edge]);
    }
    let c3 = ctx.curve3(e.curve).clone();
    let mut bounds = vec![e.t0];
    bounds.extend(ts.iter().copied());
    bounds.push(e.t1);
    let mut verts: Vec<VertexId> = Vec::with_capacity(bounds.len());
    for &t in &bounds {
        let p = c3.eval(t);
        let v = match points.iter().position(|q| q.distance(p) <= eps) {
            Some(i) => vert[i],
            None => snap_vertex(ctx, p, eps),
        };
        verts.push(v);
    }
    let mut chain: Vec<EdgeId> = Vec::with_capacity(bounds.len() - 1);
    for i in 0..bounds.len() - 1 {
        if verts[i] == verts[i + 1] {
            continue;
        }
        // Reuse an edge another group (or another face) already made between
        // the same vertices: identity is global even though each group has its
        // own table.
        let existing = ctx.edges().find_map(|(id, x)| {
            let same = (x.v0 == verts[i] && x.v1 == verts[i + 1])
                || (x.v0 == verts[i + 1] && x.v1 == verts[i]);
            if same { Some(id) } else { None }
        });
        chain.push(match existing {
            Some(id) => id,
            None => ctx.add_edge(
                e.curve,
                verts[i],
                verts[i + 1],
                bounds[i],
                bounds[i + 1],
                e.class,
            ),
        });
    }
    let refs: Vec<(LoopId, usize, CoEdge)> = ctx
        .loops()
        .flat_map(|(lid, l)| {
            l.coedges
                .iter()
                .enumerate()
                .filter(|(_, c)| ctx.coedge(**c).edge == edge)
                .map(|(i, c)| (lid, i, *ctx.coedge(*c)))
                .collect::<Vec<_>>()
        })
        .collect();
    for (lid, pos, coedge) in refs.into_iter().rev() {
        let mut new_ids = Vec::new();
        match coedge.orientation {
            Orientation::Forward => {
                for &ne in &chain {
                    new_ids.push(ctx.add_coedge(ne, Orientation::Forward, coedge.pcurve));
                }
            }
            Orientation::Reverse => {
                for &ne in chain.iter().rev() {
                    new_ids.push(ctx.add_coedge(ne, Orientation::Reverse, coedge.pcurve));
                }
            }
        }
        ctx.loop_mut(lid).coedges.splice(pos..pos + 1, new_ids);
    }
    Ok(chain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::build_cuboid;
    use crate::linalg::Mat4;
    use crate::tolerance::Tolerance;

    fn setup() -> (Context, SurfaceId) {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cuboid(&mut ctx, 10.0, 10.0, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        let face = ctx.faces_of_set(set)[0];
        let surface = ctx.face(face).surface;
        (ctx, surface)
    }

    #[test]
    fn snapping_prefers_a_vertex_in_use_over_a_nearer_orphan() {
        let (mut ctx, _) = setup();
        let used = ctx.edge(EdgeId(0)).v0;
        let p = ctx.vertex(used).point;
        // An orphan (no edge uses it) within rounding of the live vertex, and exactly at p.
        let orphan = ctx.add_vertex(p + Point3::new(0.0, 0.0, 0.0));
        ctx.vertex_mut(used).point = p + Point3::new(4e-16, 0.0, 0.0);
        assert_eq!(snap_vertex(&mut ctx, p, 1e-6), used);
        // Alone, an orphan is still a vertex to snap to.
        let far = Point3::new(100.0, 0.0, 0.0);
        let lone = ctx.add_vertex(far);
        assert_eq!(snap_vertex(&mut ctx, far, 1e-6), lone);
        let _ = orphan;
    }

    #[test]
    fn coincident_points_are_one_vertex() {
        let (_ctx, surface) = setup();
        let mut t = SurfaceTable::new(SurfaceMap::new(surface, None), 1e-6);
        let a = t.vertex(Point3::new(1.0, 2.0, 3.0));
        let b = t.vertex(Point3::new(1.0 + 1e-9, 2.0, 3.0));
        let c = t.vertex(Point3::new(1.5, 2.0, 3.0));
        assert_eq!(a, b, "points within eps must intern to one vertex");
        assert_ne!(a, c);
        assert_eq!(t.vertices().len(), 2);
    }

    #[test]
    fn segment_is_unordered() {
        let (_ctx, surface) = setup();
        let mut t = SurfaceTable::new(SurfaceMap::new(surface, None), 1e-6);
        let a = t.vertex(Point3::new(0.0, 0.0, 0.0));
        let b = t.vertex(Point3::new(1.0, 0.0, 0.0));
        assert_eq!(t.segment(a, b), t.segment(b, a));
        assert_eq!(t.edges().len(), 1);
    }

    fn first_edge(ctx: &Context) -> (EdgeId, f64, f64, Point3, Point3) {
        let (eid, e) = ctx.edges().next().map(|(id, e)| (id, *e)).unwrap();
        let c3 = ctx.curve3(e.curve).clone();
        (eid, e.t0, e.t1, c3.eval(e.t0), c3.eval(e.t1))
    }

    #[test]
    fn crossing_splits_a_member_edge() {
        let (ctx, surface) = setup();
        let (eid, t0, t1, p0, p1) = first_edge(&ctx);
        let mid = (p0 + p1) * 0.5;
        let mut t = SurfaceTable::new(SurfaceMap::new(surface, None), 1e-6);
        let mv = t.vertex(mid);
        let pieces = t.add_member_edge(&ctx, eid, t0, t1, &[mv]);
        assert_eq!(pieces.len(), 2, "one table edge per piece");
        let mut ranges = Vec::new();
        for &p in &pieces {
            match t.edge(p).origin {
                EdgeOrigin::Member { edge, t0, t1 } => {
                    assert_eq!(edge, eid);
                    ranges.push((t0, t1));
                }
                EdgeOrigin::New => panic!("piece lost its provenance"),
            }
        }
        ranges.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        assert!((ranges[0].0 - t0).abs() < 1e-12);
        assert!(
            (ranges[0].1 - ranges[1].0).abs() < 1e-12,
            "pieces must abut"
        );
        assert!((ranges[1].1 - t1).abs() < 1e-12);
    }

    #[test]
    fn commit_creates_one_id_per_entry() {
        let (mut ctx, surface) = setup();
        let (eid, t0, t1, p0, p1) = first_edge(&ctx);
        let mid = (p0 + p1) * 0.5;
        let before = ctx.edges().count();
        let mut t = SurfaceTable::new(SurfaceMap::new(surface, None), 1e-6);
        let mv = t.vertex(mid);
        let pieces = t.add_member_edge(&ctx, eid, t0, t1, &[mv]);
        let table_edges: Vec<(usize, usize)> = (0..t.edges().len())
            .map(|i| {
                let e = t.edge(i);
                (e.a, e.b)
            })
            .collect();
        let n_verts = t.vertices().len();
        let ids = t.commit(&mut ctx).unwrap();
        assert_eq!(ids.edge.len(), table_edges.len());
        assert_eq!(ids.vert.len(), n_verts);
        assert!(
            ctx.edges().count() > before,
            "split must add an edge: {before} -> {}",
            ctx.edges().count()
        );
        for (&pi, &committed) in pieces.iter().zip(ids.edge.iter()) {
            let (a, b) = table_edges[pi];
            let (va, vb) = (ids.vert[a], ids.vert[b]);
            let e = ctx.edge(committed);
            assert!(
                (e.v0 == va && e.v1 == vb) || (e.v0 == vb && e.v1 == va),
                "piece endpoints must match the committed edge"
            );
        }
    }
}
