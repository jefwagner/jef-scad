//! Points, vectors, affine matrices, and bounding boxes.
//!
//! No topology or tolerance policy lives here.

use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point2 {
    pub u: f64,
    pub v: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Point2 {
    pub const fn new(u: f64, v: f64) -> Self {
        Self { u, v }
    }

    pub fn dot(self, o: Self) -> f64 {
        self.u * o.u + self.v * o.v
    }

    pub fn cross(self, o: Self) -> f64 {
        self.u * o.v - self.v * o.u
    }

    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn distance(self, o: Self) -> f64 {
        (self - o).length()
    }

    pub fn lerp(self, o: Self, t: f64) -> Self {
        self + (o - self) * t
    }

    pub fn normalize(self) -> Option<Self> {
        let len = self.length();
        if len > 0.0 { Some(self / len) } else { None }
    }

    pub fn perp(self) -> Self {
        Self::new(-self.v, self.u)
    }
}

impl Add for Point2 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.u + o.u, self.v + o.v)
    }
}

impl Sub for Point2 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.u - o.u, self.v - o.v)
    }
}

impl Mul<f64> for Point2 {
    type Output = Self;
    fn mul(self, s: f64) -> Self {
        Self::new(self.u * s, self.v * s)
    }
}

impl Div<f64> for Point2 {
    type Output = Self;
    fn div(self, s: f64) -> Self {
        Self::new(self.u / s, self.v / s)
    }
}

impl Neg for Point2 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.u, -self.v)
    }
}

