//! Coplanar-group outline algebra (`spec/boolean-ops.md` §7.3).
//!
//! Two solids that share part of a face plane must have that plane's footprints
//! combined by rule: union, intersection, difference, or symmetric difference of
//! the members' outlines. This module does exactly that in one plane's `uv`
//! frame. It knows nothing about solids, faces, or 3D: `boolean.rs` projects the
//! group's loops in, calls [`combine`], and maps the surviving boundary back to
//! b-rep edges.
//!
//! Outline loops may arrive in either orientation; inner loops are detected by
//! containment, not by winding, so callers do not have to normalize first.

use std::collections::HashSet;

use crate::error::Result;
use crate::linalg::Point2;
use crate::pip2d::{self, Containment};
use crate::tolerance::Tolerance;

/// A footprint: one outer loop plus zero or more inner loops (holes).
pub type Loops = Vec<Vec<Point2>>;

/// The §7.1 outline algebra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionOp {
    Union,
    Intersection,
    Difference,
    SymmetricDifference,
}

/// Signed area of a closed polygon (positive for counter-clockwise).
pub fn signed_area(loop_: &[Point2]) -> f64 {
    let n = loop_.len();
    if n < 3 {
        return 0.0;
    }
    let mut area = 0.0;
    for i in 0..n {
        let a = loop_[i];
        let b = loop_[(i + 1) % n];
        area += a.u * b.v - b.u * a.v;
    }
    area * 0.5
}

/// Net area of a loop set: outer loops add, holes subtract.
pub fn area(loops: &Loops) -> f64 {
    loops.iter().map(|l| signed_area(l)).sum()
}

/// The result of combining two footprints.
pub struct Region {
    /// Counter-clockwise outer loops and clockwise holes, ready to become face
    /// loops. Empty means the group contributes no face (for example an
    /// anti-aligned intersection).
    pub loops: Loops,
    /// Points where one operand's boundary met the other's. The patch identity
    /// table seeds its vertices from these, so member edges are split exactly
    /// where the merged region needs it.
    pub crossings: Vec<Point2>,
}

/// Combine two footprints in one plane.
pub fn combine(a: &Loops, b: &Loops, op: RegionOp, tol: &Tolerance) -> Result<Region> {
    let ref_scale = scale_of(a).max(scale_of(b)).max(tol.abs_floor);
    let eps = 1e-9 * ref_scale;
    let mut crossings: Vec<Point2> = Vec::new();
    let segs = collect_segments(a, b, eps, &mut crossings);
    dedupe_points(&mut crossings, eps);
    if segs.is_empty() {
        return Ok(Region {
            loops: Vec::new(),
            crossings,
        });
    }
    let arrangement = Arrangement::build(&segs, eps);

    // A half-edge is part of the output boundary when the operation's predicate
    // holds on its left side and fails on the twin's left side. Testing the
    // *side* rather than grouping cycles is what makes holes fall out for free:
    // a ring's inner boundary is traversed clockwise, with the kept region on
    // its left.
    let mut inside: Vec<bool> = vec![false; arrangement.halves.len()];
    for h in 0..arrangement.halves.len() {
        let Some(sample) = arrangement.left_sample(h, ref_scale) else {
            continue;
        };
        let in_a = pip2d::classify_sampled(sample, a, tol)? == Containment::Inside;
        let in_b = pip2d::classify_sampled(sample, b, tol)? == Containment::Inside;
        inside[h] = match op {
            RegionOp::Union => in_a || in_b,
            RegionOp::Intersection => in_a && in_b,
            RegionOp::Difference => in_a && !in_b,
            RegionOp::SymmetricDifference => in_a != in_b,
        };
    }
    let mut boundary = Vec::new();
    for (h, _) in arrangement.halves.iter().enumerate() {
        if inside[h] && !inside[arrangement.halves[h].twin] {
            boundary.push(h);
        }
    }
    if boundary.is_empty() {
        return Ok(Region {
            loops: Vec::new(),
            crossings,
        });
    }
    let loops = arrangement.chain(&boundary, eps)?;
    Ok(Region { loops, crossings })
}

