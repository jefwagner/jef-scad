//! Triangle and mesh quality metrics.
//!
//! These are magnitude-based values used for reporting and refinement
//! decisions such as "is this triangle too large or too skinny?". Geometric
//! predicates that answer yes/no questions (orientation, in-circle, etc.)
//! belong in `crate::predicates` instead.

use crate::linalg::Point3;
use crate::mesh::{IndexedMesh, Mesh};

/// Quality of one triangle.
///
/// `aspect_ratio` is `longest_edge / (2 * inradius)`, which is `sqrt(3)` for an
/// equilateral triangle and grows for needles and slivers.
/// `circumradius_to_shortest_edge` is `R / min_edge`, about `0.577` for an
/// equilateral triangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriangleQuality {
    pub area: f64,
    pub min_edge_length: f64,
    pub max_edge_length: f64,
    pub min_angle_rad: f64,
    pub max_angle_rad: f64,
    pub circumradius_to_shortest_edge: f64,
    pub aspect_ratio: f64,
    pub degenerate: bool,
}

/// Mesh-wide quality summary.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshQuality {
    pub triangle_count: usize,
    pub degenerate_triangles: usize,
    pub min_angle_rad: f64,
    pub max_angle_rad: f64,
    pub max_circumradius_to_shortest_edge: f64,
    pub max_aspect_ratio: f64,
    pub min_edge_length: f64,
    pub max_edge_length: f64,
    pub total_area: f64,
}

fn angle_between(u: Point3, v: Point3) -> f64 {
    u.cross(v).length().atan2(u.dot(v))
}

/// Compute quality metrics for the triangle `(a, b, c)`.
pub fn triangle_quality(a: Point3, b: Point3, c: Point3) -> TriangleQuality {
    let ab = (b - a).length();
    let bc = (c - b).length();
    let ca = (a - c).length();
    let area = 0.5 * (b - a).cross(c - a).length();
    let perimeter = ab + bc + ca;
    let min_edge_length = ab.min(bc).min(ca);
    let max_edge_length = ab.max(bc).max(ca);
    let degenerate = !(area > 0.0) || !(min_edge_length > 0.0);

    let angles = [
        angle_between(b - a, c - a),
        angle_between(c - b, a - b),
        angle_between(a - c, b - c),
    ];
    let min_angle_rad = angles.iter().copied().fold(f64::INFINITY, f64::min);
    let max_angle_rad = angles.iter().copied().fold(0.0, f64::max);

    let (circumradius_to_shortest_edge, aspect_ratio) = if degenerate {
        (f64::INFINITY, f64::INFINITY)
    } else {
        let circumradius = ab * bc * ca / (4.0 * area);
        let inradius = 2.0 * area / perimeter;
        (
            circumradius / min_edge_length,
            max_edge_length / (2.0 * inradius),
        )
    };

    TriangleQuality {
        area,
        min_edge_length,
        max_edge_length,
        min_angle_rad,
        max_angle_rad,
        circumradius_to_shortest_edge,
        aspect_ratio,
        degenerate,
    }
}

impl MeshQuality {
    /// Summarize the quality of every triangle in an indexed mesh.
    pub fn from_indexed(indexed: &IndexedMesh) -> Self {
        let mut quality = Self {
            triangle_count: 0,
            degenerate_triangles: 0,
            min_angle_rad: f64::INFINITY,
            max_angle_rad: 0.0,
            max_circumradius_to_shortest_edge: 0.0,
            max_aspect_ratio: 0.0,
            min_edge_length: f64::INFINITY,
            max_edge_length: 0.0,
            total_area: 0.0,
        };

        for tri in &indexed.triangles {
            let a = indexed.vertices[tri[0] as usize];
            let b = indexed.vertices[tri[1] as usize];
            let c = indexed.vertices[tri[2] as usize];
            let tq = triangle_quality(a, b, c);
            quality.triangle_count += 1;
            quality.min_angle_rad = quality.min_angle_rad.min(tq.min_angle_rad);
            quality.max_angle_rad = quality.max_angle_rad.max(tq.max_angle_rad);
            quality.max_circumradius_to_shortest_edge = quality
                .max_circumradius_to_shortest_edge
                .max(tq.circumradius_to_shortest_edge);
            quality.max_aspect_ratio = quality.max_aspect_ratio.max(tq.aspect_ratio);
            quality.min_edge_length = quality.min_edge_length.min(tq.min_edge_length);
            quality.max_edge_length = quality.max_edge_length.max(tq.max_edge_length);
            quality.total_area += tq.area;
            if tq.degenerate {
                quality.degenerate_triangles += 1;
            }
        }

        if quality.triangle_count == 0 {
            quality.min_angle_rad = 0.0;
            quality.min_edge_length = 0.0;
        }
        quality
    }
}

