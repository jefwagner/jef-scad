//! Transient planar DCEL used only during face splitting.
//!
//! This is scratch topology: dangling half-edges, duplicate crossings and
//! unclassified faces are allowed here. Only the faces/loops later emitted into
//! the b-rep must satisfy the kernel invariants.

use crate::linalg::{Point2, Point3};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct HalfEdgeId(pub usize);

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub uv: Point2,
    pub point: Point3,
}

#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub a: NodeId,
    pub b: NodeId,
    /// Caller-owned payload (b-rep edge id, branch id, …).
    pub payload: usize,
    /// Optional uv tangents at the endpoints, overriding the chord direction
    /// for angular ordering. Needed when a curved edge leaves a degree-4
    /// crossing with a tangent that differs from its chord.
    pub dir_a: Option<Point2>,
    pub dir_b: Option<Point2>,
    /// Signed bend of the edge leaving each end (about half its curvature in uv;
    /// positive turns left of the leaving direction). Orders rays that leave a
    /// node along the same tangent (two curves tangent there).
    pub bend_a: f64,
    pub bend_b: f64,
}

/// Rays leaving a node within this angle of each other (radians) are ordered by
/// their bend: they are tangent there, and their angles differ only by roundoff.
pub const TANGENT_TIE: f64 = 1e-9;

#[derive(Clone, Copy, Debug)]
pub struct HalfEdge {
    pub edge: usize,
    pub twin: HalfEdgeId,
    pub next: HalfEdgeId,
    pub origin: NodeId,
}

#[derive(Clone, Debug)]
pub struct Cycle {
    pub half_edges: Vec<HalfEdgeId>,
    pub area: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Dcel {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    half_edges: Vec<HalfEdge>,
    built: bool,
}

impl Dcel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_node(&mut self, uv: Point2, point: Point3) -> NodeId {
        self.built = false;
        self.nodes.push(Node { uv, point });
        NodeId(self.nodes.len() - 1)
    }

    pub fn add_edge(&mut self, a: NodeId, b: NodeId, payload: usize) -> usize {
        self.add_edge_with_tangents(a, b, payload, None, None)
    }

    pub fn add_edge_with_tangents(
        &mut self,
        a: NodeId,
        b: NodeId,
        payload: usize,
        dir_a: Option<Point2>,
        dir_b: Option<Point2>,
    ) -> usize {
        assert!(a != b, "dcel: self-edge is not supported");
        self.built = false;
        let edge = self.edges.len();
        self.edges.push(Edge {
            a,
            b,
            payload,
            dir_a,
            dir_b,
            bend_a: 0.0,
            bend_b: 0.0,
        });
        let h0 = self.half_edges.len();
        let h1 = h0 + 1;
        self.half_edges.push(HalfEdge {
            edge,
            twin: HalfEdgeId(h1),
            next: HalfEdgeId(h0),
            origin: a,
        });
        self.half_edges.push(HalfEdge {
            edge,
            twin: HalfEdgeId(h0),
            next: HalfEdgeId(h1),
            origin: b,
        });
        edge
    }

