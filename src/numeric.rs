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
    /// Append the seed as the final node so a closed loop has a complete
    /// arc-length domain for splitting.
    pub fn close_curve(&self) -> Self {
        let mut out = self.clone();
        if !out.closed {
            return out;
        }
        if let Some(last) = out.nodes.last().copied() {
            let gap = last.point.distance(out.seed);
            if gap > 1e-15 {
                out.nodes.push(NumericNode {
                    t: last.t + gap,
                    point: out.seed,
                });
            }
        }
        out
    }

    pub fn domain(&self) -> (f64, f64) {
        match self.nodes.last() {
            Some(n) => (0.0, n.t),
            None => (0.0, 0.0),
        }
    }

    pub fn reversed(&self) -> Self {
        let total = self.domain().1;
        let mut nodes: Vec<NumericNode> = self
            .nodes
            .iter()
            .rev()
            .map(|n| NumericNode {
                t: total - n.t,
                point: n.point,
            })
            .collect();
        if nodes.is_empty() {
            nodes.push(NumericNode {
                t: 0.0,
                point: self.seed,
            });
        }
        Self {
            surface_a: self.surface_a,
            surface_b: self.surface_b,
            seed: nodes[0].point,
            closed: self.closed,
            nodes,
        }
    }

    /// Restrict to a fractional arc-length interval and re-time the result to
    /// start at zero. Endpoints are evaluated from the cached curve.
    pub fn subcurve(&self, a: f64, b: f64) -> Self {
        let (t0, t1) = self.domain();
        let ta = t0 + (t1 - t0) * a.min(b);
        let tb = t0 + (t1 - t0) * a.max(b);
        let mut nodes = Vec::new();
        nodes.push(NumericNode {
            t: 0.0,
            point: self.eval(ta),
        });
        for n in &self.nodes {
            if n.t > ta && n.t < tb {
                nodes.push(NumericNode {
                    t: n.t - ta,
                    point: n.point,
                });
            }
        }
        let end = NumericNode {
            t: tb - ta,
            point: self.eval(tb),
        };
        if nodes
            .last()
            .map(|n| n.point.distance(end.point) > 1e-15)
            .unwrap_or(true)
        {
            nodes.push(end);
        }
        Self {
            surface_a: self.surface_a,
            surface_b: self.surface_b,
            seed: nodes[0].point,
            closed: false,
            nodes,
        }
    }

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
        let mut q = a.point.lerp(b.point, f);
        // The cached nodes are on both surfaces, but a chord point between them
        // is not. Correct locally so eval(t) is on the exact intersection and
        // its pcurve projection round-trips.
        let scale = feature_scale(&self.surface_a, &self.surface_b, q);
        let tol = Tolerance::default();
        let eps = tol.eps_rel * scale * 1e-3;
        let _ = correct(&self.surface_a, &self.surface_b, &mut q, eps, &tol);
        q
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

/// Signed distance from `p` to a supported surface, using the same normal
/// convention as the marcher. `None` is a clean unsupported surface.
/// Length scale for the tolerances and step of a surface-surface march: the
/// larger of the point's distance from the origin and the surfaces' own size
/// (cylinder/sphere radius, cone slant distance to the apex, extrusion height).
/// It replaces `p.length().max(1.0)`: that floor of 1 meant a model a few
/// thousandths across was marched with steps 10x its radius, and nothing in the
/// surfaces told the marcher how big they were when they sit near the origin.
pub fn feature_scale(a: &Surface, b: &Surface, p: Point3) -> f64 {
    let size = |s: &Surface| match s {
        Surface::Plane(_) => 0.0,
        Surface::Extrusion(e) => e.height.abs(),
        Surface::Cylinder(c) => c.radius.abs(),
        Surface::Cone(c) => (p - c.apex).length(),
        Surface::Sphere(sp) => sp.radius.abs(),
        Surface::Torus(t) => t.major_radius + t.minor_radius,
        Surface::Nurbs(n) => n.scale_at(p),
    };
    p.length()
        .max(size(a))
        .max(size(b))
        .max(crate::tolerance::MIN_SCALE)
}

pub fn signed_distance(surface: &Surface, p: Point3) -> Option<f64> {
    closest_and_normal(surface, p).map(|(_, d)| d)
}

/// Unit normal at the closest point on a supported surface.
pub fn normal_at(surface: &Surface, p: Point3) -> Option<Point3> {
    closest_and_normal(surface, p).map(|(n, _)| n)
}

/// Newton-correct a point onto both surfaces. Used after seed bisection.
pub fn correct_point(
    surface_a: Surface,
    surface_b: Surface,
    p: Point3,
    tol: &Tolerance,
) -> Result<Point3> {
    let scale = feature_scale(&surface_a, &surface_b, p);
    let eps = tol.eps_rel * scale;
    let mut q = p;
    correct(&surface_a, &surface_b, &mut q, eps, tol)?;
    Ok(q)
}