impl Point3 {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);

    pub fn dot(self, o: Self) -> f64 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    pub fn cross(self, o: Self) -> Self {
        Self::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    pub fn distance(self, o: Self) -> f64 {
        (self - o).length()
    }

    pub fn lerp(self, o: Self, t: f64) -> Self {
        self + (o - self) * t
    }

    pub fn normalize(self) -> Option<Self> {
        let len = self.length();
        if len > 0.0 { Some(self / len) } else { None }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl Add for Point3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl AddAssign for Point3 {
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}

impl Sub for Point3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f64> for Point3 {
    type Output = Self;
    fn mul(self, s: f64) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
}

impl Div<f64> for Point3 {
    type Output = Self;
    fn div(self, s: f64) -> Self {
        Self::new(self.x / s, self.y / s, self.z / s)
    }
}

impl Neg for Point3 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

/// Column-major affine transform. `a * b` means "apply `b`, then `a`".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4(pub [f64; 16]);

impl Default for Mat4 {
    fn default() -> Self {
        Self::identity()
    }
}

impl Mat4 {
    pub const fn identity() -> Self {
        Self([
            1.0, 0.0, 0.0, 0.0, //
            0.0, 1.0, 0.0, 0.0, //
            0.0, 0.0, 1.0, 0.0, //
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    pub fn translation(dx: f64, dy: f64, dz: f64) -> Self {
        let mut m = Self::identity();
        m.0[12] = dx;
        m.0[13] = dy;
        m.0[14] = dz;
        m
    }

    pub fn scaling(sx: f64, sy: f64, sz: f64) -> Self {
        let mut m = Self::identity();
        m.0[0] = sx;
        m.0[5] = sy;
        m.0[10] = sz;
        m
    }

    pub fn rotation_x(angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        let mut m = Self::identity();
        m.0[5] = c;
        m.0[6] = s;
        m.0[9] = -s;
        m.0[10] = c;
        m
    }

    pub fn rotation_y(angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        let mut m = Self::identity();
        m.0[0] = c;
        m.0[2] = -s;
        m.0[8] = s;
        m.0[10] = c;
        m
    }

    pub fn rotation_z(angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        let mut m = Self::identity();
        m.0[0] = c;
        m.0[1] = s;
        m.0[4] = -s;
        m.0[5] = c;
        m
    }

    pub fn rotation_axis(axis: Point3, angle: f64) -> Option<Self> {
        let a = axis.normalize()?;
        let (s, c) = angle.sin_cos();
        let t = 1.0 - c;
        let (x, y, z) = (a.x, a.y, a.z);
        Some(Self([
            t * x * x + c,
            t * x * y + s * z,
            t * x * z - s * y,
            0.0,
            t * x * y - s * z,
            t * y * y + c,
            t * y * z + s * x,
            0.0,
            t * x * z + s * y,
            t * y * z - s * x,
            t * z * z + c,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
        ]))
    }

    pub fn transform_point(&self, p: Point3) -> Point3 {
        let m = &self.0;
        Point3::new(
            m[0] * p.x + m[4] * p.y + m[8] * p.z + m[12],
            m[1] * p.x + m[5] * p.y + m[9] * p.z + m[13],
            m[2] * p.x + m[6] * p.y + m[10] * p.z + m[14],
        )
    }

    pub fn transform_vector(&self, p: Point3) -> Point3 {
        let m = &self.0;
        Point3::new(
            m[0] * p.x + m[4] * p.y + m[8] * p.z,
            m[1] * p.x + m[5] * p.y + m[9] * p.z,
            m[2] * p.x + m[6] * p.y + m[10] * p.z,
        )
    }

    /// Linear part columns.
    pub fn axis_x(&self) -> Point3 {
        Point3::new(self.0[0], self.0[1], self.0[2])
    }

    pub fn axis_y(&self) -> Point3 {
        Point3::new(self.0[4], self.0[5], self.0[6])
    }

    pub fn axis_z(&self) -> Point3 {
        Point3::new(self.0[8], self.0[9], self.0[10])
    }

    pub fn inverse(&self) -> Option<Self> {
        let a = self.axis_x();
        let b = self.axis_y();
        let c = self.axis_z();
        let det = a.dot(b.cross(c));
        let scale = a.length().max(b.length()).max(c.length()).powi(3);
        if !det.is_finite() || det.abs() <= 1e-300 * scale.max(1.0) {
            return None;
        }
        let inv_det = 1.0 / det;
        let ia = b.cross(c) * inv_det;
        let ib = c.cross(a) * inv_det;
        let ic = a.cross(b) * inv_det;
        let t = Point3::new(self.0[12], self.0[13], self.0[14]);
        let it = Point3::new(-ia.dot(t), -ib.dot(t), -ic.dot(t));
        // `ia, ib, ic` are the rows of the inverse linear part; store columns.
        Some(Self([
            ia.x, ib.x, ic.x, 0.0, //
            ia.y, ib.y, ic.y, 0.0, //
            ia.z, ib.z, ic.z, 0.0, //
            it.x, it.y, it.z, 1.0,
        ]))
    }

    /// True when the linear part is a rotation times a single uniform scale.
    pub fn uniform_scale(&self) -> Option<f64> {
        let a = self.axis_x();
        let b = self.axis_y();
        let c = self.axis_z();
        let la = a.length();
        let lb = b.length();
        let lc = c.length();
        let s = (la + lb + lc) / 3.0;
        if s <= 0.0 || (la - s).abs() > 1e-9 * s || (lb - s).abs() > 1e-9 * s {
            return None;
        }
        if (lc - s).abs() > 1e-9 * s {
            return None;
        }
        let eps = 1e-9;
        if a.dot(b).abs() > eps * la * lb
            || a.dot(c).abs() > eps * la * lc
            || b.dot(c).abs() > eps * lb * lc
        {
            return None;
        }
        Some(s)
    }
}

impl Mul for Mat4 {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        let a = &self.0;
        let b = &rhs.0;
        let mut out = [0.0; 16];
        for col in 0..4 {
            for row in 0..4 {
                let mut sum = 0.0;
                for k in 0..4 {
                    sum += a[k * 4 + row] * b[col * 4 + k];
                }
                out[col * 4 + row] = sum;
            }
        }
        Self(out)
    }
}

/// Axis-aligned bounding box. An empty box is represented by `min > max`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Point3,
    pub max: Point3,
}

impl Aabb {
    pub fn empty() -> Self {
        Self {
            min: Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY),
            max: Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x || self.min.y > self.max.y || self.min.z > self.max.z
    }

    pub fn from_points(points: &[Point3]) -> Self {
        let mut b = Self::empty();
        for &p in points {
            b.grow(p);
        }
        b
    }

    pub fn grow(&mut self, p: Point3) {
        self.min.x = self.min.x.min(p.x);
        self.min.y = self.min.y.min(p.y);
        self.min.z = self.min.z.min(p.z);
        self.max.x = self.max.x.max(p.x);
        self.max.y = self.max.y.max(p.y);
        self.max.z = self.max.z.max(p.z);
    }

    pub fn union(&self, o: &Self) -> Self {
        if self.is_empty() {
            return *o;
        }
        if o.is_empty() {
            return *self;
        }
        Self {
            min: Point3::new(
                self.min.x.min(o.min.x),
                self.min.y.min(o.min.y),
                self.min.z.min(o.min.z),
            ),
            max: Point3::new(
                self.max.x.max(o.max.x),
                self.max.y.max(o.max.y),
                self.max.z.max(o.max.z),
            ),
        }
    }

    /// The box both boxes contain (empty if they are disjoint).
    pub fn intersection(&self, o: &Self) -> Self {
        Self {
            min: Point3::new(
                self.min.x.max(o.min.x),
                self.min.y.max(o.min.y),
                self.min.z.max(o.min.z),
            ),
            max: Point3::new(
                self.max.x.min(o.max.x),
                self.max.y.min(o.max.y),
                self.max.z.min(o.max.z),
            ),
        }
    }

    pub fn expand(&self, margin: f64) -> Self {
        Self {
            min: self.min - Point3::new(margin, margin, margin),
            max: self.max + Point3::new(margin, margin, margin),
        }
    }

    pub fn diagonal(&self) -> f64 {
        if self.is_empty() {
            0.0
        } else {
            (self.max - self.min).length()
        }
    }

    pub fn contains(&self, p: Point3) -> bool {
        p.x >= self.min.x
            && p.x <= self.max.x
            && p.y >= self.min.y
            && p.y <= self.max.y
            && p.z >= self.min.z
            && p.z <= self.max.z
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64, eps: f64) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn translation_and_compose() {
        let t = Mat4::translation(1.0, 2.0, 3.0);
        let s = Mat4::scaling(2.0, 2.0, 2.0);
        let p = Point3::new(1.0, 1.0, 1.0);
        // Apply scaling then translation.
        let q = (t * s).transform_point(p);
        assert_eq!(q, Point3::new(3.0, 4.0, 5.0));
        // Opposite order: translate the point, then scale.
        let r = (s * t).transform_point(p);
        assert_eq!(r, Point3::new(4.0, 6.0, 8.0));
    }

    #[test]
    fn rotation_z_quarter_turn() {
        let r = Mat4::rotation_z(std::f64::consts::FRAC_PI_2);
        let p = r.transform_point(Point3::new(1.0, 0.0, 0.0));
        assert!(approx(p.x, 0.0, 1e-12));
        assert!(approx(p.y, 1.0, 1e-12));
    }

    #[test]
    fn rotation_axis_matches_z() {
        let a = Mat4::rotation_axis(Point3::new(0.0, 0.0, 2.0), 0.5).unwrap();
        let b = Mat4::rotation_z(0.5);
        for i in 0..16 {
            assert!(approx(a.0[i], b.0[i], 1e-12));
        }
    }

    #[test]
    fn inverse_round_trips() {
        let m = Mat4::translation(3.0, -1.0, 2.0)
            * Mat4::rotation_z(0.7)
            * Mat4::rotation_x(-0.2)
            * Mat4::scaling(2.0, 3.0, 0.5);
        let inv = m.inverse().unwrap();
        let p = Point3::new(1.5, -2.5, 4.0);
        let q = inv.transform_point(m.transform_point(p));
        assert!(q.distance(p) < 1e-12);
    }

    #[test]
    fn singular_matrix_has_no_inverse() {
        assert!(Mat4::scaling(1.0, 0.0, 1.0).inverse().is_none());
    }

    #[test]
    fn aabb_grows_and_unions() {
        let mut b = Aabb::empty();
        assert!(b.is_empty());
        b.grow(Point3::new(1.0, 2.0, 3.0));
        b.grow(Point3::new(-1.0, 5.0, 0.0));
        assert_eq!(b.min, Point3::new(-1.0, 2.0, 0.0));
        assert_eq!(b.max, Point3::new(1.0, 5.0, 3.0));
        let c = Aabb::from_points(&[Point3::new(0.0, 0.0, 0.0)]);
        let u = b.union(&c);
        assert_eq!(u.min, Point3::new(-1.0, 0.0, 0.0));
        assert!(u.diagonal() > 0.0);
    }
}