fn scale_of(loops: &Loops) -> f64 {
    let mut lo = Point2::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for l in loops {
        for p in l {
            lo = Point2::new(lo.u.min(p.u), lo.v.min(p.v));
            hi = Point2::new(hi.u.max(p.u), hi.v.max(p.v));
        }
    }
    if lo.u <= hi.u { hi.distance(lo) } else { 0.0 }
}

// ---------------------------------------------------------------------------
// Segments, splitting, and the planar arrangement
// ---------------------------------------------------------------------------

struct Seg {
    p0: Point2,
    p1: Point2,
    cuts: Vec<f64>,
}

fn collect_segments(a: &Loops, b: &Loops, eps: f64, crossings: &mut Vec<Point2>) -> Vec<Seg> {
    let mut segs: Vec<Seg> = Vec::new();
    let mut owner: Vec<usize> = Vec::new();
    for (side, loops) in [a, b].into_iter().enumerate() {
        for l in loops {
            let n = l.len();
            if n < 3 {
                continue;
            }
            for i in 0..n {
                let p0 = l[i];
                let p1 = l[(i + 1) % n];
                if p0.distance(p1) <= eps {
                    continue;
                }
                segs.push(Seg {
                    p0,
                    p1,
                    cuts: vec![0.0, 1.0],
                });
                owner.push(side);
            }
        }
    }

    // Split every segment where another outline crosses it. Segments from the
    // same side are assumed not to cross (a footprint is a valid loop set).
    let n = segs.len();
    for i in 0..n {
        for j in (i + 1)..n {
            if owner[i] == owner[j] {
                continue;
            }
            let d = segs[i].p1 - segs[i].p0;
            let e = segs[j].p1 - segs[j].p0;
            let denom = cross(d, e);
            if denom.abs() > eps * d.length().max(1e-12) * e.length().max(1e-12) {
                let w = segs[j].p0 - segs[i].p0;
                let t = cross(w, e) / denom;
                let u = cross(w, d) / denom;
                if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                    segs[i].cuts.push(t);
                    segs[j].cuts.push(u);
                    crossings.push(segs[i].p0 + d * t);
                }
            } else if is_collinear(segs[i].p0, d, segs[j].p0, eps) {
                // Collinear (identical or overlapping) outlines: split at each
                // other's endpoints so the shared runs become identical
                // sub-segments and collapse to one half-edge pair.
                for k in 0..2 {
                    let p = if k == 0 { segs[j].p0 } else { segs[j].p1 };
                    let t = param_on(segs[i].p0, d, p);
                    if (0.0..=1.0).contains(&t) {
                        segs[i].cuts.push(t);
                    }
                    let p = if k == 0 { segs[i].p0 } else { segs[i].p1 };
                    let u = param_on(segs[j].p0, e, p);
                    if (0.0..=1.0).contains(&u) {
                        segs[j].cuts.push(u);
                    }
                }
            }
        }
    }
    segs
}

fn dedupe_points(points: &mut Vec<Point2>, eps: f64) {
    let mut out: Vec<Point2> = Vec::with_capacity(points.len());
    for p in points.drain(..) {
        if !out.iter().any(|q| q.distance(p) <= eps) {
            out.push(p);
        }
    }
    *points = out;
}

fn cross(a: Point2, b: Point2) -> f64 {
    a.u * b.v - a.v * b.u
}

fn param_on(p0: Point2, d: Point2, p: Point2) -> f64 {
    let len2 = d.dot(d);
    if len2 <= 0.0 {
        return f64::NAN;
    }
    (p - p0).dot(d) / len2
}

fn is_collinear(p0: Point2, d: Point2, q: Point2, eps: f64) -> bool {
    let dl = d.length();
    if dl <= eps {
        return false;
    }
    cross(q - p0, d).abs() <= eps * dl
}

struct Vertex {
    p: Point2,
}

