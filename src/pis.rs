//! Point-in-solid by ray casting with a deterministic direction sequence.

use crate::brep::{Context, FaceId, SolidId, SolidSetId};
use crate::error::{JefScadError, Result};
use crate::linalg::{Point3, Point3 as V3};
use crate::pip2d::Containment;
use crate::raycast::{face_contains_uv, face_outward_normal, hit_is_near_curved_edge, ray_face};
use crate::tolerance::Tolerance;

// sqrt(3) still has no stable standard-library constant.
#[allow(clippy::approx_constant)]
const SQRT_3: f64 = 1.732_050_807_568_877_2;
const RAY_DIRS: [(f64, f64, f64); 8] = [
    (1.0, std::f64::consts::SQRT_2, SQRT_3),
    (1.0, -std::f64::consts::SQRT_2, SQRT_3),
    (-1.0, std::f64::consts::SQRT_2, -SQRT_3),
    (-1.0, -std::f64::consts::SQRT_2, -SQRT_3),
    (SQRT_3, 1.0, std::f64::consts::SQRT_2),
    (-SQRT_3, 1.0, -std::f64::consts::SQRT_2),
    (std::f64::consts::SQRT_2, -SQRT_3, 1.0),
    (-std::f64::consts::SQRT_2, -SQRT_3, -1.0),
];

/// Two hits of one ray closer than this, relative to the solid's size, may be one crossing seen
/// twice: a face with a curved outline takes hits up to 1e-4 of its size beyond its edge
/// (`face_contains_uv`), so a ray passing just inside a rim hits the wall and the cap as well.
/// Such a ray is not counted if another one is clear.
const RIM_HIT_REL: f64 = 1e-3;

/// Classify a point against one solid.
pub fn classify(
    point: Point3,
    ctx: &Context,
    solid: SolidId,
    tol: &Tolerance,
) -> Result<Containment> {
    let faces = faces_of_solid(ctx, solid);
    classify_faces(point, ctx, &faces, tol)
}

/// Classify a point against the solid one closed shell bounds.
pub fn classify_shell(
    point: Point3,
    ctx: &Context,
    faces: &[FaceId],
    tol: &Tolerance,
) -> Result<Containment> {
    classify_faces(point, ctx, faces, tol)
}

/// Classify a point against every solid in a set. A point inside more than one
/// solid is still `Inside`.
pub fn classify_set(
    point: Point3,
    ctx: &Context,
    set: SolidSetId,
    tol: &Tolerance,
) -> Result<Containment> {
    let mut any_inside = false;
    for &solid in &ctx.solid_set(set).solids {
        let faces = faces_of_solid(ctx, solid);
        match classify_faces(point, ctx, &faces, tol)? {
            Containment::OnBoundary => return Ok(Containment::OnBoundary),
            Containment::Inside => any_inside = true,
            Containment::Outside => {}
        }
    }
    Ok(if any_inside {
        Containment::Inside
    } else {
        Containment::Outside
    })
}

pub fn contains_set(point: Point3, ctx: &Context, set: SolidSetId, tol: &Tolerance) -> bool {
    matches!(
        classify_set(point, ctx, set, tol),
        Ok(Containment::Inside) | Ok(Containment::OnBoundary)
    )
}

fn faces_of_solid(ctx: &Context, solid: SolidId) -> Vec<FaceId> {
    let s = ctx.solid(solid);
    let mut faces = Vec::new();
    for sh in std::iter::once(&s.outer).chain(s.inners.iter()) {
        faces.extend(ctx.shell(*sh).faces.iter().copied());
    }
    faces
}

fn bbox_scale(ctx: &Context, faces: &[FaceId]) -> f64 {
    let mut b = crate::linalg::Aabb::empty();
    for &f in faces {
        b = b.union(&ctx.face_bbox(f));
    }
    b.diagonal().max(crate::tolerance::MIN_SCALE)
}

