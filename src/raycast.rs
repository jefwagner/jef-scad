//! Ray versus surface intersections. Tier 1 needs plane and extrusion.

use crate::brep::{Context, FaceId, FaceSense};
use crate::geom::{Curve2, Surface};
use crate::linalg::{Point2, Point3};
use crate::pip2d::Containment;

#[derive(Clone, Copy, Debug)]
pub struct SurfaceHit {
    pub ray_t: f64,
    pub point: Point3,
    pub uv: Point2,
}

/// Intersect a ray with a face's analytic surface, keeping hits inside the face
/// domain. Returns hits in increasing ray parameter order (not deduplicated).
pub fn ray_face(ctx: &Context, face_id: FaceId, origin: Point3, dir: Point3) -> Vec<SurfaceHit> {
    let face = ctx.face(face_id);
    let surface = ctx.surface(face.surface);
    let tol = &ctx.tolerance;
    let mut hits = Vec::new();
    match surface {
        Surface::Plane(p) => {
            let n = p.normal();
            let denom = n.dot(dir);
            let scale = n.length() * dir.length();
            if denom.abs() <= 1e-14 * scale.max(1.0) {
                return hits;
            }
            let t = n.dot(p.p0 - origin) / denom;
            if t <= 0.0 {
                return hits;
            }
            let point = origin + dir * t;
            let uv = Point2::new((point - p.p0).dot(p.u_dir), (point - p.p0).dot(p.v_dir));
            if face_contains_uv(ctx, face_id, uv, tol) {
                hits.push(SurfaceHit {
                    ray_t: t,
                    point,
                    uv,
                });
            }
        }
        Surface::Extrusion(e) => {
            // Work in profile coordinates: q(X) = ((X-O)·u, (X-O)·v).
            let qo = Point2::new(
                (origin - e.origin).dot(e.u_dir),
                (origin - e.origin).dot(e.v_dir),
            );
            let qd = Point2::new(dir.dot(e.u_dir), dir.dot(e.v_dir));
            let ho = (origin - e.origin).dot(e.dir);
            let hd = dir.dot(e.dir);
            if qd.length() <= 1e-14 {
                return hits;
            }
            for seg in profile_segments(&e.profile) {
                for s in ray_curve_params(&seg, qo, qd) {
                    let q = seg.eval(s);
                    // Solve qo + l*qd = q for l.
                    let l = if qd.u.abs() >= qd.v.abs() {
                        (q.u - qo.u) / qd.u
                    } else {
                        (q.v - qo.v) / qd.v
                    };
                    if !(l > 0.0) {
                        continue;
                    }
                    let h = ho + l * hd;
                    if h < -1e-9 || h > e.height + 1e-9 {
                        continue;
                    }
                    let uv = Point2::new(s, h.clamp(0.0, e.height));
                    if face_contains_uv(ctx, face_id, uv, tol) {
                        hits.push(SurfaceHit {
                            ray_t: l,
                            point: origin + dir * l,
                            uv,
                        });
                    }
                }
            }
        }
    }
    hits.sort_by(|a, b| {
        a.ray_t
            .partial_cmp(&b.ray_t)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    hits
}

fn profile_segments(profile: &Curve2) -> Vec<Curve2> {
    vec![*profile]
}

/// Parameters on a 2D curve where the line `qo + l*qd` crosses it.
fn ray_curve_params(curve: &Curve2, qo: Point2, qd: Point2) -> Vec<f64> {
    let (t0, t1) = curve.domain();
    let n = 64;
    let mut roots = Vec::new();
    let f = |t: f64| qd.cross(curve.eval(t) - qo);
    let mut prev_t = t0;
    let mut prev = f(t0);
    for i in 1..=n {
        let t = t0 + (t1 - t0) * i as f64 / n as f64;
        let val = f(t);
        if prev == 0.0 {
            roots.push(prev_t);
        } else if prev * val < 0.0 {
            let mut lo = prev_t;
            let mut hi = t;
            let flo = prev;
            for _ in 0..80 {
                let mid = 0.5 * (lo + hi);
                let fm = f(mid);
                if fm == 0.0 {
                    lo = mid;
                    hi = mid;
                    break;
                }
                if flo * fm <= 0.0 {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            roots.push(0.5 * (lo + hi));
        }
        prev_t = t;
        prev = val;
    }
    roots
}

/// Point-in-face-domain test in the face's uv frame.
pub fn face_contains_uv(
    ctx: &Context,
    face_id: FaceId,
    uv: Point2,
    tol: &crate::tolerance::Tolerance,
) -> bool {
    let contours = crate::brep::face_uv_contours(ctx, face_id);
    matches!(
        crate::pip2d::classify_sampled(uv, &contours, tol),
        Ok(Containment::Inside) | Ok(Containment::OnBoundary)
    )
}

/// Outward unit normal of a face at a parameter point.
pub fn face_outward_normal(ctx: &Context, face_id: FaceId, u: f64, v: f64) -> Option<Point3> {
    let face = ctx.face(face_id);
    let n = ctx.surface(face.surface).normal(u, v)?;
    Some(match face.sense {
        FaceSense::Aligned => n,
        FaceSense::AntiAligned => -n,
    })
}