struct Half {
    from: usize,
    to: usize,
    angle: f64,
    twin: usize,
}

struct Arrangement {
    verts: Vec<Vertex>,
    halves: Vec<Half>,
}

impl Arrangement {
    fn build(segs: &[Seg], eps: f64) -> Self {
        let mut verts: Vec<Vertex> = Vec::new();
        let mut halves: Vec<Half> = Vec::new();
        let mut seen: HashSet<(usize, usize)> = HashSet::new();
        let find_or_add = |p: Point2, verts: &mut Vec<Vertex>| -> usize {
            for (i, v) in verts.iter().enumerate() {
                if v.p.distance(p) <= eps * 10.0 {
                    return i;
                }
            }
            verts.push(Vertex { p });
            verts.len() - 1
        };

        for seg in segs {
            let mut cuts: Vec<f64> = seg
                .cuts
                .iter()
                .copied()
                .filter(|t| t.is_finite())
                .map(|t| t.clamp(0.0, 1.0))
                .collect();
            cuts.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
            cuts.dedup_by(|x, y| (*x - *y).abs() <= 1e-12);
            let d = seg.p1 - seg.p0;
            for w in cuts.windows(2) {
                let (t0, t1) = (w[0], w[1]);
                if t1 - t0 <= 1e-12 {
                    continue;
                }
                let a = seg.p0 + d * t0;
                let b = seg.p0 + d * t1;
                if a.distance(b) <= eps {
                    continue;
                }
                let ia = find_or_add(a, &mut verts);
                let ib = find_or_add(b, &mut verts);
                if ia == ib {
                    continue;
                }
                if seen.contains(&(ia, ib)) || seen.contains(&(ib, ia)) {
                    continue;
                }
                seen.insert((ia, ib));
                let dir = verts[ib].p - verts[ia].p;
                let inv = verts[ia].p - verts[ib].p;
                let h = halves.len();
                halves.push(Half {
                    from: ia,
                    to: ib,
                    angle: dir.v.atan2(dir.u),
                    twin: h + 1,
                });
                halves.push(Half {
                    from: ib,
                    to: ia,
                    angle: inv.v.atan2(inv.u),
                    twin: h,
                });
            }
        }

        Self { verts, halves }
    }

    /// A point just to the left of a half-edge's midpoint, i.e. inside the
    /// face the half-edge bounds.
    fn left_sample(&self, h: usize, ref_scale: f64) -> Option<Point2> {
        let a = self.verts[self.halves[h].from].p;
        let b = self.verts[self.halves[h].to].p;
        let d = b - a;
        let len = d.length();
        if len <= 0.0 {
            return None;
        }
        let left = Point2::new(-d.v / len, d.u / len);
        let mid = (a + b) * 0.5;
        // Never past the nearest other edge: two outlines can run closer to each other than
        // any fixed step, and the point must be in the strip between them.
        let delta = (0.25 * len)
            .min(1e-3 * ref_scale)
            .min(0.5 * self.clearance(h, mid, left))
            .max(1e-9 * ref_scale);
        Some(mid + left * delta)
    }

    /// How far a ray from half-edge `h`'s midpoint runs before it meets another edge.
    fn clearance(&self, h: usize, mid: Point2, dir: Point2) -> f64 {
        let own = h.min(self.halves[h].twin);
        let mut nearest = f64::INFINITY;
        for (i, other) in self.halves.iter().enumerate() {
            if i > other.twin || i == own {
                continue;
            }
            let c = self.verts[other.from].p;
            let e = self.verts[other.to].p - c;
            let denom = cross(dir, e);
            if denom.abs() <= 1e-14 * e.length() {
                continue;
            }
            let along = cross(c - mid, e) / denom;
            let on = cross(c - mid, dir) / denom;
            if along > 0.0 && (-1e-9..=1.0 + 1e-9).contains(&on) {
                nearest = nearest.min(along);
            }
        }
        nearest
    }

