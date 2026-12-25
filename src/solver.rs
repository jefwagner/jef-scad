//! Prototype FEM/BEM error-estimate to size-field adapter.
//!
//! Solver state stays outside the kernel. The adapter consumes per-element
//! error estimates, applies a simple marking rule, and produces a sampled
//! [`SizeField`] for the existing refinement path.
//!
//! Errors are keyed by the current triangle `MeshFaceId`. Refinement preserves
//! existing face IDs for part of a split element and appends new IDs, so callers
//! must rebuild their element tables after refinement. Incremental parent-child
//! mapping needs refinement provenance and is left for a later pass.

use std::collections::{HashMap, HashSet};

use crate::brep::Context;
use crate::error::{Result, invalid};
use crate::linalg::Point3;
use crate::mesh::{Mesh, MeshFaceId};
use crate::quality::triangle_quality;
use crate::refine::{RefineOptions, RefineStats, SizeField, refine_mesh, refine_mesh_with_context};

/// Solver error estimate for one current triangle element.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElementError {
    pub element: MeshFaceId,
    pub error: f64,
}

impl ElementError {
    pub fn new(element: MeshFaceId, error: f64) -> Self {
        Self { element, error }
    }
}

/// Error-to-size mapping policy.
///
/// For a marked element with `error > tolerance`, the target size is
/// `h_old * (tolerance / error)^(1/exponent)`, clamped to `[min_size, max_size]`.
/// Other elements keep their current edge length and therefore are not refined.
#[derive(Clone, Debug)]
pub struct ErrorAdapter {
    pub tolerance: f64,
    pub min_size: f64,
    pub max_size: f64,
    pub exponent: f64,
    /// Dörfler marking fraction in `(0, 1]`; 1.0 marks all positive errors.
    pub refine_fraction: f64,
}

impl Default for ErrorAdapter {
    fn default() -> Self {
        Self {
            tolerance: 1.0,
            min_size: 1e-6,
            max_size: 1e9,
            exponent: 2.0,
            refine_fraction: 1.0,
        }
    }
}

impl ErrorAdapter {
    fn validate(&self) -> Result<()> {
        if !(self.tolerance > 0.0) {
            return invalid("error tolerance must be positive");
        }
        if !(self.min_size > 0.0) {
            return invalid("minimum size must be positive");
        }
        if !(self.max_size >= self.min_size) {
            return invalid("maximum size must be at least the minimum size");
        }
        if !(self.exponent > 0.0) {
            return invalid("error exponent must be positive");
        }
        if !(self.refine_fraction > 0.0 && self.refine_fraction <= 1.0) {
            return invalid("refine fraction must be in (0, 1]");
        }
        Ok(())
    }

    /// Build a nearest-sample size field from the current element errors.
    pub fn size_field(&self, mesh: &Mesh, errors: &[ElementError]) -> Result<SampledSizeField> {
        self.validate()?;
        let mut by_face = HashMap::with_capacity(errors.len());
        for estimate in errors {
            if !estimate.error.is_finite() || estimate.error < 0.0 {
                return invalid("element error estimates must be finite and non-negative");
            }
            by_face.insert(estimate.element, estimate.error);
        }

        let mut ranked: Vec<(MeshFaceId, f64)> = by_face
            .iter()
            .filter(|(_, error)| **error > 0.0)
            .map(|(&face, &error)| (face, error))
            .collect();
        ranked.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.0.cmp(&b.0))
        });

        let total: f64 = ranked.iter().map(|(_, error)| *error).sum();
        let target_sum = total * self.refine_fraction;
        let mut marked = HashSet::new();
        let mut accumulated = 0.0;
        for (face, error) in ranked {
            if !marked.is_empty() && accumulated >= target_sum {
                break;
            }
            marked.insert(face);
            accumulated += error;
        }

        let mut samples = Vec::with_capacity(mesh.face_count());
        for (face_id, _) in mesh.faces() {
            let [a, b, c] = mesh.triangle_positions(face_id);
            let center = (a + b + c) * (1.0 / 3.0);
            let h_old = triangle_quality(a, b, c).max_edge_length;
            let error = by_face.get(&face_id).copied().unwrap_or(0.0);
            let h_new = if marked.contains(&face_id) && error > self.tolerance {
                h_old * (self.tolerance / error).powf(1.0 / self.exponent)
            } else {
                h_old
            };
            samples.push((center, h_new.clamp(self.min_size, self.max_size)));
        }

        Ok(SampledSizeField {
            samples,
            fallback: self.max_size,
        })
    }
}

/// Nearest-sample size field. A prototype; interpolation can replace this
/// without changing the solver adapter contract.
#[derive(Clone, Debug, PartialEq)]
pub struct SampledSizeField {
    samples: Vec<(Point3, f64)>,
    fallback: f64,
}

impl SampledSizeField {
    pub fn samples(&self) -> &[(Point3, f64)] {
        &self.samples
    }
}

impl SizeField for SampledSizeField {
    fn target_edge_length(&self, p: Point3) -> f64 {
        self.samples
            .iter()
            .map(|(q, h)| (p.distance(*q), *h))
            .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(_, h)| h)
            .unwrap_or(self.fallback)
    }
}