impl IndexedMesh {
    /// Summarize triangle quality for this indexed mesh.
    pub fn quality(&self) -> MeshQuality {
        MeshQuality::from_indexed(self)
    }
}

impl Mesh {
    /// Summarize triangle quality for this mesh.
    pub fn quality(&self) -> MeshQuality {
        self.to_indexed().quality()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-12 * a.abs().max(b.abs()).max(1.0)
    }

    #[test]
    fn equilateral_triangle_metrics() {
        let a = Point3::new(0.0, 0.0, 0.0);
        let b = Point3::new(1.0, 0.0, 0.0);
        let c = Point3::new(0.5, 3.0_f64.sqrt() / 2.0, 0.0);
        let q = triangle_quality(a, b, c);
        assert!(close(q.area, 3.0_f64.sqrt() / 4.0));
        assert!(close(q.min_angle_rad, std::f64::consts::FRAC_PI_3));
        assert!(close(q.max_angle_rad, std::f64::consts::FRAC_PI_3));
        assert!(close(q.circumradius_to_shortest_edge, 1.0 / 3.0_f64.sqrt()));
        assert!(close(q.aspect_ratio, 3.0_f64.sqrt()));
        assert!(!q.degenerate);
    }

    #[test]
    fn right_triangle_metrics() {
        let q = triangle_quality(
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(3.0, 0.0, 0.0),
            Point3::new(0.0, 4.0, 0.0),
        );
        assert!(close(q.area, 6.0));
        assert!(close(q.min_edge_length, 3.0));
        assert!(close(q.max_edge_length, 5.0));
        // A 3-4-5 triangle: its angles are atan(3/4), atan(4/3) and π/2, in
        // radians (the metric's unit; the Python `quality()` dict reported
        // degrees until 2026-12-14).
        assert!(close(q.min_angle_rad, 0.75_f64.atan()));
        assert!(close(q.max_angle_rad, std::f64::consts::FRAC_PI_2));
        assert!(close(q.circumradius_to_shortest_edge, 2.5 / 3.0));
        assert!(close(q.aspect_ratio, 2.5));
        assert!(!q.degenerate);
    }

    #[test]
    fn sliver_metrics_are_large() {
        let q = triangle_quality(
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(10.0, 0.0, 0.0),
            Point3::new(5.0, 1e-6, 0.0),
        );
        assert!(q.min_angle_rad < 1e-6);
        assert!(q.circumradius_to_shortest_edge > 1e6);
        assert!(q.aspect_ratio > 1e6);
        assert!(!q.degenerate);
    }

    #[test]
    fn collinear_triangle_is_degenerate() {
        let q = triangle_quality(
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(2.0, 0.0, 0.0),
        );
        assert!(q.degenerate);
        assert!(!q.circumradius_to_shortest_edge.is_finite());
        assert!(!q.aspect_ratio.is_finite());
    }