    /// Chain boundary half-edges into loop point lists. At a shared vertex the
    /// next boundary edge is the one immediately clockwise from the reverse of
    /// the incoming direction, which walks the kept region with its interior on
    /// the left.
    fn chain(&self, boundary: &[usize], eps: f64) -> Result<Loops> {
        let mut outgoing: Vec<Vec<usize>> = vec![Vec::new(); self.verts.len()];
        for &h in boundary {
            outgoing[self.halves[h].from].push(h);
        }
        let mut used: HashSet<usize> = HashSet::new();
        let mut loops: Loops = Vec::new();
        for &start in boundary {
            if used.contains(&start) {
                continue;
            }
            let mut chain: Vec<Point2> = Vec::new();
            let mut h = start;
            loop {
                used.insert(h);
                chain.push(self.verts[self.halves[h].from].p);
                let node = self.halves[h].to;
                let a = self.verts[self.halves[h].from].p;
                let b = self.verts[self.halves[h].to].p;
                let rev_angle = (a.v - b.v).atan2(a.u - b.u);
                let mut next: Option<usize> = None;
                let mut best: Option<f64> = None;
                for &g in &outgoing[node] {
                    if used.contains(&g) {
                        continue;
                    }
                    let ang = self.halves[g].angle;
                    let gap = if ang < rev_angle {
                        rev_angle - ang
                    } else {
                        rev_angle + std::f64::consts::TAU - ang
                    };
                    if best.map(|x| gap < x).unwrap_or(true) {
                        best = Some(gap);
                        next = Some(g);
                    }
                }
                match next {
                    Some(n) if n != start => h = n,
                    _ => break,
                }
            }
            if chain.len() >= 3 && signed_area(&chain).abs() > eps {
                loops.push(chain);
            }
        }
        Ok(loops)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(u0: f64, v0: f64, u1: f64, v1: f64) -> Loops {
        vec![vec![
            Point2::new(u0, v0),
            Point2::new(u1, v0),
            Point2::new(u1, v1),
            Point2::new(u0, v1),
        ]]
    }

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9
    }

    #[test]
    fn reference_checks_aligned_unit_squares() {
        let tol = Tolerance::default();
        let a = rect(0.0, 0.0, 1.0, 1.0);
        let b = rect(0.5, 0.0, 1.5, 1.0);

        let u = combine(&a, &b, RegionOp::Union, &tol).unwrap().loops;
        assert_eq!(u.len(), 1, "union is one loop: {u:?}");
        assert!(approx(area(&u), 1.5), "union area {}", area(&u));

        let i = combine(&a, &b, RegionOp::Intersection, &tol).unwrap().loops;
        assert_eq!(i.len(), 1);
        assert!(approx(area(&i), 0.5), "intersection area {}", area(&i));

        // A minus B is the left half only.
        let d = combine(&a, &b, RegionOp::Difference, &tol).unwrap().loops;
        assert_eq!(d.len(), 1);
        assert!(approx(area(&d), 0.5), "difference area {}", area(&d));

        let s = combine(&a, &b, RegionOp::SymmetricDifference, &tol)
            .unwrap()
            .loops;
        assert!(
            approx(area(&s), 1.0),
            "symmetric difference area {}",
            area(&s)
        );
    }

    #[test]
    fn contact_only_intersection_is_empty() {
        // Outlines that merely share an edge have no common area. The
        // anti-aligned *rule* (which op the caller picks for kissing solids) is
        // applied in boolean.rs, not here.
        let tol = Tolerance::default();
        let a = rect(0.0, 0.0, 1.0, 1.0);
        let b = rect(1.0, 0.0, 2.0, 1.0);
        let i = combine(&a, &b, RegionOp::Intersection, &tol).unwrap().loops;
        assert!(
            i.is_empty(),
            "contact-only intersection must be empty: {i:?}"
        );
        let u = combine(&a, &b, RegionOp::Union, &tol).unwrap().loops;
        assert!(approx(area(&u), 2.0), "union area {}", area(&u));
    }