/// Project `p` onto the intersection of two surfaces with the marcher's own
/// Newton correction (each step moves orthogonally to the curve's tangent),
/// converged to `eps`. `None` where the correction is degenerate: the normals
/// are parallel there, or it does not converge.
pub fn project_onto_intersection(
    surface_a: &Surface,
    surface_b: &Surface,
    p: Point3,
    eps: f64,
) -> Option<Point3> {
    let mut q = p;
    correct(surface_a, surface_b, &mut q, eps, &Tolerance::default()).ok()?;
    Some(q)
}

/// Trace a branch until the surface normals become aligned (the SSI tangent
/// vanishes), returning the partial curve and the last well-defined branch
/// tangent. Used for degree-4 crossings (e.g. the Steinmetz vertices).
pub struct SingularTrace {
    pub curve: NumericCurve,
    pub tangent: Point3,
}

pub fn march_to_singular(
    surface_a: Surface,
    surface_b: Surface,
    seed: Point3,
    seed_dir: Point3,
    step: f64,
    max_steps: usize,
    tol: &Tolerance,
) -> Result<SingularTrace> {
    let scale = feature_scale(&surface_a, &surface_b, seed);
    let step = if step > 0.0 { step } else { 0.05 * scale };
    let eps = tol.eps_rel * scale * 1e-3;
    // `cross` is |n_a x n_b| of unit normals: dimensionless, so is its tolerance.
    let singular_tol = 0.01;
    let mut p = seed;
    correct(&surface_a, &surface_b, &mut p, eps, tol)?;
    let mut nodes = vec![NumericNode { t: 0.0, point: p }];
    let mut s = 0.0;
    let mut last_dir = seed_dir.normalize().unwrap_or(Point3::new(1.0, 0.0, 0.0));
    for i in 1..=max_steps {
        let (na, _) = closest_and_normal(&surface_a, p).ok_or(JefscadError::Unsupported(
            "numeric SSI: unsupported surface A".into(),
        ))?;
        let (nb, _) = closest_and_normal(&surface_b, p).ok_or(JefscadError::Unsupported(
            "numeric SSI: unsupported surface B".into(),
        ))?;
        let cross = na.cross(nb);
        if cross.length() <= singular_tol && i > 1 {
            return Ok(SingularTrace {
                curve: NumericCurve {
                    surface_a,
                    surface_b,
                    seed,
                    closed: false,
                    nodes,
                },
                tangent: last_dir,
            });
        }
        let mut dir = cross.normalize().ok_or_else(|| {
            JefscadError::Degenerate("numeric SSI: tangent undefined before singular stop".into())
        })?;
        let flip = (i == 1 && dir.dot(seed_dir) < 0.0) || (i > 1 && dir.dot(last_dir) < 0.0);
        if flip {
            dir = -dir;
        }
        last_dir = dir;
        let mut next = p + dir * step;
        correct(&surface_a, &surface_b, &mut next, eps, tol)?;
        let ds = next.distance(p);
        if ds <= eps {
            return Err(JefscadError::Degenerate(
                "numeric SSI: march stalled before singular stop".into(),
            ));
        }
        s += ds;
        nodes.push(NumericNode { t: s, point: next });
        p = next;
    }
    Err(JefscadError::Degenerate(
        "numeric SSI: no singular stop before step limit".into(),
    ))
}

