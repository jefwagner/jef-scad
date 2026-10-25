//! Convex-hull polytope builder.
//!
//! The hull is computed by supporting-plane enumeration: every non-collinear
//! triple defines a candidate plane, a plane is kept when all other points lie
//! on one side, and coplanar triples are grouped into one polygonal facet.
//! This is simple and robust for the small point clouds a die needs (up to a
//! few hundred vertices); a quickhull upgrade can replace it later without
//! changing the b-rep construction.

use std::collections::HashMap;

use crate::brep::{
    Context, EdgeClass, EdgeId, FaceSense, Orientation, Provenance, SolidSetId, VertexId,
    add_single_solid,
};
use crate::error::{JefscadError, Result, invalid};
use crate::geom::{Curve2, Curve3, Surface};
use crate::linalg::{Aabb, Mat4, Point2, Point3};

#[derive(Clone, Debug)]
struct PlaneGroup {
    normal: Point3,
    offset: f64,
    point_indices: Vec<usize>,
}

/// Build the convex hull of `points` as one closed b-rep solid.
pub fn build_convex_hull(ctx: &mut Context, points: &[Point3], xform: Mat4) -> Result<SolidSetId> {
    let transformed: Vec<Point3> = points.iter().map(|p| xform.transform_point(*p)).collect();
    if transformed.iter().any(|p| !p.is_finite()) {
        return invalid("convex hull points must be finite");
    }
    if transformed.len() < 4 {
        return invalid("convex hull needs at least 4 points");
    }
    let bbox = Aabb::from_points(&transformed);
    let diag = bbox.diagonal().max(1e-12);
    let eps = diag * 1e-9;
    let points = dedupe(&transformed, eps);
    if points.len() < 4 {
        return invalid("convex hull needs at least 4 distinct points");
    }
    if !has_volume(&points, eps) {
        return invalid("convex hull points are coplanar");
    }

    let groups = support_planes(&points, eps, diag);
    if groups.is_empty() {
        return invalid("convex hull has no supporting facets");
    }

    let mut facets: Vec<Vec<usize>> = Vec::with_capacity(groups.len());
    for group in &groups {
        let polygon = facet_polygon(&points, group, eps, diag)?;
        if polygon.len() < 3 {
            return invalid("convex hull contains a degenerate facet");
        }
        facets.push(polygon);
    }

    let mut vertex_ids: Vec<Option<VertexId>> = vec![None; points.len()];
    let mut edges: HashMap<(usize, usize), (EdgeId, usize, usize)> = HashMap::new();
    let mut faces = Vec::with_capacity(facets.len());
    let prov = Provenance {
        source_csg_id: 0,
        geom_id: 0,
    };

    for polygon in &facets {
        let normal = facet_normal(&points, polygon)
            .ok_or_else(|| JefscadError::InvalidInput("degenerate hull facet".into()))?;
        let p0 = points[polygon[0]];
        let u_dir = (points[polygon[1]] - p0)
            .normalize()
            .ok_or_else(|| JefscadError::InvalidInput("degenerate hull edge".into()))?;
        let v_dir = normal.cross(u_dir);
        let plane = ctx.add_surface(Surface::plane(p0, u_dir, v_dir));

        let mut coedges = Vec::with_capacity(polygon.len());
        for i in 0..polygon.len() {
            let a = polygon[i];
            let b = polygon[(i + 1) % polygon.len()];
            let key = if a < b { (a, b) } else { (b, a) };
            let (edge, orientation, stored_v0, stored_v1) =
                if let Some(&(edge, v0, v1)) = edges.get(&key) {
                    let orientation = if v0 == a {
                        Orientation::Forward
                    } else {
                        Orientation::Reverse
                    };
                    (edge, orientation, v0, v1)
                } else {
                    let va = vertex_id(ctx, &mut vertex_ids, &points, a);
                    let vb = vertex_id(ctx, &mut vertex_ids, &points, b);
                    let curve = ctx.add_curve3(Curve3::line(points[a], points[b]));
                    let edge = ctx.add_edge(curve, va, vb, 0.0, 1.0, EdgeClass::Feature);
                    edges.insert(key, (edge, a, b));
                    (edge, Orientation::Forward, a, b)
                };

            // The pcurve always follows the edge's stored t direction; the
            // coedge orientation decides traversal inside this face.
            let project = |p: Point3| {
                let d = p - p0;
                Point2::new(d.dot(u_dir), d.dot(v_dir))
            };
            let pcurve = ctx.add_curve2(Curve2::line(
                project(points[stored_v0]),
                project(points[stored_v1]),
            ));
            coedges.push(ctx.add_coedge(edge, orientation, pcurve));
        }

        let outer = ctx.add_loop(coedges, true);
        faces.push(ctx.add_face(plane, outer, Vec::new(), FaceSense::Aligned, prov));
    }

    Ok(add_single_solid(ctx, faces, 0))
}