fn classify_faces(
    point: Point3,
    ctx: &Context,
    faces: &[FaceId],
    tol: &Tolerance,
) -> Result<Containment> {
    let scale = bbox_scale(ctx, faces);
    let eps = tol.eps_rel * scale;

    // On-boundary first: plane distance plus uv containment.
    for &f in faces {
        if let Some(d) = distance_to_face_surface(ctx, f, point)
            && d <= eps
            && face_contains_uv(ctx, f, project_uv(ctx, f, point), tol)
        {
            return Ok(Containment::OnBoundary);
        }
    }

    // The verdict of the first ray whose hits are far enough apart to be separate for certain, and
    // clear of their faces' curved edges. A solid with walls thinner than that may have none:
    // then the first ray whose hits are at least apart, or else the first without a double hit.
    let mut doubtful: [Option<Containment>; 2] = [None; 2];
    for dir in RAY_DIRS {
        let d = match (V3::new(dir.0, dir.1, dir.2)).normalize() {
            Some(d) => d,
            None => continue,
        };
        let mut hits: Vec<Point3> = Vec::new();
        let mut nearest = f64::INFINITY;
        let mut at_edge = false;
        for &f in faces {
            for h in ray_face(ctx, f, point, d) {
                for p in &hits {
                    nearest = nearest.min(p.distance(h.point));
                }
                hits.push(h.point);
                at_edge = at_edge || hit_is_near_curved_edge(ctx, f, h.uv);
            }
            if nearest <= eps {
                break;
            }
        }
        if nearest <= eps {
            continue;
        }
        let verdict = if hits.len().is_multiple_of(2) {
            Containment::Outside
        } else {
            Containment::Inside
        };
        let apart = nearest > RIM_HIT_REL * scale;
        if apart && !at_edge {
            return Ok(verdict);
        }
        doubtful[usize::from(!apart)].get_or_insert(verdict);
    }
    if let Some(verdict) = doubtful[0].or(doubtful[1]) {
        return Ok(verdict);
    }
    Err(JefScadError::Degenerate(
        "pis: no non-degenerate ray".into(),
    ))
}

fn project_uv(ctx: &Context, f: FaceId, p: Point3) -> crate::linalg::Point2 {
    use crate::linalg::Point2;
    let face = ctx.face(f);
    match ctx.surface(face.surface) {
        crate::geom::Surface::Plane(pl) => {
            Point2::new((p - pl.p0).dot(pl.u_dir), (p - pl.p0).dot(pl.v_dir))
        }
        crate::geom::Surface::Extrusion(e) => {
            let h = (p - e.origin).dot(e.dir);
            Point2::new(0.0, h)
        }
        crate::geom::Surface::Cylinder(cyl) => {
            let local = p - cyl.p0;
            let v = local.dot(cyl.axis);
            let radial = local - cyl.axis * v;
            let u = if radial.dot(cyl.ref_dir) >= 0.0 {
                radial
                    .dot(cyl.axis.cross(cyl.ref_dir))
                    .atan2(radial.dot(cyl.ref_dir))
            } else {
                std::f64::consts::PI
                    + (-radial)
                        .dot(cyl.axis.cross(cyl.ref_dir))
                        .atan2(-radial.dot(cyl.ref_dir))
            };
            Point2::new(u.rem_euclid(2.0 * std::f64::consts::PI), v)
        }
        crate::geom::Surface::Cone(cone) => {
            let local = p - cone.apex;
            let v = local.dot(cone.axis);
            let radial = local - cone.axis * v;
            let u = if radial.dot(cone.ref_dir) >= 0.0 {
                radial
                    .dot(cone.axis.cross(cone.ref_dir))
                    .atan2(radial.dot(cone.ref_dir))
            } else {
                std::f64::consts::PI
                    + (-radial)
                        .dot(cone.axis.cross(cone.ref_dir))
                        .atan2(-radial.dot(cone.ref_dir))
            };
            Point2::new(u.rem_euclid(2.0 * std::f64::consts::PI), v)
        }
        crate::geom::Surface::Sphere(sph) => {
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
            Point2::new(u.rem_euclid(2.0 * std::f64::consts::PI), v)
        }
        crate::geom::Surface::Torus(t) => crate::geom::Surface::Torus(*t)
            .project_uv(p)
            .unwrap_or(Point2::new(0.0, 0.0)),
        crate::geom::Surface::Nurbs(n) => n.project_uv(p).unwrap_or(Point2::new(0.0, 0.0)),
    }
}

fn distance_to_face_surface(ctx: &Context, f: FaceId, p: Point3) -> Option<f64> {
    let face = ctx.face(f);
    match ctx.surface(face.surface) {
        crate::geom::Surface::Plane(pl) => Some((p - pl.p0).dot(pl.normal()).abs()),
        crate::geom::Surface::Cylinder(cyl) => {
            let local = p - cyl.p0;
            let along = local.dot(cyl.axis);
            let radial = local - cyl.axis * along;
            let dist_to_axis = radial.length();
            Some((dist_to_axis - cyl.radius).abs())
        }
        crate::geom::Surface::Cone(cone) => {
            let local = p - cone.apex;
            let along = local.dot(cone.axis);
            let radial = local - cone.axis * along;
            let dist_to_axis = radial.length();
            let expected_radius = along * cone.half_angle.tan();
            Some((dist_to_axis - expected_radius).abs())
        }
        crate::geom::Surface::Sphere(sph) => Some(((p - sph.center).length() - sph.radius).abs()),
        crate::geom::Surface::Torus(t) => {
            let local = p - t.center;
            let h = local.dot(t.axis);
            let rho = (local - t.axis * h).length();
            Some((((rho - t.major_radius).powi(2) + h * h).sqrt() - t.minor_radius).abs())
        }
        crate::geom::Surface::Nurbs(n) => Some(n.approx_distance(p).abs()),
        crate::geom::Surface::Extrusion(_) => None,
    }
}