    fn cube() -> Mesh {
        let vertices = vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(2.0, 0.0, 0.0),
            Point3::new(2.0, 2.0, 0.0),
            Point3::new(0.0, 2.0, 0.0),
            Point3::new(0.0, 0.0, 2.0),
            Point3::new(2.0, 0.0, 2.0),
            Point3::new(2.0, 2.0, 2.0),
            Point3::new(0.0, 2.0, 2.0),
        ];
        let triangles = vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [3, 7, 6],
            [3, 6, 2],
            [0, 4, 7],
            [0, 7, 3],
            [1, 2, 6],
            [1, 6, 5],
        ];
        Mesh::from_indexed(&vertices, &triangles).unwrap()
    }

    #[test]
    fn mesh_quality_summarizes_cube() {
        let q = cube().quality();
        assert_eq!(q.triangle_count, 12);
        assert_eq!(q.degenerate_triangles, 0);
        assert!(close(q.total_area, 24.0));
        assert!(close(q.min_angle_rad, std::f64::consts::FRAC_PI_4));
        assert!(close(q.max_angle_rad, std::f64::consts::FRAC_PI_2));
        assert!(close(q.min_edge_length, 2.0));
        assert!(close(q.max_edge_length, 8.0_f64.sqrt()));
        assert!(close(
            q.max_circumradius_to_shortest_edge,
            2.0_f64.sqrt() / 2.0
        ));
    }

    fn finish_mesh(ctx: &mut crate::brep::Context, set: crate::brep::SolidSetId) -> Mesh {
        ctx.rebuild_indices();
        ctx.validate_set(set).unwrap();
        let params = crate::mesher::MeshParams::defaults_for(&ctx.solid_set_bbox(set));
        crate::mesher::mesh_solid_set(ctx, set, &params).unwrap()
    }

    fn die_mesh() -> Mesh {
        use crate::boolean::{BoolOp, boolean};
        use crate::compiler::{build_cuboid, build_extrusion};
        use crate::linalg::Mat4;
        use crate::tolerance::Tolerance;

        let font =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/DejaVuSans.ttf");
        let path = crate::font::glyph_path(&font, 'Q')
            .unwrap()
            .prepare_glyph(20.0, 0.15)
            .unwrap();
        let mut ctx = crate::brep::Context::new(Tolerance::default());
        let engraving =
            build_extrusion(&mut ctx, &path, 1.0, Mat4::translation(10.0, 10.0, 19.0)).unwrap();
        let block = build_cuboid(&mut ctx, 20.0, 20.0, 20.0, Mat4::identity()).unwrap();
        let (mut ctx, set) = boolean(ctx, block, engraving, BoolOp::Difference).unwrap();
        finish_mesh(&mut ctx, set)
    }

    fn steinmetz_mesh() -> Mesh {
        use crate::boolean::{BoolOp, boolean};
        use crate::compiler::build_cylinder_exact;
        use crate::linalg::Mat4;
        use crate::tolerance::Tolerance;

        let mut ctx = crate::brep::Context::new(Tolerance::default());
        let a =
            build_cylinder_exact(&mut ctx, 1.0, 4.0, Mat4::translation(0.0, 0.0, -2.0)).unwrap();
        let b = build_cylinder_exact(
            &mut ctx,
            1.0,
            4.0,
            Mat4::translation(-2.0, 0.0, 0.0) * Mat4::rotation_y(std::f64::consts::FRAC_PI_2),
        )
        .unwrap();
        let (mut ctx, set) = boolean(ctx, a, b, BoolOp::Intersection).unwrap();
        finish_mesh(&mut ctx, set)
    }

    fn sphere_mesh() -> Mesh {
        use crate::compiler::build_sphere_exact;
        use crate::linalg::Mat4;
        use crate::tolerance::Tolerance;

        let mut ctx = crate::brep::Context::new(Tolerance::default());
        let set = build_sphere_exact(&mut ctx, 5.0, Mat4::identity()).unwrap();
        finish_mesh(&mut ctx, set)
    }

    #[test]
    fn baseline_quality_snapshot() {
        // Known issue captured by this baseline: the Steinmetz total area is
        // far above the analytic bicylinder area (~16 for radius 1), despite a
        // correct volume and watertight/manifold topology. Keep it visible in
        // the notes; refinement work should investigate the folded/sliver area.
        for (name, mesh) in [
            ("die-Q", die_mesh()),
            ("steinmetz-bicylinder", steinmetz_mesh()),
            ("sphere-r5", sphere_mesh()),
        ] {
            let q = mesh.quality();
            eprintln!(
                "{name}: tris={} degenerate={} min_angle={:.6} max_radius_edge={:.4} max_aspect={:.3} min_edge={:.6} max_edge={:.6} area={:.6}",
                q.triangle_count,
                q.degenerate_triangles,
                q.min_angle_rad,
                q.max_circumradius_to_shortest_edge,
                q.max_aspect_ratio,
                q.min_edge_length,
                q.max_edge_length,
                q.total_area,
            );
            assert_eq!(q.degenerate_triangles, 0, "{name} has degenerate triangles");
            assert!(q.min_angle_rad > 0.0, "{name} has a zero minimum angle");
            assert!(
                q.total_area.is_finite() && q.total_area > 0.0,
                "{name} area"
            );
        }
    }

    #[test]
    fn empty_mesh_quality_is_finite() {
        let q = IndexedMesh::default().quality();
        assert_eq!(q.triangle_count, 0);
        assert_eq!(q.min_angle_rad, 0.0);
        assert_eq!(q.min_edge_length, 0.0);
        assert_eq!(q.max_edge_length, 0.0);
        assert_eq!(q.total_area, 0.0);
    }
}