fn dedupe(points: &[Point3], eps: f64) -> Vec<Point3> {
    let mut out: Vec<Point3> = Vec::with_capacity(points.len());
    for &p in points {
        if !out.iter().any(|q| q.distance(p) <= eps) {
            out.push(p);
        }
    }
    out
}

/// True when the point set spans a 3D volume (not all points coplanar).
fn has_volume(points: &[Point3], eps: f64) -> bool {
    let p0 = points[0];
    let Some(p1) = points.iter().copied().find(|p| p.distance(p0) > eps) else {
        return false;
    };
    let e1 = p1 - p0;
    let Some(p2) = points
        .iter()
        .copied()
        .find(|p| (*p - p0).cross(e1).length() > eps * e1.length())
    else {
        return false;
    };
    let Some(normal) = (p1 - p0).cross(p2 - p0).normalize() else {
        return false;
    };
    points.iter().any(|p| (*p - p0).dot(normal).abs() > eps)
}

/// Enumerate supporting planes and group all points lying on each one.
fn support_planes(points: &[Point3], eps: f64, diag: f64) -> Vec<PlaneGroup> {
    let area_eps = eps * diag;
    let normal_eps = 1e-9;
    let mut groups: Vec<PlaneGroup> = Vec::new();
    let n = points.len();

    for i in 0..n.saturating_sub(2) {
        for j in (i + 1)..n.saturating_sub(1) {
            for k in (j + 1)..n {
                let e1 = points[j] - points[i];
                let e2 = points[k] - points[i];
                let cross = e1.cross(e2);
                let len = cross.length();
                if len <= area_eps {
                    continue;
                }
                let mut normal = cross / len;
                let mut offset = normal.dot(points[i]);

                let mut above = false;
                let mut below = false;
                for p in points {
                    let d = normal.dot(*p) - offset;
                    if d > eps {
                        above = true;
                    } else if d < -eps {
                        below = true;
                    }
                    if above && below {
                        break;
                    }
                }
                if above == below {
                    // Both sides crossed (not supporting), or every point is on
                    // the plane (already rejected by the volume check).
                    continue;
                }
                if above {
                    normal = -normal;
                    offset = -offset;
                }

                let mut on_plane = Vec::new();
                for (idx, p) in points.iter().enumerate() {
                    if (normal.dot(*p) - offset).abs() <= eps {
                        on_plane.push(idx);
                    }
                }
                if on_plane.len() < 3 {
                    continue;
                }

                if let Some(group) = groups.iter_mut().find(|g| {
                    g.normal.dot(normal) > 1.0 - normal_eps && (g.offset - offset).abs() <= eps
                }) {
                    for idx in on_plane {
                        if !group.point_indices.contains(&idx) {
                            group.point_indices.push(idx);
                        }
                    }
                } else {
                    groups.push(PlaneGroup {
                        normal,
                        offset,
                        point_indices: on_plane,
                    });
                }
            }
        }
    }
    groups
}

fn facet_normal(points: &[Point3], polygon: &[usize]) -> Option<Point3> {
    let p0 = points[polygon[0]];
    for i in 1..polygon.len().saturating_sub(1) {
        let cross = (points[polygon[i]] - p0).cross(points[polygon[i + 1]] - p0);
        if let Some(normal) = cross.normalize() {
            return Some(normal);
        }
    }
    None
}

