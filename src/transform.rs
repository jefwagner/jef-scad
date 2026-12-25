//! Affine transform of a compiled b-rep (`spec/geometry.md` section 5).
//!
//! The rules for each surface, curve and pcurve live in `geom.rs`
//! (`Surface::transformed`, `Curve3::transformed`, `Curve2::transformed`); this module
//! applies them to a solid set face by face and edge by edge. Booleans commute with
//! affine maps, so a transformed boolean or selection is the compiled operands' result
//! mapped here, once, instead of the operands compiled again at every placement.

use std::collections::{HashMap, HashSet};

use crate::brep::{Context, FaceSense, Orientation, SolidSetId};
use crate::error::{Result, unsupported};
use crate::geom::{AffineInfo, UvRemap, sense_flips};
use crate::linalg::Mat4;

impl Context {
    /// The range of the second natural parameter that the boundaries of `faces` on surface
    /// `sid` reach (sampled along their pcurves).
    fn v_range_on_surface(
        &self,
        faces: &[crate::brep::FaceId],
        sid: crate::brep::SurfaceId,
    ) -> (f64, f64) {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for &f in faces {
            let face = self.face(f);
            if face.surface != sid {
                continue;
            }
            for lid in std::iter::once(face.outer).chain(face.inners.iter().copied()) {
                for &cid in &self.loop_(lid).coedges {
                    let ce = self.coedge(cid);
                    let e = self.edge(ce.edge);
                    let pc = self.curve2(ce.pcurve);
                    for k in 0..=8 {
                        let t = e.t0 + (e.t1 - e.t0) * k as f64 / 8.0;
                        let v = pc.eval(t).v;
                        if v.is_finite() {
                            lo = lo.min(v);
                            hi = hi.max(v);
                        }
                    }
                }
            }
        }
        (lo, hi)
    }