    /// Sets the bends of `edge` at its two ends (see `Edge::bend_a`).
    pub fn set_bends(&mut self, edge: usize, bend_a: f64, bend_b: f64) {
        self.edges[edge].bend_a = bend_a;
        self.edges[edge].bend_b = bend_b;
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0]
    }

    pub fn edge(&self, id: usize) -> &Edge {
        &self.edges[id]
    }

    pub fn half_edge(&self, id: HalfEdgeId) -> &HalfEdge {
        &self.half_edges[id.0]
    }

    pub fn half_edge_count(&self) -> usize {
        self.half_edges.len()
    }

    /// Compute `next` for every half-edge: the face lies to the left, so after
    /// arriving along `h`, turn to the outgoing half-edge immediately clockwise
    /// from `twin(h)` around the destination node.
    pub fn build(&mut self) {
        let mut outgoing: Vec<Vec<HalfEdgeId>> = vec![Vec::new(); self.nodes.len()];
        for h in 0..self.half_edges.len() {
            outgoing[self.half_edges[h].origin.0].push(HalfEdgeId(h));
        }
        let angle = |h: HalfEdgeId| {
            let d = self.direction(h);
            d.v.atan2(d.u)
        };
        for list in &mut outgoing {
            list.sort_by(|a, b| {
                angle(*a)
                    .partial_cmp(&angle(*b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            self.order_tangent_runs(list, &angle);
        }
        for h in 0..self.half_edges.len() {
            let twin = self.half_edges[h].twin;
            let node = self.half_edges[twin.0].origin;
            let list = &outgoing[node.0];
            let pos = list
                .iter()
                .position(|x| *x == twin)
                .expect("dcel: twin missing from outgoing list");
            let next = list[(pos + list.len() - 1) % list.len()];
            self.half_edges[h].next = next;
        }
        self.built = true;
    }

    /// Within a node's angle-sorted rays, each run of rays tied within
    /// `TANGENT_TIE` (cyclically: `pi` and `-pi` are one direction) is ordered
    /// by bend, so that the ray turning left comes later counter-clockwise.
    fn order_tangent_runs(&self, list: &mut [HalfEdgeId], angle: &impl Fn(HalfEdgeId) -> f64) {
        let n = list.len();
        if n < 2 {
            return;
        }
        let tau = std::f64::consts::TAU;
        let close = |a: f64, b: f64| {
            let d = (a - b).abs() % tau;
            d.min(tau - d) <= TANGENT_TIE
        };
        // Start at the first ray that isn't tied with the one before it; if every
        // ray is tied with its neighbour there is no run boundary to start at.
        let Some(start) = (0..n).find(|&i| !close(angle(list[(i + n - 1) % n]), angle(list[i])))
        else {
            return;
        };
        list.rotate_left(start);
        let mut i = 0;
        while i < n {
            let mut j = i + 1;
            while j < n && close(angle(list[j - 1]), angle(list[j])) {
                j += 1;
            }
            if j - i > 1 {
                list[i..j].sort_by(|a, b| self.bend(*a).total_cmp(&self.bend(*b)));
            }
            i = j;
        }
    }

    fn bend(&self, h: HalfEdgeId) -> f64 {
        let he = &self.half_edges[h.0];
        let e = &self.edges[he.edge];
        if he.origin == e.a { e.bend_a } else { e.bend_b }
    }

    fn direction(&self, h: HalfEdgeId) -> Point2 {
        let he = &self.half_edges[h.0];
        let e = &self.edges[he.edge];
        if he.origin == e.a {
            if let Some(d) = e.dir_a {
                return d;
            }
        } else if let Some(d) = e.dir_b {
            return d;
        }
        let dest = if he.origin == e.a { e.b } else { e.a };
        self.nodes[dest.0].uv - self.nodes[he.origin.0].uv
    }

    /// Enumerate the face cycles. Positive area is a bounded region, negative
    /// area is the outer boundary of the local graph.
    pub fn cycles(&self) -> Vec<Cycle> {
        assert!(self.built, "dcel: call build() first");
        let mut visited = vec![false; self.half_edges.len()];
        let mut out = Vec::new();
        for start in 0..self.half_edges.len() {
            if visited[start] {
                continue;
            }
            let mut h = HalfEdgeId(start);
            let mut area = 0.0;
            let mut half_edges = Vec::new();
            let mut guard = 0;
            loop {
                if visited[h.0] {
                    break;
                }
                visited[h.0] = true;
                half_edges.push(h);
                let he = &self.half_edges[h.0];
                let e = &self.edges[he.edge];
                let dest = if he.origin == e.a { e.b } else { e.a };
                area += 0.5 * self.nodes[he.origin.0].uv.cross(self.nodes[dest.0].uv);
                h = he.next;
                guard += 1;
                if h.0 == start || guard > self.half_edges.len() * 2 {
                    break;
                }
            }
            if !half_edges.is_empty() {
                out.push(Cycle { half_edges, area });
            }
        }
        out
    }

    pub fn positive_cycles(&self) -> Vec<Cycle> {
        self.cycles().into_iter().filter(|c| c.area > 0.0).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_has_one_bounded_face() {
        let mut d = Dcel::new();
        let a = d.add_node(Point2::new(0.0, 0.0), Point3::ZERO);
        let b = d.add_node(Point2::new(4.0, 0.0), Point3::ZERO);
        let c = d.add_node(Point2::new(4.0, 3.0), Point3::ZERO);
        let e = d.add_node(Point2::new(0.0, 3.0), Point3::ZERO);
        d.add_edge(a, b, 0);
        d.add_edge(b, c, 1);
        d.add_edge(c, e, 2);
        d.add_edge(e, a, 3);
        d.build();
        let cycles = d.cycles();
        assert_eq!(cycles.len(), 2);
        let positive = d.positive_cycles();
        assert_eq!(positive.len(), 1);
        assert!((positive[0].area - 12.0).abs() < 1e-12);
    }

    #[test]
    fn degree_four_crossing_has_four_sectors() {
        let mut d = Dcel::new();
        let center = d.add_node(Point2::new(2.0, 1.5), Point3::ZERO);
        let corners = [
            Point2::new(0.0, 0.0),
            Point2::new(4.0, 0.0),
            Point2::new(4.0, 3.0),
            Point2::new(0.0, 3.0),
        ];
        let ids: Vec<_> = corners
            .iter()
            .map(|p| d.add_node(*p, Point3::ZERO))
            .collect();
        for i in 0..4 {
            d.add_edge(ids[i], ids[(i + 1) % 4], 10 + i);
            d.add_edge(center, ids[i], i);
        }
        d.build();
        let positive = d.positive_cycles();
        assert_eq!(positive.len(), 4);
        let total: f64 = positive.iter().map(|c| c.area).sum();
        assert!((total - 12.0).abs() < 1e-12);
        // Each sector is bounded by two spokes and one boundary edge.
        for c in &positive {
            assert_eq!(c.half_edges.len(), 3);
        }
    }

    /// A crescent: an outer diamond and an inner one touching it at the top node
    /// `t`, both leaving `t` along the same two tangents (as two internally tangent
    /// circles do). Their rays at `t` tie in angle; the bends order them (the inner
    /// curve turns more), so the arrangement has the crescent (passing `t` twice)
    /// and the inner region, whichever order the edges are added in.
    #[test]
    fn rays_tied_in_angle_are_ordered_by_bend() {
        for reversed in [false, true] {
            let mut d = Dcel::new();
            let p = |d: &mut Dcel, u: f64, v: f64| d.add_node(Point2::new(u, v), Point3::ZERO);
            let t = p(&mut d, 0.0, 2.0);
            let (r, b, l) = (
                p(&mut d, 2.0, 0.0),
                p(&mut d, 0.0, -2.0),
                p(&mut d, -2.0, 0.0),
            );
            let (ri, bi, li) = (
                p(&mut d, 1.0, 1.0),
                p(&mut d, 0.0, 0.0),
                p(&mut d, -1.0, 1.0),
            );
            let right = Some(Point2::new(1.0, 0.0));
            let left = Some(Point2::new(-1.0, 0.0));
            // (a, b, dir at a, dir at b, bend at a, bend at b): the outer circle has
            // curvature 1/2, the inner 1; leaving `t` both turn downward.
            let mut edges = [
                (t, r, right, None, -0.25, 0.0),
                (r, b, None, None, 0.0, 0.0),
                (b, l, None, None, 0.0, 0.0),
                (l, t, None, left, 0.0, 0.25),
                (t, ri, right, None, -0.5, 0.0),
                (ri, bi, None, None, 0.0, 0.0),
                (bi, li, None, None, 0.0, 0.0),
                (li, t, None, left, 0.0, 0.5),
            ];
            if reversed {
                edges.reverse();
            }
            for (k, &(a, b, da, db, ba, bb)) in edges.iter().enumerate() {
                let e = d.add_edge_with_tangents(a, b, k, da, db);
                d.set_bends(e, ba, bb);
            }
            d.build();
            let mut areas: Vec<(f64, usize)> = d
                .positive_cycles()
                .iter()
                .map(|c| (c.area, c.half_edges.len()))
                .collect();
            areas.sort_by(|x, y| x.0.total_cmp(&y.0));
            assert_eq!(areas.len(), 2, "reversed {reversed}: {areas:?}");
            assert!((areas[0].0 - 2.0).abs() < 1e-12 && areas[0].1 == 4);
            assert!((areas[1].0 - 6.0).abs() < 1e-12 && areas[1].1 == 8);
        }
    }
}