/// Continue one branch across a singular crossing using its own tangent.
/// The point is Newton-corrected back to both surfaces at a tolerance well
/// below the kernel tolerance.
pub fn continue_from(
    surface_a: Surface,
    surface_b: Surface,
    p: Point3,
    tangent: Point3,
    delta: f64,
    tol: &Tolerance,
) -> Result<Point3> {
    let dir = tangent
        .normalize()
        .ok_or_else(|| JefscadError::Degenerate("branch continuation: zero tangent".into()))?;
    let scale = feature_scale(&surface_a, &surface_b, p);
    let eps = tol.eps_rel * scale * 1e-3;
    let mut q = p + dir * delta;
    correct(&surface_a, &surface_b, &mut q, eps, tol)?;
    Ok(q)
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
    let scale = feature_scale(&surface_a, &surface_b, seed);
    // The node spacing is canonical, not caller-chosen: the same seed/surfaces
    // must produce the same cached curve regardless of the requested step.
    let _requested_step = step;
    let step = 0.01 * scale;
    let eps = tol.eps_rel * scale * 1e-3;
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
    let mut last_dir: Option<Point3> = None;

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
        let flip = (i == 1 && seed_dir.length() > 0.0 && dir.dot(seed_dir) < 0.0)
            || (i > 1 && last_dir.is_some_and(|prev| dir.dot(prev) < 0.0));
        if flip {
            dir = -dir;
        }
        last_dir = Some(dir);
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

/// March one segment clipped to two face domains. The returned curve is open
/// when it exits either domain or closed when it returns to the seed. The
/// endpoint is bisected onto the boundary and Newton-corrected.
pub fn march_segment<FA, FB>(
    surface_a: Surface,
    surface_b: Surface,
    seed: Point3,
    seed_dir: Point3,
    step: f64,
    max_steps: usize,
    tol: &Tolerance,
    inside_a: FA,
    inside_b: FB,
) -> Result<NumericCurve>
where
    FA: Fn(Point3) -> bool,
    FB: Fn(Point3) -> bool,
{
    let inside = |p: Point3| inside_a(p) && inside_b(p);
    let scale = feature_scale(&surface_a, &surface_b, seed);
    let _requested_step = step;
    let step = 0.01 * scale;
    let eps = tol.eps_rel * scale * 1e-3;
    let mut p = seed;
    correct(&surface_a, &surface_b, &mut p, eps, tol)?;
    if !inside(p) {
        return Err(JefscadError::Unsupported(
            "numeric SSI: seed is outside the face domains".into(),
        ));
    }
    let (na, _) = closest_and_normal(&surface_a, p).ok_or(JefscadError::Unsupported(
        "numeric SSI: unsupported surface A".into(),
    ))?;
    let (nb, _) = closest_and_normal(&surface_b, p).ok_or(JefscadError::Unsupported(
        "numeric SSI: unsupported surface B".into(),
    ))?;
    let cross = na.cross(nb);
    if cross.length() <= tol.eps_rel {
        return Err(JefscadError::Degenerate(
            "numeric SSI: tangent undefined at the seed".into(),
        ));
    }
    let mut nodes = vec![NumericNode { t: 0.0, point: p }];
    let mut s = 0.0;
    let mut closed = false;
    let mut last_dir: Option<Point3> = None;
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
        let flip = (i == 1 && seed_dir.length() > 0.0 && dir.dot(seed_dir) < 0.0)
            || (i > 1 && last_dir.is_some_and(|prev| dir.dot(prev) < 0.0));
        if flip {
            dir = -dir;
        }
        last_dir = Some(dir);
        let mut next = p + dir * step;
        correct(&surface_a, &surface_b, &mut next, eps, tol)?;
        if !inside(next) {
            // Bisect the last inside/outside pair, correcting every midpoint.
            let mut lo = p;
            let mut hi = next;
            for _ in 0..60 {
                let mut mid = lo.lerp(hi, 0.5);
                let _ = correct(&surface_a, &surface_b, &mut mid, eps, tol);
                if inside(mid) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let mut edge = lo;
            let _ = correct(&surface_a, &surface_b, &mut edge, eps, tol);
            let ds = edge.distance(p);
            if ds > eps {
                s += ds;
                nodes.push(NumericNode { t: s, point: edge });
            }
            break;
        }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarchStop {
    /// Returned to the seed after at least one full turn.
    Closed,
    /// Left either face domain.
    Boundary,
    /// Approached a point where the two surface normals are parallel.
    Singular,
}

#[derive(Clone, Debug)]
pub struct BranchTrace {
    pub curve: NumericCurve,
    pub stop: MarchStop,
    /// Last well-defined branch tangent, pointing in the march direction.
    pub tangent: Point3,
    /// `|normal_a x normal_b|` at the stop.
    pub cross: f64,
}

/// March one branch of the intersection in a single direction.
///
/// Unlike `march_segment`, this tolerates a singular crossing: as the normal
/// cross product collapses it backtracks the step so the terminal point stays
/// on a well-conditioned part of the branch. The returned tangent is the
/// direction of the branch at that terminal point.
pub fn march_branch<FA, FB>(
    surface_a: Surface,
    surface_b: Surface,
    seed: Point3,
    seed_dir: Point3,
    _requested_step: f64,
    max_steps: usize,
    tol: &Tolerance,
    inside_a: FA,
    inside_b: FB,
) -> Result<BranchTrace>
where
    FA: Fn(Point3) -> bool,
    FB: Fn(Point3) -> bool,
{
    let inside = |p: Point3| inside_a(p) && inside_b(p);
    let scale = feature_scale(&surface_a, &surface_b, seed);
    let step = 0.01 * scale;
    let eps = tol.eps_rel * scale * 1e-3;
    // Compared with |n_a x n_b| (unit normals): dimensionless thresholds. They
    // used to be multiplied by the length scale, which made singular crossings
    // undetectable for small models and everything "near singular" for large ones.
    let singular_stop = 1e-6;
    let adapt_threshold = 0.05;
    let min_step = 1e-9 * scale;

    let mut p = seed;
    correct(&surface_a, &surface_b, &mut p, eps, tol)?;
    if !inside(p) {
        return Err(JefscadError::Unsupported(
            "numeric SSI: branch seed is outside the face domains".into(),
        ));
    }
    // A cone's apex that lies on the other surface is a point of the section where
    // the cone has no normal: the march can't correct onto it, so a branch that
    // reaches it ends there (a vertex of the cone's faces), as at a face boundary.
    let apex = apex_on_other(&surface_a, &surface_b, scale);
    let finish_at_apex = |mut nodes: Vec<NumericNode>, s: f64, p: Point3, dir: Point3| {
        let a = apex.expect("apex");
        nodes.push(NumericNode {
            t: s + p.distance(a),
            point: a,
        });
        BranchTrace {
            curve: NumericCurve {
                surface_a,
                surface_b,
                seed,
                closed: false,
                nodes,
            },
            stop: MarchStop::Boundary,
            tangent: (a - p).normalize().unwrap_or(dir),
            cross: 1.0,
        }
    };
    let mut nodes = vec![NumericNode { t: 0.0, point: p }];
    let mut s = 0.0;
    let mut last_dir: Option<Point3> = seed_dir.normalize();
    let mut current_step = step;
    let mut prev_cross: Option<f64> = None;
    let mut prev_ds = 0.0;

    for i in 1..=max_steps {
        let (na, _) = closest_and_normal(&surface_a, p).ok_or(JefscadError::Unsupported(
            "numeric SSI: unsupported surface A".into(),
        ))?;
        let (nb, _) = closest_and_normal(&surface_b, p).ok_or(JefscadError::Unsupported(
            "numeric SSI: unsupported surface B".into(),
        ))?;
        let cross = na.cross(nb);
        let cross_len = cross.length();
        let tangent =
            last_dir.unwrap_or_else(|| cross.normalize().unwrap_or(Point3::new(1.0, 0.0, 0.0)));
        if cross_len <= singular_stop {
            return Ok(BranchTrace {
                curve: NumericCurve {
                    surface_a,
                    surface_b,
                    seed,
                    closed: false,
                    nodes,
                },
                stop: MarchStop::Singular,
                tangent,
                cross: cross_len,
            });
        }
        let mut dir = cross.normalize().expect("non-zero cross");
        let flip = (i == 1 && seed_dir.length() > 0.0 && dir.dot(seed_dir) < 0.0)
            || (i > 1 && last_dir.is_some_and(|prev| dir.dot(prev) < 0.0));
        if flip {
            dir = -dir;
        }
        last_dir = Some(dir);
        if let Some(a) = apex
            && p.distance(a) <= 1.5 * current_step
            && dir.dot(a - p) > 0.0
        {
            return Ok(finish_at_apex(nodes, s, p, dir));
        }

        let near_singular = cross_len < adapt_threshold;
        let slope = match prev_cross {
            Some(pc) if pc > cross_len && prev_ds > 0.0 => Some((pc - cross_len) / prev_ds),
            _ => None,
        };
        let approaching = near_singular && slope.is_some();
        let mut trial_step = current_step;
        if let Some(slope) = slope
            && near_singular
            && slope > 0.0
        {
            // Keep each step well short of the estimated crossing so the march
            // cannot jump over the singular point and continue on the far branch.
            trial_step = trial_step.min(0.25 * cross_len / slope).max(min_step);
        }
        let (next, next_cross) = loop {
            let mut candidate = p + dir * trial_step;
            if let Err(err) = correct(&surface_a, &surface_b, &mut candidate, eps, tol) {
                if apex.is_some_and(|a| p.distance(a) <= 3.0 * step) {
                    return Ok(finish_at_apex(nodes, s, p, dir));
                }
                if near_singular {
                    return Ok(BranchTrace {
                        curve: NumericCurve {
                            surface_a,
                            surface_b,
                            seed,
                            closed: false,
                            nodes,
                        },
                        stop: MarchStop::Singular,
                        tangent: dir,
                        cross: cross_len,
                    });
                }
                return Err(err);
            }
            if !inside(candidate) {
                // Bisect the last inside/outside pair, correcting every midpoint.
                let mut lo = p;
                let mut hi = candidate;
                for _ in 0..60 {
                    let mut mid = lo.lerp(hi, 0.5);
                    let _ = correct(&surface_a, &surface_b, &mut mid, eps, tol);
                    if inside(mid) {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let mut edge = lo;
                let _ = correct(&surface_a, &surface_b, &mut edge, eps, tol);
                let ds = edge.distance(p);
                if ds > eps {
                    s += ds;
                    nodes.push(NumericNode { t: s, point: edge });
                }
                return Ok(BranchTrace {
                    curve: NumericCurve {
                        surface_a,
                        surface_b,
                        seed,
                        closed: false,
                        nodes,
                    },
                    stop: MarchStop::Boundary,
                    tangent: dir,
                    cross: cross_len,
                });
            }
            let (na2, _) = closest_and_normal(&surface_a, candidate).ok_or(
                JefscadError::Unsupported("numeric SSI: unsupported surface A".into()),
            )?;
            let (nb2, _) = closest_and_normal(&surface_b, candidate).ok_or(
                JefscadError::Unsupported("numeric SSI: unsupported surface B".into()),
            )?;
            let candidate_cross = na2.cross(nb2).length();
            if !approaching
                || candidate_cross <= cross_len * 0.999
                || candidate_cross <= singular_stop
            {
                break (candidate, candidate_cross);
            }
            // The cross product grew over the step. At a singular crossing it
            // fell to zero in between (the step jumped it): halve. Near a
            // tangent plane it has a positive minimum instead, a sharp but
            // regular turn of the section (a narrow neck): step through it.
            // Halving there ended the branch as `Singular` short of the neck
            // and joined two ends off the surfaces (backlog, 2026-12-18).
            if min_cross_over_step(&surface_a, &surface_b, p, dir * trial_step, eps, tol)
                .is_some_and(|m| m > singular_stop)
            {
                break (candidate, candidate_cross);
            }
            trial_step *= 0.5;
            if trial_step <= min_step {
                return Ok(BranchTrace {
                    curve: NumericCurve {
                        surface_a,
                        surface_b,
                        seed,
                        closed: false,
                        nodes,
                    },
                    stop: MarchStop::Singular,
                    tangent: dir,
                    cross: cross_len,
                });
            }
        };

        let ds = next.distance(p);
        if ds <= eps {
            return Ok(BranchTrace {
                curve: NumericCurve {
                    surface_a,
                    surface_b,
                    seed,
                    closed: false,
                    nodes,
                },
                stop: MarchStop::Singular,
                tangent: dir,
                cross: next_cross,
            });
        }
        s += ds;
        nodes.push(NumericNode { t: s, point: next });
        prev_cross = Some(cross_len);
        prev_ds = ds;
        p = next;
        current_step = if approaching {
            trial_step.max(min_step)
        } else {
            step
        };
        if i >= 6 && p.distance(seed) <= step * 0.5 {
            nodes.pop();
            return Ok(BranchTrace {
                curve: NumericCurve {
                    surface_a,
                    surface_b,
                    seed,
                    closed: true,
                    nodes,
                },
                stop: MarchStop::Closed,
                tangent: dir,
                cross: next_cross,
            });
        }
    }

    Err(JefscadError::Degenerate(
        "numeric SSI: branch march reached its step limit".into(),
    ))
}

/// The apex of a cone among the two surfaces when it lies on the other one (within
/// `1e-9` of the march's length scale): a point of their section.
fn apex_on_other(a: &Surface, b: &Surface, scale: f64) -> Option<Point3> {
    let on = |s: &Surface, p: Point3| {
        signed_distance(s, p).is_some_and(|d| d.abs() <= APEX_ON_SURFACE_REL * scale)
    };
    // a circular cone's or an elliptic one's (gap 4 run 2)
    for (x, other) in [(a, b), (b, a)] {
        if let Some(apex) = x.cone_apex()
            && on(other, apex)
        {
            return Some(apex);
        }
    }
    None
}

/// Relative distance within which a cone's apex counts as lying on the other surface.
const APEX_ON_SURFACE_REL: f64 = 1e-9;

/// The least `|n_a x n_b|` (unit normals) on the section between `p` and the
/// corrected `p + step`, by a golden-section search over points of the step
/// corrected onto both surfaces. `None` if a correction fails (a singular point
/// is in reach).
fn min_cross_over_step(
    surface_a: &Surface,
    surface_b: &Surface,
    p: Point3,
    step: Point3,
    eps: f64,
    tol: &Tolerance,
) -> Option<f64> {
    let cross_at = |lambda: f64| -> Option<f64> {
        let mut q = p + step * lambda;
        correct(surface_a, surface_b, &mut q, eps, tol).ok()?;
        let (na, _) = closest_and_normal(surface_a, q)?;
        let (nb, _) = closest_and_normal(surface_b, q)?;
        Some(na.cross(nb).length())
    };
    let g = 0.5 * (5.0_f64.sqrt() - 1.0);
    let (mut a, mut b) = (0.0_f64, 1.0_f64);
    let mut c = b - g * (b - a);
    let mut d = a + g * (b - a);
    let (mut fc, mut fd) = (cross_at(c)?, cross_at(d)?);
    // 0.618^48 < 1e-10 of the step
    for _ in 0..48 {
        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = b - g * (b - a);
            fc = cross_at(c)?;
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + g * (b - a);
            fd = cross_at(d)?;
        }
    }
    Some(fc.min(fd))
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
        Surface::Torus(t) => {
            let local = p - t.center;
            let h = local.dot(t.axis);
            let radial = local - t.axis * h;
            let ring = radial.normalize().unwrap_or(t.ref_dir) * t.major_radius;
            let off = local - ring;
            let n = off.normalize()?;
            Some((n, off.length() - t.minor_radius))
        }
        // The ellipsoid: its implicit equation's gradient and first-order distance.
        Surface::Nurbs(e) => Some((e.normal_at(p)?, e.approx_distance(p))),
        Surface::Extrusion(e) => {
            // A straight-profile extrusion is a plane (the tool walls and cube
            // sides).
            if let crate::geom::Profile2::Line(l) = e.profile {
                let p0 = e.point2(l.p0);
                let u = (e.point2(l.p1) - p0).normalize()?;
                let n = u.cross(e.dir).normalize()?;
                return Some((n, (p - p0).dot(n)));
            }
            // A curved wall (gap 1): the sweep of its profile's unbounded curve
            // (a circle, an ellipse, a Bézier continued past its ends) along `dir`.
            // The distance is the cross-section's, since the frame is orthonormal
            // and `dir` is normal to the profile plane.
            let rel = p - e.origin;
            let q = crate::linalg::Point2::new(rel.dot(e.u_dir), rel.dot(e.v_dir));
            let (_, _, n2, d) = e.profile.closest_unbounded(q)?;
            let n = (e.u_dir * n2.u + e.v_dir * n2.v).normalize()?;
            Some((n, d))
        }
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
    use crate::linalg::Point2;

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

    #[test]
    fn numeric_curve_is_a_brep_curve_and_pcurve() {
        use crate::geom::{Curve2, Curve3, NumericPcurve2, ProjectSurface};
        use std::sync::Arc;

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
        let arc = Arc::new(curve.clone());
        let c3 = Curve3::Numeric(arc.clone());
        let (t0, t1) = c3.domain();
        assert!(t1 > t0);
        assert_eq!(c3.type_name(), "numeric");
        for node in curve.nodes.iter().take(8) {
            assert!(c3.eval(node.t).distance(node.point) < 1e-12);
        }
        let bbox = c3.bbox();
        assert!(bbox.contains(Point3::new(3.0, 4.0, 0.0)));
        for surface in [a, b] {
            let proj = ProjectSurface::from_surface(&surface).unwrap();
            let pc = Curve2::Numeric(NumericPcurve2 {
                surface: proj,
                curve: arc.clone(),
                u_shift: 0.0,
            });
            assert_eq!(pc.type_name(), "numeric");
            let t = 0.5 * (t0 + t1);
            let p = c3.eval(t);
            let uv = pc.eval(t);
            let q = match proj {
                ProjectSurface::Sphere(s) => {
                    s.center
                        + s.ref_dir * (s.radius * uv.v.cos() * uv.u.cos())
                        + s.axis.cross(s.ref_dir) * (s.radius * uv.v.cos() * uv.u.sin())
                        + s.axis * (s.radius * uv.v.sin())
                }
                _ => unreachable!(),
            };
            assert!(q.distance(p) < 1e-7);
        }
    }

    #[test]
    fn clipped_march_stops_on_a_domain_boundary() {
        let (a, b) = crossing_spheres();
        let curve = march_segment(
            a,
            b,
            Point3::new(3.0, 4.0, 0.0),
            Point3::new(0.0, 0.0, 1.0),
            0.05,
            800,
            &Tolerance::default(),
            |p| p.y > 0.0,
            |_| true,
        )
        .unwrap();
        assert!(!curve.closed);
        let last = curve.nodes.last().unwrap();
        assert!(last.point.y >= -1e-9);
        assert!(curve.nodes.len() > 8);
        assert!(curve.max_residual() < 1e-7);
    }

    #[test]
    fn eval_is_independent_of_requested_step_count() {
        let (a, b) = crossing_spheres();
        let coarse = march(
            a,
            b,
            Point3::new(3.0, 4.0, 0.0),
            Point3::new(0.0, 0.0, 1.0),
            0.2,
            800,
            &Tolerance::default(),
        )
        .unwrap();
        let fine = march(
            a,
            b,
            Point3::new(3.0, 4.0, 0.0),
            Point3::new(0.0, 0.0, 1.0),
            0.0125,
            800,
            &Tolerance::default(),
        )
        .unwrap();
        assert_eq!(coarse.nodes.len(), fine.nodes.len());
        let total = coarse.domain().1;
        for k in 1..32 {
            let t = total * k as f64 / 32.0;
            assert!(coarse.eval(t).distance(fine.eval(t)) < 1e-12);
        }
    }

    #[test]
    fn eval_is_memoryless() {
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
        let total = curve.domain().1;
        let t = 0.37 * total;
        let first = curve.eval(t);
        for k in 0..100 {
            let _ = curve.eval(total * k as f64 / 100.0);
        }
        assert_eq!(first, curve.eval(t));
    }

    fn steinmetz_cylinders() -> (Surface, Surface) {
        (
            Surface::Cylinder(Cylinder {
                p0: Point3::ZERO,
                axis: Point3::new(0.0, 0.0, 1.0),
                ref_dir: Point3::new(1.0, 0.0, 0.0),
                radius: 1.0,
            }),
            Surface::Cylinder(Cylinder {
                p0: Point3::ZERO,
                axis: Point3::new(1.0, 0.0, 0.0),
                ref_dir: Point3::new(0.0, 1.0, 0.0),
                radius: 1.0,
            }),
        )
    }

    #[test]
    fn branch_march_stops_at_both_steinmetz_crossings() {
        let (a, b) = steinmetz_cylinders();
        let tol = Tolerance::default();
        let seed = Point3::new(0.5, 0.75_f64.sqrt(), 0.5);
        let na = normal_at(&a, seed).unwrap();
        let nb = normal_at(&b, seed).unwrap();
        let dir = na.cross(nb).normalize().unwrap();
        let mut stops = Vec::new();
        for d in [dir, -dir] {
            let trace = march_branch(a, b, seed, d, 0.01, 5000, &tol, |_| true, |_| true).unwrap();
            assert_eq!(trace.stop, MarchStop::Singular);
            assert!(trace.curve.max_residual() < 1e-7);
            let end = trace.curve.nodes.last().unwrap().point;
            stops.push((end, trace.tangent));
        }
        let p = Point3::new(0.0, 1.0, 0.0);
        let q = Point3::new(0.0, -1.0, 0.0);
        assert!(
            stops.iter().any(|(end, _)| end.distance(p) < 1e-4),
            "no stop near the +y crossing: {stops:?}"
        );
        assert!(
            stops.iter().any(|(end, _)| end.distance(q) < 1e-4),
            "no stop near the -y crossing: {stops:?}"
        );
        let branch = Point3::new(1.0, 0.0, 1.0) / 2.0_f64.sqrt();
        for (_, tangent) in stops {
            assert!(
                tangent.normalize().unwrap().dot(branch).abs() > 0.9,
                "terminal tangent is not the ellipse branch"
            );
        }
    }

    #[test]
    fn steinmetz_degree_four_crossing_continuation() {
        use crate::geom::ProjectSurface;
        let (a, b) = steinmetz_cylinders();
        let p = Point3::new(0.0, 1.0, 0.0);
        let root2 = 2.0_f64.sqrt();
        let branches = [
            Point3::new(1.0, 0.0, 1.0) * (1.0 / root2),
            Point3::new(1.0, 0.0, -1.0) * (1.0 / root2),
            Point3::new(-1.0, 0.0, -1.0) * (1.0 / root2),
            Point3::new(-1.0, 0.0, 1.0) * (1.0 / root2),
        ];
        let proj = ProjectSurface::from_surface(&a).unwrap();
        let mut rays = Vec::new();
        for (i, branch) in branches.iter().enumerate() {
            let mut seed = p + *branch * 0.02;
            seed = correct_point(a, b, seed, &Tolerance::default()).unwrap();
            let trace =
                march_to_singular(a, b, seed, -*branch, 1e-3, 5000, &Tolerance::default()).unwrap();
            assert!(trace.tangent.dot(*branch) < -0.9);
            let q = trace.curve.nodes.last().unwrap().point;
            let r = continue_from(a, b, q, trace.tangent, 0.05, &Tolerance::default()).unwrap();
            let (_, ra) = super::closest_and_normal(&a, r).unwrap();
            let (_, rb) = super::closest_and_normal(&b, r).unwrap();
            assert!(ra.abs() < 1e-10 && rb.abs() < 1e-10);
            assert!(
                (r - p).dot(*branch) < 0.0,
                "continuation must pass through p"
            );
            let na = super::normal_at(&a, r).unwrap();
            let nb = super::normal_at(&b, r).unwrap();
            let crossed = na.cross(nb).normalize().unwrap();
            assert!(crossed.dot(trace.tangent).abs() > 0.99);
            let uv = proj.project_uv(r).unwrap();
            let mut ray = uv - Point2::new(std::f64::consts::FRAC_PI_2, 0.0);
            ray = ray * (1.0 / ray.length());
            rays.push((ray.v.atan2(ray.u), i));
        }
        rays.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        assert_eq!(rays.len(), 4);
        for k in 0..4 {
            let d = rays[(k + 1) % 4].0 - rays[k].0;
            let d = if d < 0.0 {
                d + std::f64::consts::TAU
            } else {
                d
            };
            assert!(d > 1e-3 && d < std::f64::consts::PI);
        }
    }

    #[test]
    fn steinmetz_crossing_sectors_form_four_halfedge_loops() {
        use crate::geom::ProjectSurface;
        let (a, b) = steinmetz_cylinders();
        let p = Point3::new(0.0, 1.0, 0.0);
        let root2 = 2.0_f64.sqrt();
        let branches = [
            Point3::new(1.0, 0.0, 1.0) * (1.0 / root2),   // curve 1, +
            Point3::new(1.0, 0.0, -1.0) * (1.0 / root2),  // curve 2, +
            Point3::new(-1.0, 0.0, -1.0) * (1.0 / root2), // curve 1, -
            Point3::new(-1.0, 0.0, 1.0) * (1.0 / root2),  // curve 2, -
        ];
        let proj = ProjectSurface::from_surface(&a).unwrap();
        let p_uv = proj.project_uv(p).unwrap();
        let mut rays: Vec<(f64, usize)> = Vec::new();
        for (i, branch) in branches.iter().enumerate() {
            let mut seed = p + *branch * 0.02;
            seed = correct_point(a, b, seed, &Tolerance::default()).unwrap();
            let trace =
                march_to_singular(a, b, seed, -*branch, 1e-3, 5000, &Tolerance::default()).unwrap();
            let q = trace.curve.nodes.last().unwrap().point;
            let r = continue_from(a, b, q, trace.tangent, 0.05, &Tolerance::default()).unwrap();
            let uv = proj.project_uv(r).unwrap();
            let d = uv - p_uv;
            assert!(d.length() > 1e-6);
            rays.push((d.v.atan2(d.u), i % 2));
        }
        rays.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        assert_eq!(rays.len(), 4);
        for k in 0..4 {
            let n = (k + 1) % 4;
            let gap = rays[n].0 - rays[k].0 + if n == 0 { std::f64::consts::TAU } else { 0.0 };
            assert!(gap > 1e-3 && gap < std::f64::consts::PI);
            // A sector at a degree-4 crossing is bounded by adjacent rays from
            // different curves. Opposite rays (k and k+2) are the same curve.
            assert_ne!(
                rays[k].1, rays[n].1,
                "sector must turn from one curve to the other"
            );
            assert_eq!(
                rays[k].1,
                rays[(k + 2) % 4].1,
                "opposite rays are one smooth curve"
            );
        }
    }

    #[test]
    fn two_cylinder_half_face_numeric_crossing_partitions_four_regions() {
        use crate::dcel::Dcel;
        use crate::geom::ProjectSurface;
        use std::collections::BTreeMap;
        let (a, b) = steinmetz_cylinders();
        let p = Point3::new(0.0, 1.0, 0.0);
        let p_uv = Point2::new(std::f64::consts::FRAC_PI_2, 0.0);
        let root2 = 2.0_f64.sqrt();
        let branches = [
            Point3::new(1.0, 0.0, 1.0) * (1.0 / root2),
            Point3::new(1.0, 0.0, -1.0) * (1.0 / root2),
            Point3::new(-1.0, 0.0, -1.0) * (1.0 / root2),
            Point3::new(-1.0, 0.0, 1.0) * (1.0 / root2),
        ];
        let proj = ProjectSurface::from_surface(&a).unwrap();
        let half_pi = std::f64::consts::FRAC_PI_2;
        let inside = |q: Point3| {
            let Some(uv) = proj.project_uv(q) else {
                return false;
            };
            uv.u >= -1e-9
                && uv.u <= std::f64::consts::PI + 1e-9
                && uv.v >= -2.0 - 1e-9
                && uv.v <= 2.0 + 1e-9
        };
        let mut dcel = Dcel::new();
        let p_node = dcel.add_node(p_uv, p);
        let left_bottom = dcel.add_node(Point2::new(0.0, -2.0), Point3::new(1.0, 0.0, -2.0));
        let right_bottom = dcel.add_node(
            Point2::new(std::f64::consts::PI, -2.0),
            Point3::new(-1.0, 0.0, -2.0),
        );
        let right_top = dcel.add_node(
            Point2::new(std::f64::consts::PI, 2.0),
            Point3::new(-1.0, 0.0, 2.0),
        );
        let left_top = dcel.add_node(Point2::new(0.0, 2.0), Point3::new(1.0, 0.0, 2.0));
        let mut left: Vec<(f64, crate::dcel::NodeId)> = vec![(-2.0, left_bottom), (2.0, left_top)];
        let mut right: Vec<(f64, crate::dcel::NodeId)> =
            vec![(-2.0, right_bottom), (2.0, right_top)];
        for (branch, t) in branches.iter().enumerate() {
            let q = continue_from(a, b, p, *t, 1e-3, &Tolerance::default()).unwrap();
            let trace = march_segment(
                a,
                b,
                q,
                *t,
                0.01,
                5000,
                &Tolerance::default(),
                inside,
                |_| true,
            )
            .unwrap();
            let mut uv_pts = vec![p_uv];
            for n in &trace.nodes {
                uv_pts.push(proj.project_uv(n.point).unwrap());
            }
            let last = *uv_pts.last().unwrap();
            let (side, x) = if last.u < half_pi {
                (&mut left, 0.0)
            } else {
                (&mut right, std::f64::consts::PI)
            };
            let v = last.v.clamp(-2.0, 2.0);
            let endpoint = side
                .iter()
                .find(|(vv, _)| (*vv - v).abs() < 1e-6)
                .map(|(_, id)| *id)
                .unwrap_or_else(|| {
                    let pt = a.eval(x, v);
                    let id = dcel.add_node(Point2::new(x, v), pt);
                    side.push((v, id));
                    id
                });
            let last_idx = uv_pts.len() - 1;
            let mut prev = p_node;
            for (k, uv) in uv_pts.iter().enumerate().skip(1) {
                let id = if k == last_idx {
                    endpoint
                } else {
                    let pt = a.eval(uv.u, uv.v);
                    dcel.add_node(*uv, pt)
                };
                dcel.add_edge(prev, id, branch);
                prev = id;
            }
        }
        left.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        right.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for side in [&left, &right] {
            for w in side.windows(2) {
                dcel.add_edge(w[0].1, w[1].1, 99);
            }
        }
        dcel.add_edge(left_bottom, right_bottom, 99);
        dcel.add_edge(right_top, left_top, 99);
        dcel.build();
        let positive = dcel.positive_cycles();
        assert_eq!(
            positive.len(),
            4,
            "two crossing arcs should give four regions"
        );
        let area: f64 = positive.iter().map(|c| c.area).sum();
        let expected = std::f64::consts::PI * 4.0;
        assert!((area - expected).abs() < 1e-6, "area {area} vs {expected}");
        let mut uses: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
        for c in &positive {
            for he in &c.half_edges {
                let edge_index = dcel.half_edge(*he).edge;
                let e = dcel.edge(edge_index);
                let e = uses.entry(edge_index).or_insert((e.payload, 0));
                e.1 += 1;
            }
        }
        for (_, (payload, count)) in uses {
            if payload < 4 {
                assert_eq!(count, 2, "branch edge should have two sides");
            } else {
                assert_eq!(count, 1, "boundary edge should have one interior side");
            }
        }
    }
}