/// Convenience for selection: outward normal at a face sample.
pub fn normal_at(ctx: &Context, f: FaceId, u: f64, v: f64) -> Option<Point3> {
    face_outward_normal(ctx, f, u, v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep::{Context, SolidSetId};
    use crate::compiler::{build_cone_exact, build_cylinder_exact, build_sphere_exact};
    use crate::geom::Surface;
    use crate::linalg::Mat4;
    use crate::tolerance::Tolerance;

    fn classify_point(ctx: &Context, set: SolidSetId, p: Point3) -> Containment {
        classify_set(p, ctx, set, &ctx.tolerance).unwrap()
    }

    fn face_of(ctx: &Context, set: SolidSetId, want: &str) -> FaceId {
        ctx.faces_of_set(set)
            .into_iter()
            .find(|&f| ctx.surface(ctx.face(f).surface).type_name() == want)
            .unwrap_or_else(|| panic!("no {want} face"))
    }

    #[test]
    fn cylinder_pis_inside_outside_boundary() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cylinder_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        assert_eq!(
            classify_point(&ctx, set, Point3::new(0.0, 0.0, 5.0)),
            Containment::Inside
        );
        assert_eq!(
            classify_point(&ctx, set, Point3::new(10.0, 0.0, 5.0)),
            Containment::Outside
        );
        assert_eq!(
            classify_point(&ctx, set, Point3::new(0.0, 3.0, 5.0)),
            Containment::OnBoundary
        );
        let f = face_of(&ctx, set, "cylinder");
        let p = Point3::new(0.0, 3.0, 5.0);
        let uv = project_uv(&ctx, f, p);
        assert!((uv.u - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        assert!((uv.v - 5.0).abs() < 1e-9);
        assert!(distance_to_face_surface(&ctx, f, p).unwrap() < 1e-9);
    }

    #[test]
    fn cone_pis_inside_outside_boundary() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_cone_exact(&mut ctx, 3.0, 10.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        assert_eq!(
            classify_point(&ctx, set, Point3::new(0.0, 0.0, 5.0)),
            Containment::Inside
        );
        assert_eq!(
            classify_point(&ctx, set, Point3::new(10.0, 0.0, 5.0)),
            Containment::Outside
        );
        assert_eq!(
            classify_point(&ctx, set, Point3::new(0.0, -1.5, 5.0)),
            Containment::OnBoundary
        );
        let f = face_of(&ctx, set, "cone");
        let p = Point3::new(0.0, -1.5, 5.0);
        let uv = project_uv(&ctx, f, p);
        assert!((uv.u - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        assert!((uv.v - 5.0).abs() < 1e-9);
        assert!(distance_to_face_surface(&ctx, f, p).unwrap() < 1e-9);
    }

    #[test]
    fn sphere_pis_inside_outside_boundary() {
        let mut ctx = Context::new(Tolerance::default());
        let set = build_sphere_exact(&mut ctx, 5.0, Mat4::identity()).unwrap();
        ctx.rebuild_indices();
        assert_eq!(
            classify_point(&ctx, set, Point3::new(0.0, 0.0, 0.0)),
            Containment::Inside
        );
        assert_eq!(
            classify_point(&ctx, set, Point3::new(10.0, 0.0, 0.0)),
            Containment::Outside
        );
        assert_eq!(
            classify_point(&ctx, set, Point3::new(0.0, 3.0, 4.0)),
            Containment::OnBoundary
        );
        let f = face_of(&ctx, set, "sphere");
        let p = Point3::new(0.0, 3.0, 4.0);
        let uv = project_uv(&ctx, f, p);
        assert!((uv.u - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        assert!((uv.v - 0.8_f64.asin()).abs() < 1e-9);
        assert!(distance_to_face_surface(&ctx, f, p).unwrap() < 1e-9);
        let _ = Surface::Plane(crate::geom::Plane {
            p0: Point3::ZERO,
            u_dir: Point3::new(1.0, 0.0, 0.0),
            v_dir: Point3::new(0.0, 1.0, 0.0),
        });
    }
}
