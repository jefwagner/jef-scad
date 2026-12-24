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
            // A wall over a straight profile is a plane, and its face can reach beyond the
            // profile's ends and the sweep's height: flush faces of two operands merge into
            // one face on the first one's surface. Only the face's outline bounds it.
            if let crate::geom::Profile2::Line(line) = &e.profile {
                let along = line.p1 - line.p0;
                let across = qd.cross(along);
                if across.abs() <= 1e-14 * qd.length() * along.length() {
                    return hits;
                }
                let l = (line.p0 - qo).cross(along) / across;
                if !(l > 0.0) {
                    return hits;
                }
                let s = (qo + qd * l - line.p0).dot(along) / along.dot(along);
                let uv = Point2::new(s, ho + l * hd);
                if face_contains_uv(ctx, face_id, uv, tol) {
                    hits.push(SurfaceHit {
                        ray_t: l,
                        point: origin + dir * l,
                        uv,
                    });
                }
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
                    // Slack relative to the extrusion height (an absolute 1e-9
                    // is half the height of a 2e-9-tall tool).
                    let slack = 1e-9 * e.height.abs().max(crate::tolerance::MIN_SCALE);
                    if h < -slack || h > e.height + slack {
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
        Surface::Cylinder(c) => {
            ray_cylinder(ctx, face_id, c, origin, dir, &mut hits);
        }
        Surface::Cone(c) => {
            ray_cone(ctx, face_id, c, origin, dir, &mut hits);
        }
        Surface::Sphere(s) => {
            ray_sphere(ctx, face_id, s, origin, dir, &mut hits);
        }
        Surface::Torus(t) => {
            ray_torus(ctx, face_id, t, origin, dir, &mut hits);
        }
        Surface::Nurbs(n) => {
            ray_ellipsoid(ctx, face_id, n, origin, dir, &mut hits);
        }
    }
    hits.sort_by(|a, b| {
        a.ray_t
            .partial_cmp(&b.ray_t)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    hits
}

fn profile_segments(profile: &crate::geom::Profile2) -> Vec<Curve2> {
    vec![profile.as_curve2()]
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

/// The band around a curved outline's polygon that counts as the face, relative to the face.
const CURVED_EDGE_BAND: f64 = 1e-4;

/// Whether the face's outline has a curve that is sampled to a polygon.
fn has_curved_outline(ctx: &Context, face_id: FaceId) -> bool {
    let face = ctx.face(face_id);
    std::iter::once(&face.outer)
        .chain(face.inners.iter())
        .flat_map(|l| ctx.loop_(*l).coedges.iter())
        .any(|&c| {
            !matches!(
                ctx.curve2(ctx.coedge(c).pcurve),
                Curve2::Line(_) | Curve2::Quad(_) | Curve2::Cubic(_)
            )
        })
}

/// Point-in-face-domain test in the face's uv frame.
pub fn face_contains_uv(
    ctx: &Context,
    face_id: FaceId,
    uv: Point2,
    tol: &crate::tolerance::Tolerance,
) -> bool {
    // A curved boundary is a polygon of finitely many samples; its chords run up
    // to the sagitta inside the true curve (7e-5 of the radius at 256 samples
    // per pcurve). A ray that crosses exactly on the rim of one face must be
    // seen on the adjacent face as well (and so flagged as a degenerate hit by
    // the caller), so the boundary band of a curved outline is that wide. The
    // polygon is finer than for the general domain test to keep that band small.
    let contours = crate::brep::face_uv_contours_n(ctx, face_id, 256);
    let wide;
    let tol = if has_curved_outline(ctx, face_id) {
        wide = crate::tolerance::Tolerance {
            eps_rel: tol.eps_rel.max(CURVED_EDGE_BAND),
            ..*tol
        };
        &wide
    } else {
        tol
    };
    matches!(
        crate::pip2d::classify_sampled(uv, &contours, tol),
        Ok(Containment::Inside) | Ok(Containment::OnBoundary)
    )
}

/// Whether a hit is so near a curved outline that it may be past the true edge: a ray that passes
/// just outside a cylinder's end hits its cap in the band of `face_contains_uv`, and no wall.
pub fn hit_is_near_curved_edge(ctx: &Context, face_id: FaceId, uv: Point2) -> bool {
    has_curved_outline(ctx, face_id)
        && matches!(
            crate::pip2d::classify_sampled(
                uv,
                &crate::brep::face_uv_contours_n(ctx, face_id, 256),
                &crate::tolerance::Tolerance {
                    eps_rel: 2.0 * CURVED_EDGE_BAND,
                    ..ctx.tolerance
                },
            ),
            Ok(Containment::OnBoundary)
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

// --- Curved surface ray intersections ---

fn ray_cylinder(
    ctx: &Context,
    face_id: FaceId,
    cyl: &crate::geom::Cylinder,
    origin: Point3,
    dir: Point3,
    hits: &mut Vec<SurfaceHit>,
) {
    let d = origin - cyl.p0;
    let a = dir;
    let c = cyl.axis;
    let aa = a.dot(a);
    let ac = a.dot(c);
    let dc = d.dot(c);
    let da = d.dot(a);
    let a2 = aa - ac * ac;
    if a2.abs() < 1e-14 * aa.max(1.0) {
        return;
    }
    let b2 = 2.0 * (da - dc * ac);
    let c2 = d.dot(d) - dc * dc - cyl.radius * cyl.radius;
    for t in crate::geom::roots_quadratic(a2, b2, c2) {
        if t <= 0.0 {
            continue;
        }
        let p = origin + a * t;
        let v = (p - cyl.p0).dot(c);
        let proj = cyl.p0 + c * v;
        let local = p - proj;
        let u = if local.dot(cyl.ref_dir) >= 0.0 {
            local
                .dot(cyl.axis.cross(cyl.ref_dir))
                .atan2(local.dot(cyl.ref_dir))
        } else {
            std::f64::consts::PI
                + (-local)
                    .dot(cyl.axis.cross(cyl.ref_dir))
                    .atan2(-local.dot(cyl.ref_dir))
        };
        let u = u.rem_euclid(2.0 * std::f64::consts::PI);
        let uv = Point2::new(u, v);
        if face_contains_uv(ctx, face_id, uv, &ctx.tolerance) {
            hits.push(SurfaceHit {
                ray_t: t,
                point: p,
                uv,
            });
        }
    }
}

fn ray_cone(
    ctx: &Context,
    face_id: FaceId,
    cone: &crate::geom::Cone,
    origin: Point3,
    dir: Point3,
    hits: &mut Vec<SurfaceHit>,
) {
    let d = origin - cone.apex;
    let a = dir;
    let c = cone.axis;
    let k = cone.half_angle.tan();
    let k2 = k * k;
    let aa = a.dot(a);
    let ac = a.dot(c);
    let dc = d.dot(c);
    let da = d.dot(a);
    let a2 = aa - ac * ac - k2 * ac * ac;
    // A ray parallel to a generator (a 45-degree cone meets the diagonal test rays of
    // the point-in-solid pass exactly so) makes the quadratic linear, not empty.
    let a2 = if a2.abs() <= 1e-12 * aa { 0.0 } else { a2 };
    let b2 = 2.0 * (da - dc * ac - k2 * dc * ac);
    let c2 = d.dot(d) - dc * dc - k2 * dc * dc;
    for t in crate::geom::roots_quadratic(a2, b2, c2) {
        if t <= 0.0 {
            continue;
        }
        let p = origin + a * t;
        let v = (p - cone.apex).dot(c);
        if v <= 1e-9 {
            continue;
        }
        let proj = cone.apex + c * v;
        let local = p - proj;
        let u = if local.dot(cone.ref_dir) >= 0.0 {
            local
                .dot(cone.axis.cross(cone.ref_dir))
                .atan2(local.dot(cone.ref_dir))
        } else {
            std::f64::consts::PI
                + (-local)
                    .dot(cone.axis.cross(cone.ref_dir))
                    .atan2(-local.dot(cone.ref_dir))
        };
        let u = u.rem_euclid(2.0 * std::f64::consts::PI);
        let uv = Point2::new(u, v);
        if face_contains_uv(ctx, face_id, uv, &ctx.tolerance) {
            hits.push(SurfaceHit {
                ray_t: t,
                point: p,
                uv,
            });
        }
    }
}

fn ray_sphere(
    ctx: &Context,
    face_id: FaceId,
    sph: &crate::geom::Sphere,
    origin: Point3,
    dir: Point3,
    hits: &mut Vec<SurfaceHit>,
) {
    let d = origin - sph.center;
    let a = dir;
    let aa = a.dot(a);
    let b2 = 2.0 * a.dot(d);
    let c2 = d.dot(d) - sph.radius * sph.radius;
    for t in crate::geom::roots_quadratic(aa, b2, c2) {
        if t <= 0.0 {
            continue;
        }
        let p = origin + a * t;
        let local = p - sph.center;
        let v = (local.dot(sph.axis) / sph.radius).clamp(-1.0, 1.0).asin();
        let cos_v = v.cos();
        let u = if cos_v.abs() < 1e-12 {
            0.0
        } else if local.dot(sph.ref_dir) >= 0.0 {
            local
                .dot(sph.axis.cross(sph.ref_dir))
                .atan2(local.dot(sph.ref_dir))
        } else {
            std::f64::consts::PI
                + (-local)
                    .dot(sph.axis.cross(sph.ref_dir))
                    .atan2(-local.dot(sph.ref_dir))
        };
        let u = u.rem_euclid(2.0 * std::f64::consts::PI);
        let uv = Point2::new(u, v);
        if face_contains_uv(ctx, face_id, uv, &ctx.tolerance) {
            hits.push(SurfaceHit {
                ray_t: t,
                point: p,
                uv,
            });
        }
    }
}

/// Ray against an ellipsoid, elliptic cone or torus: in the source's local frame the ray
/// is `q0 + t qd` (the same `t`) and the surface the local sphere, cone or torus.
fn ray_ellipsoid(
    ctx: &Context,
    face_id: FaceId,
    e: &crate::nurbs::NurbsSurface,
    origin: Point3,
    dir: Point3,
    hits: &mut Vec<SurfaceHit>,
) {
    let q0 = e.local(origin);
    let qd = e.local_vector(dir);
    let roots = match e.source {
        crate::nurbs::NurbsSource::Sphere => {
            crate::geom::roots_quadratic(qd.dot(qd), 2.0 * qd.dot(q0), q0.dot(q0) - 1.0)
        }
        // the local cone x^2 + y^2 = z^2, its nappe z >= 0
        crate::nurbs::NurbsSource::Cone { .. } => crate::geom::roots_quadratic(
            qd.x * qd.x + qd.y * qd.y - qd.z * qd.z,
            2.0 * (q0.x * qd.x + q0.y * qd.y - q0.z * qd.z),
            q0.x * q0.x + q0.y * q0.y - q0.z * q0.z,
        )
        .into_iter()
        .filter(|&t| q0.z + t * qd.z >= 0.0)
        .collect(),
        // the local torus of major radius 1: `ray_torus`'s quartic
        crate::nurbs::NurbsSource::Torus { minor, .. } => {
            // in a unit local direction: the quartic's coefficients are then of order 1
            // (`roots_quartic` is not scale-free), and `t = t' / |qd|`
            let len = qd.length();
            if !(len > 0.0) {
                return;
            }
            let qd = qd / len;
            let k = 1.0 - minor * minor;
            let a = qd.dot(qd);
            let b = 2.0 * qd.dot(q0);
            let c = q0.dot(q0) + k;
            let a2 = qd.x * qd.x + qd.y * qd.y;
            let b2 = 2.0 * (q0.x * qd.x + q0.y * qd.y);
            let c2 = q0.x * q0.x + q0.y * q0.y;
            crate::geom::roots_quartic(
                a * a,
                2.0 * a * b,
                b * b + 2.0 * a * c - 4.0 * a2,
                2.0 * b * c - 4.0 * b2,
                c * c - 4.0 * c2,
            )
            .into_iter()
            .map(|t| t / len)
            .collect()
        }
    };
    for t in roots {
        if t <= 0.0 {
            continue;
        }
        let p = origin + dir * t;
        let Some(uv) = e.project_uv(p) else {
            continue;
        };
        if face_contains_uv(ctx, face_id, uv, &ctx.tolerance) {
            hits.push(SurfaceHit {
                ray_t: t,
                point: p,
                uv,
            });
        }
    }
}

/// Ray against a ring torus: the quartic `(|p|^2 + R^2 - r^2)^2 - 4 R^2 (x^2 + y^2) = 0`
/// in lengths scaled by the major radius.
fn ray_torus(
    ctx: &Context,
    face_id: FaceId,
    tor: &crate::geom::Torus,
    origin: Point3,
    dir: Point3,
    hits: &mut Vec<SurfaceHit>,
) {
    let big = tor.major_radius;
    let k = 1.0 - (tor.minor_radius / big).powi(2);
    let perp = tor.axis.cross(tor.ref_dir);
    let o = origin - tor.center;
    let (ox, oy, oz) = (
        o.dot(tor.ref_dir) / big,
        o.dot(perp) / big,
        o.dot(tor.axis) / big,
    );
    // The ray parameter is measured in units of the major radius too (`p / R = o' + t' d`).
    let (dx, dy, dz) = (dir.dot(tor.ref_dir), dir.dot(perp), dir.dot(tor.axis));
    let a = dx * dx + dy * dy + dz * dz;
    let b = 2.0 * (ox * dx + oy * dy + oz * dz);
    let c = ox * ox + oy * oy + oz * oz + k;
    let a2 = dx * dx + dy * dy;
    let b2 = 2.0 * (ox * dx + oy * dy);
    let c2 = ox * ox + oy * oy;
    let roots = crate::geom::roots_quartic(
        a * a,
        2.0 * a * b,
        b * b + 2.0 * a * c - 4.0 * a2,
        2.0 * b * c - 4.0 * b2,
        c * c - 4.0 * c2,
    );
    let surface = Surface::Torus(*tor);
    for t in roots.into_iter().map(|t| t * big) {
        if t <= 0.0 {
            continue;
        }
        let p = origin + dir * t;
        let Some(uv) = surface.project_uv(p) else {
            continue;
        };
        if face_contains_uv(ctx, face_id, uv, &ctx.tolerance) {
            hits.push(SurfaceHit {
                ray_t: t,
                point: p,
                uv,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep::{Context, FaceId, SolidSetId};
    use crate::compiler::{build_cone_exact, build_cylinder_exact, build_sphere_exact};
    use crate::geom::Surface;
    use crate::linalg::Mat4;
    use crate::tolerance::Tolerance;

    fn lateral_face(ctx: &Context, set: SolidSetId, want: &str) -> FaceId {
        ctx.faces_of_set(set)
            .into_iter()
            .find(|&f| ctx.surface(ctx.face(f).surface).type_name() == want)
            .unwrap_or_else(|| panic!("no {want} face"))
    }

    #[test]
    fn cylinder_ray_hit_miss_and_tangent() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cylinder_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        let face = lateral_face(&ctx, set, "cylinder");
        let hits = ray_face(
            &ctx,
            face,
            Point3::new(0.0, 10.0, 5.0),
            Point3::new(0.0, -1.0, 0.0),
        );
        assert_eq!(hits.len(), 1);
        assert!(hits[0].point.distance(Point3::new(0.0, 3.0, 5.0)) < 1e-9);

        let miss = ray_face(
            &ctx,
            face,
            Point3::new(0.0, 10.0, 5.0),
            Point3::new(0.0, 1.0, 0.0),
        );
        assert!(miss.is_empty());

        let tangent = ray_face(
            &ctx,
            face,
            Point3::new(-10.0, 3.0, 5.0),
            Point3::new(1.0, 0.0, 0.0),
        );
        assert_eq!(
            tangent.len(),
            1,
            "tangent ray should produce one deduped hit"
        );
        assert!(tangent[0].point.distance(Point3::new(0.0, 3.0, 5.0)) < 1e-8);
    }

    #[test]
    fn sphere_ray_hit_miss_and_tangent() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_sphere_exact(&mut ctx, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        let face = lateral_face(&ctx, set, "sphere");

        let d = Point3::new(0.0, 0.4, -(1.0_f64 - 0.16).sqrt());
        let hits = ray_face(&ctx, face, Point3::new(0.0, 0.0, 10.0), d);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].point.z > 0.0, "north hemisphere hit");

        let miss = ray_face(
            &ctx,
            face,
            Point3::new(10.0, 10.0, 10.0),
            Point3::new(1.0, 0.0, 0.0),
        );
        assert!(miss.is_empty());

        let tangent = ray_face(
            &ctx,
            face,
            Point3::new(-10.0, 3.0, 4.0),
            Point3::new(1.0, 0.0, 0.0),
        );
        assert_eq!(
            tangent.len(),
            1,
            "tangent ray should produce one deduped hit"
        );
        assert!(tangent[0].point.distance(Point3::new(0.0, 3.0, 4.0)) < 1e-7);
    }

    #[test]
    fn cone_ray_hit_and_miss() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cone_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        let face = lateral_face(&ctx, set, "cone");
        let hits = ray_face(
            &ctx,
            face,
            Point3::new(0.0, 10.0, 5.0),
            Point3::new(0.0, -1.0, 0.0),
        );
        assert_eq!(hits.len(), 1);
        assert!(hits[0].point.distance(Point3::new(0.0, -1.5, 5.0)) < 1e-9);
        let miss = ray_face(
            &ctx,
            face,
            Point3::new(0.0, 10.0, 5.0),
            Point3::new(0.0, 1.0, 0.0),
        );
        assert!(miss.is_empty());
        let _ = Surface::Plane(crate::geom::Plane {
            p0: Point3::ZERO,
            u_dir: Point3::new(1.0, 0.0, 0.0),
            v_dir: Point3::new(0.0, 1.0, 0.0),
        });
    }
}