    /// Map every entity reachable from `set` by `m`, in place. Entities the set does not
    /// reach (leftovers of earlier booleans) are not touched.
    ///
    /// Surfaces, curves and pcurves are replaced by new arena entries, so nothing shared
    /// with another set is rewritten; vertices are moved in place. Faces whose surface
    /// normal ends up against the image of the old one flip their sense; a reflection
    /// reverses every loop (a loop is counter-clockwise seen from outside).
    pub fn transform_set(&mut self, set: SolidSetId, m: &Mat4) -> Result<()> {
        let info = AffineInfo::of(m);
        if !info.det.is_finite() || info.det == 0.0 {
            return unsupported("a singular map cannot transform a solid");
        }
        // reachable faces
        let mut faces = Vec::new();
        for &sid in &self.solid_set(set).solids.clone() {
            let solid = self.solid(sid).clone();
            for shell in std::iter::once(solid.outer).chain(solid.inners.iter().copied()) {
                faces.extend(self.shell(shell).faces.iter().copied());
            }
        }
        // surfaces first: a failure leaves the context untouched
        let mut surfaces: HashMap<usize, (crate::brep::SurfaceId, UvRemap, crate::geom::Surface)> =
            HashMap::new();
        for &f in &faces {
            let sid = self.face(f).surface;
            if surfaces.contains_key(&sid.0) {
                continue;
            }
            // a cylinder stretched into an elliptic one needs the height range its faces
            // use, and so does a cone made elliptic (its rational form is bounded)
            let v_range = match self.surface(sid) {
                crate::geom::Surface::Cylinder(_) => Some(self.v_range_on_surface(&faces, sid)),
                crate::geom::Surface::Cone(_) => {
                    // the pcurves are sampled: pad the range so the form holds every face
                    let (lo, hi) = self.v_range_on_surface(&faces, sid);
                    let pad = 0.02 * (hi - lo).abs();
                    Some(((lo - pad).max(0.0), hi + pad))
                }
                _ => None,
            };
            let (new, remap) = self.surface(sid).transformed_in(m, v_range)?;
            surfaces.insert(sid.0, (sid, remap, new));
        }
        // curves of the edges
        let mut edges = Vec::new();
        let mut seen_edges = HashSet::new();
        let mut seen_loops = HashSet::new();
        let mut loops = Vec::new();
        for &f in &faces {
            let face = self.face(f).clone();
            for lid in std::iter::once(face.outer).chain(face.inners.iter().copied()) {
                if !seen_loops.insert(lid.0) {
                    continue;
                }
                loops.push((f, lid));
                for &cid in &self.loop_(lid).coedges {
                    let eid = self.coedge(cid).edge;
                    if seen_edges.insert(eid.0) {
                        edges.push(eid);
                    }
                }
            }
        }
        // each curve maps to a curve and a shift of its parameter (0 unless a conic's axes
        // turn oblique): the edges on it and the pcurves of their coedges move by the shift
        let mut curves: HashMap<usize, (crate::geom::Curve3, f64)> = HashMap::new();
        for &eid in &edges {
            let cid = self.edge(eid).curve;
            if let std::collections::hash_map::Entry::Vacant(slot) = curves.entry(cid.0) {
                slot.insert(self.curve3(cid).transformed_shifted(m)?);
            }
        }
        // pcurves, one per (pcurve, surface) pair
        let mut pcurves: HashMap<(usize, usize, u64), crate::geom::Curve2> = HashMap::new();
        for &(f, lid) in &loops {
            let sid = self.face(f).surface;
            let (_, remap, new_surface) = &surfaces[&sid.0];
            for &cid in &self.loop_(lid).coedges {
                let ce = self.coedge(cid);
                let pid = ce.pcurve;
                let shift = curves[&self.edge(ce.edge).curve.0].1;
                if let std::collections::hash_map::Entry::Vacant(slot) =
                    pcurves.entry((pid.0, sid.0, shift.to_bits()))
                {
                    slot.insert(self.curve2(pid).transformed(m, remap, new_surface, shift)?);
                }
            }
        }

        // commit
        let mut surface_ids = HashMap::new();
        for (key, (_, _, new)) in &surfaces {
            surface_ids.insert(*key, self.add_surface(*new));
        }
        let mut curve_ids = HashMap::new();
        let mut shifts: HashMap<usize, f64> = HashMap::new();
        for (key, (c, shift)) in curves {
            let id = self.add_curve3(c);
            shifts.insert(id.0, shift);
            curve_ids.insert(key, (id, shift));
        }
        let mut pcurve_ids = HashMap::new();
        for (key, c) in pcurves {
            pcurve_ids.insert(key, self.add_curve2(c));
        }
        let mut moved = HashSet::new();
        for &eid in &edges {
            let e = *self.edge(eid);
            for v in [e.v0, e.v1] {
                if moved.insert(v.0) {
                    let p = self.vertex(v).point;
                    self.vertex_mut(v).point = m.transform_point(p);
                }
            }
            let (cid, shift) = curve_ids[&e.curve.0];
            let edge = self.edge_mut(eid);
            edge.curve = cid;
            edge.t0 += shift;
            edge.t1 += shift;
        }
        for &(f, lid) in &loops {
            let sid = self.face(f).surface;
            for cid in self.loop_(lid).coedges.clone() {
                let ce = *self.coedge(cid);
                // (the edge's curve id is already the new one: look the shift up by the new id)
                let shift = shifts[&self.edge(ce.edge).curve.0];
                self.coedge_mut(cid).pcurve = pcurve_ids[&(ce.pcurve.0, sid.0, shift.to_bits())];
            }
            if info.reflects() {
                let lp = self.loop_mut(lid);
                lp.coedges.reverse();
                for cid in self.loop_(lid).coedges.clone() {
                    let ce = self.coedge_mut(cid);
                    ce.orientation = match ce.orientation {
                        Orientation::Forward => Orientation::Reverse,
                        Orientation::Reverse => Orientation::Forward,
                    };
                }
            }
        }
        let mut done = HashSet::new();
        for &f in &faces {
            if !done.insert(f.0) {
                continue;
            }
            let old = self.face(f).surface;
            let (_, remap, _) = &surfaces[&old.0];
            let flip = sense_flips(&info, remap);
            let face = self.face_mut(f);
            face.surface = surface_ids[&old.0];
            if flip {
                face.sense = match face.sense {
                    FaceSense::Aligned => FaceSense::AntiAligned,
                    FaceSense::AntiAligned => FaceSense::Aligned,
                };
            }
        }
        // lengths: the absolute floor follows the map's overall scale
        let scale = info.similarity.unwrap_or_else(|| info.det.abs().cbrt());
        self.tolerance.abs_floor *= scale;
        // the vertex snap: a vertex's error grows by at most the map's largest stretch,
        // bounded by the Frobenius norm when the map isn't a similarity
        let stretch = info
            .similarity
            .unwrap_or_else(|| info.cols.iter().map(|c| c.dot(*c)).sum::<f64>().sqrt());
        self.reference_length *= stretch;
        self.rebuild_indices();
        Ok(())
    }
}
