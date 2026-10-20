//! Curved-curved numeric SSI (`spec/geometry.md` §6.1).
//!
//! The marcher works in 3D by arc length and corrects every step by Newton
//! against both surfaces. Nodes are cached at creation, so a curve evaluates
//! deterministically from its nearest cached node.

use crate::error::{JefscadError, Result};
use crate::geom::Surface;
use crate::linalg::Point3;
use crate::tolerance::Tolerance;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumericNode {
    pub t: f64,
    pub point: Point3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NumericCurve {
    pub surface_a: Surface,
    pub surface_b: Surface,
    pub seed: Point3,
    pub closed: bool,
    pub nodes: Vec<NumericNode>,
}

impl NumericCurve {
    /// Arc-length parameter of the cached nodes.
    pub fn eval(&self, t: f64) -> Point3 {
        if self.nodes.is_empty() {
            return self.seed;
        }
        if t <= self.nodes[0].t {
            return self.nodes[0].point;
        }
        let last = self.nodes.last().expect("non-empty");
        if t >= last.t {
            return last.point;
        }
        let i = self
            .nodes
            .partition_point(|n| n.t <= t)
            .saturating_sub(1)
            .min(self.nodes.len() - 2);
        let a = self.nodes[i];
        let b = self.nodes[i + 1];
        let f = if (b.t - a.t).abs() > 0.0 {
            (t - a.t) / (b.t - a.t)
        } else {
            0.0
        };
        a.point.lerp(b.point, f)
    }

    /// Largest residual of the cached nodes against either surface.
    pub fn max_residual(&self) -> f64 {
        self.nodes
            .iter()
            .filter_map(|n| {
                let (_, ra) = closest_and_normal(&self.surface_a, n.point)?;
                let (_, rb) = closest_and_normal(&self.surface_b, n.point)?;
                Some(ra.abs().max(rb.abs()))
            })
            .fold(0.0, f64::max)
    }
}

/// March the intersection of two surfaces starting from a point on both.
///
/// `seed_dir` fixes the initial direction; it is used verbatim up to sign.
pub fn march(
    surface_a: Surface,
    surface_b: Surface,
    seed: Point3,
    seed_dir: Point3,
    step: f64,
    max_steps: usize,
    tol: &Tolerance,
) -> Result<NumericCurve> {
    let scale = seed.length().max(1.0);
    let step = if step > 0.0 { step } else { 0.05 * scale };
    let eps = tol.eps_rel * scale;
    let (na, ra) = closest_and_normal(&surface_a, seed).ok_or(JefscadError::Unsupported(
        "numeric SSI: unsupported surface A".into(),
    ))?;
    let (nb, rb) = closest_and_normal(&surface_b, seed).ok_or(JefscadError::Unsupported(
        "numeric SSI: unsupported surface B".into(),
    ))?;
    if ra.abs() > 1e-3 * scale || rb.abs() > 1e-3 * scale {
        return Err(JefscadError::Unsupported(
            "numeric SSI: seed is not on both surfaces".into(),
        ));
    }
    let tangent = na.cross(nb);
    if tangent.length() <= tol.eps_rel {
        return Err(JefscadError::Degenerate(
            "numeric SSI: tangent undefined at the seed".into(),
        ));
    }

    let mut p = seed;
    correct(&surface_a, &surface_b, &mut p, eps, tol)?;
    let mut nodes = vec![NumericNode { t: 0.0, point: p }];
    let mut s = 0.0;
    let mut closed = false;

    for i in 1..=max_steps {
        let (na, _) = closest_and_normal(&surface_a, p).ok_or(JefscadError::Unsupported(
            "numeric SSI: unsupported surface A".into(),
        ))?;
        let (nb, _) = closest_and_normal(&surface_b, p).ok_or(JefscadError::Unsupported(
            "numeric SSI: unsupported surface B".into(),
        ))?;
        let cross = na.cross(nb);
        if cross.length() <= tol.eps_rel {
            return Err(JefscadError::Degenerate(
                "numeric SSI: surfaces are tangent along the march".into(),
            ));
        }
        let mut dir = cross.normalize().expect("non-zero cross");
        if i == 1 && seed_dir.length() > 0.0 && dir.dot(seed_dir) < 0.0 {
            dir = -dir;
        }
        let mut next = p + dir * step;
        correct(&surface_a, &surface_b, &mut next, eps, tol)?;
        let ds = next.distance(p);
        if ds <= eps {
            return Err(JefscadError::Degenerate(
                "numeric SSI: march stalled".into(),
            ));
        }
        s += ds;
        nodes.push(NumericNode { t: s, point: next });
        p = next;
        if i >= 6 && p.distance(seed) <= step * 0.5 {
            closed = true;
            nodes.pop();
            break;
        }
    }

    Ok(NumericCurve {
        surface_a,
        surface_b,
        seed,
        closed,
        nodes,
    })
}

fn correct(
    surface_a: &Surface,
    surface_b: &Surface,
    p: &mut Point3,
    eps: f64,
    tol: &Tolerance,
) -> Result<()> {
    for _ in 0..30 {
        let (na, ra) = closest_and_normal(surface_a, *p).ok_or(JefscadError::Unsupported(
            "numeric SSI: unsupported surface A".into(),
        ))?;
        let (nb, rb) = closest_and_normal(surface_b, *p).ok_or(JefscadError::Unsupported(
            "numeric SSI: unsupported surface B".into(),
        ))?;
        if ra.abs() <= eps && rb.abs() <= eps {
            return Ok(());
        }
        let tangent = na.cross(nb);
        if tangent.length() <= tol.eps_rel {
            return Err(JefscadError::Degenerate(
                "numeric SSI: tangent undefined during correction".into(),
            ));
        }
        let dp = solve3(
            [na, nb, tangent.normalize().expect("non-zero cross")],
            [-ra, -rb, 0.0],
        )
        .ok_or_else(|| {
            JefscadError::Degenerate("numeric SSI: singular correction system".into())
        })?;
        *p += dp;
    }
    Err(JefscadError::Degenerate(
        "numeric SSI: correction did not converge".into(),
    ))
}

/// Closest-on-surface point and the signed normal distance, for the surfaces
/// the numeric marcher supports. `None` is a clean `Unsupported`.
fn closest_and_normal(surface: &Surface, p: Point3) -> Option<(Point3, f64)> {
    match surface {
        Surface::Plane(pl) => {
            let n = pl.normal();
            Some((n, (p - pl.p0).dot(n)))
        }
        Surface::Cylinder(c) => {
            let local = p - c.p0;
            let along = local.dot(c.axis);
            let radial = local - c.axis * along;
            let len = radial.length();
            let n = radial.normalize()?;
            Some((n, len - c.radius))
        }
        Surface::Cone(c) => {
            let local = p - c.apex;
            let along = local.dot(c.axis);
            let radial = local - c.axis * along;
            let len = radial.length();
            let radial_dir = radial.normalize().unwrap_or(c.ref_dir);
            let k = c.half_angle.tan();
            let n = (radial_dir - c.axis * k).normalize()?;
            let residual = (len - k * along) / (1.0 + k * k).sqrt();
            Some((n, residual))
        }
        Surface::Sphere(s) => {
            let local = p - s.center;
            let len = local.length();
            let n = local.normalize()?;
            Some((n, len - s.radius))
        }
        Surface::Extrusion(_) => None,
    }
}

/// Solve the 3x3 system `rows * x = rhs` by Cramer's rule.
fn solve3(rows: [Point3; 3], rhs: [f64; 3]) -> Option<Point3> {
    let [a, b, c] = rows;
    let det = a.dot(b.cross(c));
    if det.abs() <= 1e-14 {
        return None;
    }
    // Cramer's rule for a matrix whose *rows* are a, b, c.
    let num = b.cross(c) * rhs[0] + c.cross(a) * rhs[1] + a.cross(b) * rhs[2];
    Some(num * (1.0 / det))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Cylinder;

    fn crossing_spheres() -> (Surface, Surface) {
        (
            Surface::Sphere(crate::geom::Sphere {
                center: Point3::ZERO,
                axis: Point3::new(0.0, 0.0, 1.0),
                ref_dir: Point3::new(1.0, 0.0, 0.0),
                radius: 5.0,
            }),
            Surface::Sphere(crate::geom::Sphere {
                center: Point3::new(3.0, 0.0, 0.0),
                axis: Point3::new(0.0, 0.0, 1.0),
                ref_dir: Point3::new(1.0, 0.0, 0.0),
                radius: 4.0,
            }),
        )
    }

    #[test]
    fn sphere_sphere_march_is_closed_and_on_both_surfaces() {
        let (a, b) = crossing_spheres();
        let curve = march(
            a,
            b,
            Point3::new(3.0, 4.0, 0.0),
            Point3::new(0.0, 0.0, 1.0),
            0.05,
            800,
            &Tolerance::default(),
        )
        .unwrap();
        if !curve.closed {
            let last = curve.nodes.last().unwrap();
            eprintln!(
                "not closed {} last={:?} d={}",
                curve.nodes.len(),
                last.point,
                last.point.distance(curve.seed)
            );
        }
        assert!(curve.closed, "sphere-sphere circle should close");
        assert!(curve.nodes.len() > 8);
        assert!(curve.max_residual() < 1e-7);
    }

    #[test]
    fn march_is_deterministic() {
        let (a, b) = crossing_spheres();
        let one = march(
            a,
            b,
            Point3::new(3.0, 4.0, 0.0),
            Point3::new(0.0, 0.0, 1.0),
            0.05,
            800,
            &Tolerance::default(),
        )
        .unwrap();
        let two = march(
            a,
            b,
            Point3::new(3.0, 4.0, 0.0),
            Point3::new(0.0, 0.0, 1.0),
            0.05,
            800,
            &Tolerance::default(),
        )
        .unwrap();
        assert_eq!(one.nodes.len(), two.nodes.len());
        for (x, y) in one.nodes.iter().zip(two.nodes.iter()) {
            assert!(x.point.distance(y.point) < 1e-12);
        }
    }

    #[test]
    fn tangent_surfaces_are_a_degeneracy() {
        let cyl = Surface::Cylinder(Cylinder {
            p0: Point3::ZERO,
            axis: Point3::new(0.0, 0.0, 1.0),
            ref_dir: Point3::new(1.0, 0.0, 0.0),
            radius: 1.0,
        });
        let err = march(
            cyl,
            cyl,
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
            0.05,
            20,
            &Tolerance::default(),
        )
        .unwrap_err();
        assert!(matches!(err, crate::error::JefscadError::Degenerate(_)));
    }

    #[test]
    fn seed_off_surface_is_rejected() {
        let (a, b) = crossing_spheres();
        let err = march(
            a,
            b,
            Point3::new(9.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
            0.05,
            20,
            &Tolerance::default(),
        )
        .unwrap_err();
        assert!(matches!(err, crate::error::JefscadError::Unsupported(_)));
    }

    #[test]
    fn numeric_nodes_project_onto_both_surfaces() {
        let (a, b) = crossing_spheres();
        let curve = march(
            a,
            b,
            Point3::new(3.0, 4.0, 0.0),
            Point3::new(0.0, 0.0, 1.0),
            0.05,
            800,
            &Tolerance::default(),
        )
        .unwrap();
        let pa = crate::geom::ProjectSurface::from_surface(&a).unwrap();
        let pb = crate::geom::ProjectSurface::from_surface(&b).unwrap();
        for node in &curve.nodes {
            for proj in [pa, pb] {
                let uv = proj.project_uv(node.point).unwrap();
                let q = match proj {
                    crate::geom::ProjectSurface::Sphere(s) => {
                        s.center
                            + s.ref_dir * (s.radius * uv.v.cos() * uv.u.cos())
                            + s.axis.cross(s.ref_dir) * (s.radius * uv.v.cos() * uv.u.sin())
                            + s.axis * (s.radius * uv.v.sin())
                    }
                    _ => unreachable!(),
                };
                assert!(q.distance(node.point) < 1e-7);
            }
        }
    }
}
