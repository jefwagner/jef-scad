//! Sign decisions. The naive implementation is the seam for a later
//! adaptive-exact predicate; callers must never read a magnitude.

use crate::linalg::{Point2, Point3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Neg,
    Zero,
    Pos,
}

pub fn sign_of(x: f64) -> Sign {
    if x > 0.0 {
        Sign::Pos
    } else if x < 0.0 {
        Sign::Neg
    } else {
        Sign::Zero
    }
}

/// Sign of the signed area of `(b-a, c-a)`.
pub fn orient2d(a: Point2, b: Point2, c: Point2) -> Sign {
    sign_of((b - a).cross(c - a))
}

/// Sign of `det[b-a, c-a, d-a]`.
pub fn orient3d(a: Point3, b: Point3, c: Point3, d: Point3) -> Sign {
    sign_of((b - a).cross(c - a).dot(d - a))
}

/// In-circle test for four 2D points.
///
/// Returns `Pos` when `a, b, c` are counter-clockwise and `d` is strictly
/// inside their circumcircle, `Neg` when outside, and `Zero` when cocircular.
pub fn incircle2d(a: Point2, b: Point2, c: Point2, d: Point2) -> Sign {
    let ad = a - d;
    let bd = b - d;
    let cd = c - d;
    let det = ad.dot(ad) * bd.cross(cd) - bd.dot(bd) * ad.cross(cd) + cd.dot(cd) * ad.cross(bd);
    sign_of(det)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orient2d_signs() {
        let a = Point2::new(0.0, 0.0);
        let b = Point2::new(1.0, 0.0);
        assert_eq!(orient2d(a, b, Point2::new(0.0, 1.0)), Sign::Pos);
        assert_eq!(orient2d(a, b, Point2::new(0.0, -1.0)), Sign::Neg);
        assert_eq!(orient2d(a, b, Point2::new(2.0, 0.0)), Sign::Zero);
    }

    #[test]
    fn orient3d_signs() {
        let a = Point3::ZERO;
        let b = Point3::new(1.0, 0.0, 0.0);
        let c = Point3::new(0.0, 1.0, 0.0);
        assert_eq!(orient3d(a, b, c, Point3::new(0.0, 0.0, 1.0)), Sign::Pos);
        assert_eq!(orient3d(a, b, c, Point3::new(0.0, 0.0, -1.0)), Sign::Neg);
        assert_eq!(orient3d(a, b, c, Point3::new(1.0, 1.0, 0.0)), Sign::Zero);
    }

    // Conformance harness: the naive predicates are compared against an exact
    // integer determinant. When adaptive-exact predicates are added later, the
    // same cases (plus near-degenerate adversarial ones) can be run against
    // them without changing the algorithms.
    type I2 = (i128, i128);
    type I3 = (i128, i128, i128);

    fn sign_i128(det: i128) -> Sign {
        if det > 0 {
            Sign::Pos
        } else if det < 0 {
            Sign::Neg
        } else {
            Sign::Zero
        }
    }

    fn exact_orient2d(a: I2, b: I2, c: I2) -> Sign {
        sign_i128((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0))
    }

    fn exact_orient3d(a: I3, b: I3, c: I3, d: I3) -> Sign {
        let (bx, by, bz) = (b.0 - a.0, b.1 - a.1, b.2 - a.2);
        let (cx, cy, cz) = (c.0 - a.0, c.1 - a.1, c.2 - a.2);
        let (dx, dy, dz) = (d.0 - a.0, d.1 - a.1, d.2 - a.2);
        sign_i128(bx * (cy * dz - cz * dy) - by * (cx * dz - cz * dx) + bz * (cx * dy - cy * dx))
    }

    fn p2(p: I2) -> Point2 {
        Point2::new(p.0 as f64, p.1 as f64)
    }

    fn p3(p: I3) -> Point3 {
        Point3::new(p.0 as f64, p.1 as f64, p.2 as f64)
    }

    #[test]
    fn orient2d_matches_exact_integer_reference() {
        let cases: [(I2, I2, I2); 8] = [
            ((0, 0), (1, 0), (0, 1)),
            ((0, 0), (1, 0), (0, -1)),
            ((0, 0), (2, 0), (1, 0)),
            ((3, 7), (11, 2), (5, 19)),
            ((-4, 9), (7, -3), (15, 22)),
            ((0, 0), (1000, 1), (2000, 2)),
            ((0, 0), (1_000_000, 1), (2_000_000, 2)),
            ((12_345, 6_789), (-9_876, 5_432), (3_210, -7_654)),
        ];
        for (a, b, c) in cases {
            assert_eq!(
                orient2d(p2(a), p2(b), p2(c)),
                exact_orient2d(a, b, c),
                "orient2d mismatch for {a:?}, {b:?}, {c:?}"
            );
        }
    }

    fn exact_incircle2d(a: I2, b: I2, c: I2, d: I2) -> Sign {
        let (ax, ay) = (a.0 - d.0, a.1 - d.1);
        let (bx, by) = (b.0 - d.0, b.1 - d.1);
        let (cx, cy) = (c.0 - d.0, c.1 - d.1);
        let det = (ax * ax + ay * ay) * (bx * cy - by * cx)
            - (bx * bx + by * by) * (ax * cy - ay * cx)
            + (cx * cx + cy * cy) * (ax * by - ay * bx);
        sign_i128(det)
    }

    #[test]
    fn incircle2d_signs() {
        let a = Point2::new(0.0, 0.0);
        let b = Point2::new(1.0, 0.0);
        let c = Point2::new(0.0, 1.0);
        assert_eq!(incircle2d(a, b, c, Point2::new(0.25, 0.25)), Sign::Pos);
        assert_eq!(incircle2d(a, b, c, Point2::new(2.0, 2.0)), Sign::Neg);
        assert_eq!(incircle2d(a, b, c, Point2::new(1.0, 1.0)), Sign::Zero);
    }

    #[test]
    fn incircle2d_matches_exact_integer_reference() {
        let cases: [(I2, I2, I2, I2); 6] = [
            ((0, 0), (1, 0), (0, 1), (0, 0)),
            ((0, 0), (1, 0), (0, 1), (1, 1)),
            ((0, 0), (1, 0), (0, 1), (2, 2)),
            ((0, 0), (4, 0), (2, 3), (2, 1)),
            ((-3, 2), (5, -7), (11, 4), (1, 1)),
            ((0, 0), (6, 0), (0, 8), (3, 4)),
        ];
        for (a, b, c, d) in cases {
            assert_eq!(
                incircle2d(p2(a), p2(b), p2(c), p2(d)),
                exact_incircle2d(a, b, c, d),
                "incircle2d mismatch for {a:?}, {b:?}, {c:?}, {d:?}"
            );
        }
    }

    #[test]
    fn orient3d_matches_exact_integer_reference() {
        let cases: [(I3, I3, I3, I3); 7] = [
            ((0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)),
            ((0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, -1)),
            ((0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0)),
            ((2, -3, 5), (7, 11, -13), (-17, 19, 23), (29, -31, 37)),
            ((-2, 4, -6), (8, -10, 12), (14, 16, -18), (-20, 22, 24)),
            ((0, 0, 0), (1_000, 0, 0), (0, 1_000, 0), (500, 500, 0)),
            ((0, 0, 0), (3, 5, 7), (6, 10, 14), (9, 15, 21)),
        ];
        for (a, b, c, d) in cases {
            assert_eq!(
                orient3d(p3(a), p3(b), p3(c), p3(d)),
                exact_orient3d(a, b, c, d),
                "orient3d mismatch for {a:?}, {b:?}, {c:?}, {d:?}"
            );
        }
    }
}