/// Project a facet's points into its plane, take the 2D convex hull, and return
/// the hull vertices in CCW order (viewed from outside, along the facet normal).
fn facet_polygon(points: &[Point3], group: &PlaneGroup, eps: f64, diag: f64) -> Result<Vec<usize>> {
    let normal = group.normal;
    let candidate = if normal.x.abs() < 0.8 {
        Point3::new(1.0, 0.0, 0.0)
    } else {
        Point3::new(0.0, 1.0, 0.0)
    };
    let u_dir = candidate
        .cross(normal)
        .normalize()
        .ok_or_else(|| JefscadError::InvalidInput("degenerate hull plane".into()))?;
    let v_dir = normal.cross(u_dir);
    let anchor = points[group.point_indices[0]];

    let mut projected: Vec<(f64, f64, usize)> = group
        .point_indices
        .iter()
        .map(|&idx| {
            let d = points[idx] - anchor;
            (d.dot(u_dir), d.dot(v_dir), idx)
        })
        .collect();
    projected.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    projected.dedup_by(|a, b| (a.0 - b.0).abs() <= eps && (a.1 - b.1).abs() <= eps);

    let area_eps = eps * diag;
    let cross = |o: (f64, f64, usize), a: (f64, f64, usize), b: (f64, f64, usize)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };

    let mut lower: Vec<(f64, f64, usize)> = Vec::new();
    for &p in &projected {
        while lower.len() >= 2
            && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= area_eps
        {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<(f64, f64, usize)> = Vec::new();
    for &p in projected.iter().rev() {
        while upper.len() >= 2
            && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= area_eps
        {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    Ok(lower.into_iter().map(|p| p.2).collect())
}

fn vertex_id(
    ctx: &mut Context,
    ids: &mut [Option<VertexId>],
    points: &[Point3],
    index: usize,
) -> VertexId {
    if let Some(id) = ids[index] {
        return id;
    }
    let id = ctx.add_vertex(points[index]);
    ids[index] = Some(id);
    id
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesher::{MeshParams, mesh_solid_set};

    fn cube_points() -> Vec<Point3> {
        let mut out = Vec::new();
        for x in [0.0, 1.0] {
            for y in [0.0, 1.0] {
                for z in [0.0, 1.0] {
                    out.push(Point3::new(x, y, z));
                }
            }
        }
        out
    }

    fn build(points: &[Point3]) -> (Context, SolidSetId) {
        let mut ctx = Context::new(Default::default());
        let set = build_convex_hull(&mut ctx, points, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        (ctx, set)
    }

    fn mesh_volume(ctx: &Context, set: SolidSetId) -> f64 {
        let params = MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        mesh_solid_set(ctx, set, &params).unwrap().volume()
    }

    fn face_count(ctx: &Context, set: SolidSetId) -> usize {
        let solid = ctx.solid(ctx.solid_set(set).solids[0]);
        ctx.shell(solid.outer).faces.len()
    }

    #[test]
    fn tetrahedron_has_four_triangles() {
        let pts = [
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
            Point3::new(0.0, 0.0, 1.0),
        ];
        let (ctx, set) = build(&pts);
        assert_eq!(face_count(&ctx, set), 4);
        assert!((mesh_volume(&ctx, set) - 1.0 / 6.0).abs() < 1e-12);
    }

    #[test]
    fn cube_coplanar_triangles_merge_into_quads() {
        let (ctx, set) = build(&cube_points());
        assert_eq!(face_count(&ctx, set), 6);
        assert!((mesh_volume(&ctx, set) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn octahedron_volume_is_exact() {
        let pts = [
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(-1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
            Point3::new(0.0, -1.0, 0.0),
            Point3::new(0.0, 0.0, 1.0),
            Point3::new(0.0, 0.0, -1.0),
        ];
        let (ctx, set) = build(&pts);
        assert_eq!(face_count(&ctx, set), 8);
        assert!((mesh_volume(&ctx, set) - 4.0 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn interior_and_duplicate_points_are_ignored() {
        let mut pts = cube_points();
        pts.push(Point3::new(0.5, 0.5, 0.5)); // interior
        pts.push(Point3::new(0.5, 0.0, 0.0)); // edge midpoint
        pts.push(Point3::new(0.0, 0.0, 0.0)); // duplicate corner
        let (ctx, set) = build(&pts);
        assert_eq!(face_count(&ctx, set), 6);
        assert!((mesh_volume(&ctx, set) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn translation_and_uniform_scale_apply() {
        let mut ctx = Context::new(Default::default());
        let xform = Mat4::translation(10.0, 0.0, 0.0) * Mat4::scaling(2.0, 2.0, 2.0);
        let set = build_convex_hull(&mut ctx, &cube_points(), xform).unwrap();
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        assert!((mesh_volume(&ctx, set) - 8.0).abs() < 1e-12);
        let bbox = ctx.solid_set_bbox(set);
        assert!((bbox.min.x - 10.0).abs() < 1e-12);
        assert!((bbox.max.x - 12.0).abs() < 1e-12);
    }

    #[test]
    fn coplanar_and_degenerate_inputs_are_rejected() {
        let flat = [
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
            Point3::new(1.0, 1.0, 0.0),
        ];
        let mut ctx = Context::new(Default::default());
        assert!(build_convex_hull(&mut ctx, &flat, Mat4::identity()).is_err());

        let coincident = [Point3::ZERO; 4];
        assert!(build_convex_hull(&mut ctx, &coincident, Mat4::identity()).is_err());
    }
}