    #[test]
    fn contained_outline_is_the_flush_case() {
        let tol = Tolerance::default();
        let outer = rect(0.0, 0.0, 2.0, 2.0);
        let inner = rect(0.5, 0.5, 1.5, 1.5);
        let d = combine(&outer, &inner, RegionOp::Difference, &tol)
            .unwrap()
            .loops;
        assert_eq!(d.len(), 2, "outer plus one hole: {d:?}");
        assert!(approx(area(&d), 3.0), "difference area {}", area(&d));
        let u = combine(&outer, &inner, RegionOp::Union, &tol)
            .unwrap()
            .loops;
        assert!(approx(area(&u), 4.0), "union area {}", area(&u));
        let i = combine(&outer, &inner, RegionOp::Intersection, &tol)
            .unwrap()
            .loops;
        assert!(approx(area(&i), 1.0), "intersection area {}", area(&i));
    }

    #[test]
    fn identical_outlines_collapse_to_one() {
        let tol = Tolerance::default();
        let a = rect(0.0, 0.0, 1.0, 1.0);
        let u = combine(&a, &a, RegionOp::Union, &tol).unwrap().loops;
        assert!(approx(area(&u), 1.0), "union area {}", area(&u));
        assert_eq!(u.len(), 1);
        let i = combine(&a, &a, RegionOp::Intersection, &tol).unwrap().loops;
        assert!(approx(area(&i), 1.0));
        let d = combine(&a, &a, RegionOp::Difference, &tol).unwrap().loops;
        assert!(area(&d).abs() <= 1e-9, "difference of identical is empty");
    }

    #[test]
    fn disjoint_outlines() {
        let tol = Tolerance::default();
        let a = rect(0.0, 0.0, 1.0, 1.0);
        let b = rect(2.0, 0.0, 3.0, 1.0);
        let u = combine(&a, &b, RegionOp::Union, &tol).unwrap().loops;
        assert!(approx(area(&u), 2.0), "union area {}", area(&u));
        assert_eq!(u.len(), 2, "two separate outer loops");
        let i = combine(&a, &b, RegionOp::Intersection, &tol).unwrap().loops;
        assert!(i.is_empty());
        let d = combine(&a, &b, RegionOp::Difference, &tol).unwrap().loops;
        assert!(approx(area(&d), 1.0));
    }

    #[test]
    fn abutting_outlines_union_is_symmetric_difference() {
        let tol = Tolerance::default();
        let a = rect(0.0, 0.0, 1.0, 1.0);
        let b = rect(1.0, 0.0, 2.0, 1.0);
        let u = combine(&a, &b, RegionOp::Union, &tol).unwrap().loops;
        assert!(approx(area(&u), 2.0), "union area {}", area(&u));
        assert_eq!(u.len(), 1, "abutting union is one loop: {u:?}");
    }

    #[test]
    fn outlines_closer_than_the_probe_step_keep_their_strip() {
        let rect = |u0: f64, v0: f64, u1: f64, v1: f64| {
            vec![
                Point2::new(u0, v0),
                Point2::new(u1, v0),
                Point2::new(u1, v1),
                Point2::new(u0, v1),
            ]
        };
        // a plate with a hole that ends just short of the second plate's border
        for gap in [1e-2, 1e-3, 1e-5, 1e-7] {
            let a = vec![rect(0.0, 0.0, 6.0, 4.0), rect(2.0, 1.0, 3.0, 3.0 - gap)];
            let b = vec![rect(0.0, 3.0, 6.0, 4.0)];
            let hole = 2.0 - gap;
            for (op, want) in [
                (RegionOp::Union, 24.0 - hole),
                (RegionOp::Intersection, 6.0),
                (RegionOp::Difference, 18.0 - hole),
            ] {
                let got = combine(&a, &b, op, &Tolerance::default()).unwrap();
                assert!((area(&got.loops) - want).abs() < 1e-9, "{gap} {op:?}");
            }
        }
    }
}