/// Build an error-derived size field and run the normal refinement path.
///
/// Pass `Some(ctx)` for surface-aware b-rep refinement, or `None` for planar
/// meshes. The returned size field is retained for inspection/logging.
pub fn refine_from_errors(
    ctx: Option<&Context>,
    mesh: &mut Mesh,
    errors: &[ElementError],
    adapter: &ErrorAdapter,
    opts: &RefineOptions,
) -> Result<(RefineStats, SampledSizeField)> {
    let field = adapter.size_field(mesh, errors)?;
    let refine_opts = RefineOptions {
        target_edge_length: opts.target_edge_length,
        size_field: Some(Box::new(field.clone())),
        min_angle: opts.min_angle,
        max_radius_edge: opts.max_radius_edge,
        max_insertions: opts.max_insertions,
        allow_boundary_split: opts.allow_boundary_split,
        legalize_first: opts.legalize_first,
        split_brep_edges: opts.split_brep_edges,
        planar_only: opts.planar_only,
        legalize_curved: opts.legalize_curved,
    };
    let stats = if let Some(ctx) = ctx {
        refine_mesh_with_context(ctx, mesh, &refine_opts)?
    } else {
        refine_mesh(mesh, &refine_opts)?
    };
    Ok((stats, field))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linalg::Point2;

    fn triangular_patch(n: usize) -> Mesh {
        let h = 3.0_f64.sqrt() / 2.0;
        let mut vertices = Vec::new();
        let mut row_start = Vec::new();
        for j in 0..=n {
            row_start.push(vertices.len());
            for i in 0..=(n - j) {
                vertices.push(Point3::new(i as f64 + 0.5 * j as f64, j as f64 * h, 0.0));
            }
        }
        let index = |j: usize, i: usize| (row_start[j] + i) as u32;
        let mut triangles = Vec::new();
        for j in 0..n {
            for i in 0..(n - j) {
                triangles.push([index(j, i), index(j, i + 1), index(j + 1, i)]);
            }
            for i in 0..(n - j - 1) {
                triangles.push([index(j + 1, i), index(j, i + 1), index(j + 1, i + 1)]);
            }
        }
        let mut mesh = Mesh::from_indexed(&vertices, &triangles).unwrap();
        let indexed = mesh.to_indexed();
        for (face, tri) in indexed.triangles.iter().enumerate() {
            let uv = |k: usize| {
                let p = indexed.vertices[tri[k] as usize];
                Some(Point2::new(p.x, p.y))
            };
            mesh.set_face_uvs(MeshFaceId(face), [uv(0), uv(1), uv(2)])
                .unwrap();
        }
        mesh
    }

    fn all_errors(mesh: &Mesh, high: impl Fn(Point3) -> bool) -> Vec<ElementError> {
        mesh.faces()
            .map(|(face_id, _)| {
                let [a, b, c] = mesh.triangle_positions(face_id);
                let center = (a + b + c) * (1.0 / 3.0);
                ElementError::new(face_id, if high(center) { 1.0 } else { 0.01 })
            })
            .collect()
    }

    #[test]
    fn adapter_shrinks_only_marked_high_error_elements() {
        let mesh = triangular_patch(4);
        let high_face = MeshFaceId(0);
        let low_face = MeshFaceId(mesh.face_count() - 1);
        let errors = vec![
            ElementError::new(high_face, 10.0),
            ElementError::new(low_face, 0.01),
        ];
        let adapter = ErrorAdapter {
            tolerance: 0.1,
            min_size: 0.01,
            max_size: 10.0,
            exponent: 2.0,
            refine_fraction: 1.0,
        };
        let field = adapter.size_field(&mesh, &errors).unwrap();

        let [a, b, c] = mesh.triangle_positions(high_face);
        let high_center = (a + b + c) * (1.0 / 3.0);
        let high_old = triangle_quality(a, b, c).max_edge_length;
        assert!(field.target_edge_length(high_center) < high_old);

        let [a, b, c] = mesh.triangle_positions(low_face);
        let low_center = (a + b + c) * (1.0 / 3.0);
        let low_old = triangle_quality(a, b, c).max_edge_length;
        assert!((field.target_edge_length(low_center) - low_old).abs() < 1e-12);
    }

    #[test]
    fn synthetic_error_loop_refines_and_preserves_ids() {
        let mut mesh = triangular_patch(4);
        let original_faces = mesh.face_count();
        let errors = all_errors(&mesh, |center| center.x < 2.0);
        let adapter = ErrorAdapter {
            tolerance: 0.1,
            min_size: 0.05,
            max_size: 10.0,
            exponent: 2.0,
            refine_fraction: 1.0,
        };
        let opts = RefineOptions {
            target_edge_length: None,
            size_field: None,
            min_angle: 0.0,
            max_radius_edge: 1000.0,
            max_insertions: 20,
            allow_boundary_split: false,
            legalize_first: false,
            planar_only: true,
            legalize_curved: false,
            split_brep_edges: false,
        };
        let (stats, field) = refine_from_errors(None, &mut mesh, &errors, &adapter, &opts).unwrap();
        assert!(stats.inserted > 0);
        assert!(mesh.face_count() > original_faces);
        assert_eq!(field.samples().len(), original_faces);
        mesh.validate().unwrap();
        // Old IDs remain valid handles, but they may now represent child
        // elements. A solver must rebuild its element table after refinement.
        for face in 0..original_faces {
            let _ = mesh.face(MeshFaceId(face));
        }
    }
}
