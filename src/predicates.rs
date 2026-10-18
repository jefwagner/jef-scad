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
}
