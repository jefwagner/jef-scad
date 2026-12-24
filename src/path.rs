//! Persistent contour-set value and its builder operations.
//!
//! `PathData` is immutable; every builder method clones and returns a new value.
//! The authoring arena in `py.rs` stores these snapshots behind `PathId` handles.

use crate::error::{JefScadError, Result, invalid, unsupported};
use crate::geom::Curve2;
use crate::linalg::Point2;
use crate::tolerance::Tolerance;

/// One closed or open contour. `start` is the first point; segments are
/// contiguous and the last segment ends at `start` when `closed`.
#[derive(Clone, Debug, PartialEq)]
pub struct Contour {
    pub start: Point2,
    pub segments: Vec<Curve2>,
    pub closed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathData {
    pub contours: Vec<Contour>,
}

impl Contour {
    pub fn new(start: Point2) -> Self {
        Self {
            start,
            segments: Vec::new(),
            closed: false,
        }
    }

    pub fn current_point(&self) -> Point2 {
        self.segments
            .last()
            .map(|s| s.eval(s.domain().1))
            .unwrap_or(self.start)
    }

    pub fn is_empty(&self) -> bool {
        self.segments.is_empty() && !self.closed
    }

    pub fn signed_area(&self) -> f64 {
        self.segments.iter().map(|s| s.signed_area()).sum()
    }

    pub fn append(&mut self, curve: Curve2) {
        self.segments.push(curve);
    }
}

impl PathData {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.contours.is_empty()
    }

    pub fn has_open_contour(&self) -> bool {
        self.contours.iter().any(|c| !c.closed)
    }

    /// Start a new open contour. The previous contour must be closed.
    pub fn start_contour(&self, x: f64, y: f64) -> Result<Self> {
        if let Some(last) = self.contours.last()
            && !last.closed
        {
            return Err(JefScadError::InvalidInput(
                "previous contour is not closed".into(),
            ));
        }
        let mut next = self.clone();
        next.contours.push(Contour::new(Point2::new(x, y)));
        Ok(next)
    }

    fn with_open_contour_mut<T>(
        &self,
        f: impl FnOnce(&mut Contour) -> Result<T>,
    ) -> Result<(Self, T)> {
        let mut next = self.clone();
        let contour = next
            .contours
            .last_mut()
            .ok_or_else(|| JefScadError::InvalidInput("no open contour".into()))?;
        if contour.closed {
            return Err(JefScadError::InvalidInput("no open contour".into()));
        }
        let out = f(contour)?;
        Ok((next, out))
    }

    pub fn line_to(&self, x: f64, y: f64) -> Result<Self> {
        let (next, ()) = self.with_open_contour_mut(|c| {
            let from = c.current_point();
            c.append(Curve2::line(from, Point2::new(x, y)));
            Ok(())
        })?;
        Ok(next)
    }

    pub fn quad_to(&self, cx: f64, cy: f64, x: f64, y: f64) -> Result<Self> {
        let (next, ()) = self.with_open_contour_mut(|c| {
            let from = c.current_point();
            c.append(Curve2::Quad(crate::geom::QuadBezier2 {
                p0: from,
                p1: Point2::new(cx, cy),
                p2: Point2::new(x, y),
            }));
            Ok(())
        })?;
        Ok(next)
    }

    pub fn cubic_to(&self, c1x: f64, c1y: f64, c2x: f64, c2y: f64, x: f64, y: f64) -> Result<Self> {
        let (next, ()) = self.with_open_contour_mut(|c| {
            let from = c.current_point();
            c.append(Curve2::Cubic(crate::geom::CubicBezier2 {
                p0: from,
                p1: Point2::new(c1x, c1y),
                p2: Point2::new(c2x, c2y),
                p3: Point2::new(x, y),
            }));
            Ok(())
        })?;
        Ok(next)
    }

    /// Append an arc sweeping CCW from `start_rad` to `end_rad`. The current
    /// point must already equal the arc start.
    pub fn arc_to(&self, cx: f64, cy: f64, r: f64, start_rad: f64, end_rad: f64) -> Result<Self> {
        if !(r > 0.0) {
            return invalid("arc radius must be positive");
        }
        let tau = std::f64::consts::TAU;
        let sweep = (end_rad - start_rad).rem_euclid(tau);
        let sweep = if sweep == 0.0 && end_rad > start_rad {
            tau
        } else {
            sweep
        };
        if !(sweep > 0.0 && sweep <= tau) {
            return invalid("arc sweep must be in (0, 2π] radians");
        }
        let t0 = start_rad;
        let t1 = end_rad;
        let center = Point2::new(cx, cy);
        let arc_start = center + Point2::new(r * t0.cos(), r * t0.sin());
        let tol = Tolerance::default();
        let scale = r
            .max(arc_start.u.abs())
            .max(arc_start.v.abs())
            .max(crate::tolerance::MIN_SCALE);
        let (next, ()) = self.with_open_contour_mut(|c| {
            let from = c.current_point();
            if !tol.close(from.u, arc_start.u, scale) || !tol.close(from.v, arc_start.v, scale) {
                return invalid("arc start does not match current point");
            }
            c.append(Curve2::Arc(crate::geom::Arc2 {
                center,
                radius: r,
                t0,
                t1: if sweep == tau { t0 + tau } else { t1 },
            }));
            Ok(())
        })?;
        Ok(next)
    }

    /// Append an elliptical arc: `center + R(rotation) (rx cos t, ry sin t)` for
    /// `t` from `start` to `end` (eccentric anomaly, radians; counter-clockwise when
    /// `end > start`, clockwise otherwise). `rotation` turns the `rx` semi-axis away
    /// from +u. The current point must already equal the arc start.
    pub fn ellipse_arc_to(
        &self,
        cx: f64,
        cy: f64,
        rx: f64,
        ry: f64,
        rotation: f64,
        start: f64,
        end: f64,
    ) -> Result<Self> {
        if !(rx > 0.0 && ry > 0.0) {
            return invalid("ellipse radii must be positive");
        }
        let tau = std::f64::consts::TAU;
        let sweep = (end - start).rem_euclid(tau);
        let sweep = if sweep == 0.0 && end > start {
            tau
        } else {
            sweep
        };
        if !(sweep > 0.0 && sweep <= tau) {
            return invalid("elliptical arc sweep must be in (0, 2π] radians");
        }
        let ellipse = crate::geom::Ellipse2 {
            center: Point2::new(cx, cy),
            rx,
            ry,
            rot: rotation,
            t0: start,
            t1: if sweep == tau { start + tau } else { end },
        };
        let arc_start = Curve2::Ellipse(ellipse).eval(start);
        let tol = Tolerance::default();
        let scale = rx
            .max(ry)
            .max(arc_start.u.abs())
            .max(arc_start.v.abs())
            .max(crate::tolerance::MIN_SCALE);
        let (next, ()) = self.with_open_contour_mut(|c| {
            let from = c.current_point();
            if !tol.close(from.u, arc_start.u, scale) || !tol.close(from.v, arc_start.v, scale) {
                return invalid("arc start does not match current point");
            }
            c.append(Curve2::Ellipse(ellipse));
            Ok(())
        })?;
        Ok(next)
    }

    /// Close the open contour with a straight segment if needed.
    pub fn close(&self) -> Result<Self> {
        let (next, ()) = self.with_open_contour_mut(|c| {
            let cur = c.current_point();
            // An arc that returns to the start only up to roundoff
            // (cos 2π, sin 2π) closes without a zero-length segment; a
            // degenerate edge would break the b-rep. The tolerance is relative
            // to the coordinates involved.
            let scale = cur
                .u
                .abs()
                .max(cur.v.abs())
                .max(c.start.u.abs())
                .max(c.start.v.abs())
                .max(crate::tolerance::MIN_SCALE);
            let tol = Tolerance::default();
            let closed_up_to_roundoff =
                tol.close(cur.u, c.start.u, scale) && tol.close(cur.v, c.start.v, scale);
            if cur.distance(c.start) > 0.0 && !closed_up_to_roundoff {
                c.append(Curve2::line(cur, c.start));
            }
            c.closed = true;
            Ok(())
        })?;
        Ok(next)
    }

    /// Validate that every contour is closed and has non-zero signed area.
    /// Returns the same value on success (no allocation).
    pub fn finish(self) -> Result<Self> {
        for (i, c) in self.contours.iter().enumerate() {
            if !c.closed {
                return invalid(format!("contour {i} is not closed"));
            }
            if c.signed_area().abs() <= 0.0 {
                return invalid(format!("contour {i} has zero area"));
            }
        }
        Ok(self)
    }

    /// The same contours with each full-turn arc or elliptical arc split into two
    /// half turns. A b-rep edge needs two distinct end vertices: one segment that
    /// closes on itself would become an edge from a vertex to itself, which the
    /// booleans cannot cut and split as they do a circle made of two arcs (the
    /// kernel's own circles). Used for a boolean's operands; the `Path2D` keeps
    /// the segments its author gave, and a primitive alone keeps its seamed face.
    pub fn with_full_turns_split(&self) -> Self {
        let tau = std::f64::consts::TAU;
        let full = |t0: f64, t1: f64| (t1 - t0).abs() >= tau * (1.0 - 1e-12);
        let mut next = self.clone();
        for c in &mut next.contours {
            let mut segments = Vec::with_capacity(c.segments.len() + 1);
            for seg in &c.segments {
                match *seg {
                    Curve2::Arc(a) if full(a.t0, a.t1) => {
                        let mid = 0.5 * (a.t0 + a.t1);
                        segments.push(Curve2::Arc(crate::geom::Arc2 { t1: mid, ..a }));
                        segments.push(Curve2::Arc(crate::geom::Arc2 { t0: mid, ..a }));
                    }
                    Curve2::Ellipse(e) if full(e.t0, e.t1) => {
                        let mid = 0.5 * (e.t0 + e.t1);
                        segments.push(Curve2::Ellipse(crate::geom::Ellipse2 { t1: mid, ..e }));
                        segments.push(Curve2::Ellipse(crate::geom::Ellipse2 { t0: mid, ..e }));
                    }
                    ref other => segments.push(other.clone()),
                }
            }
            c.segments = segments;
        }
        next
    }

    pub fn area(&self) -> Result<f64> {
        if self.has_open_contour() {
            return invalid("path has open contours");
        }
        Ok(self.contours.iter().map(|c| c.signed_area()).sum())
    }

    pub fn bounds(&self) -> Result<(Point2, Point2)> {
        if self.contours.is_empty() {
            return invalid("empty path");
        }
        let mut lo = Point2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Point2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for c in &self.contours {
            for s in &c.segments {
                let (a, b) = s.bbox();
                lo = Point2::new(lo.u.min(a.u), lo.v.min(a.v));
                hi = Point2::new(hi.u.max(b.u), hi.v.max(b.v));
            }
        }
        Ok((lo, hi))
    }

    pub fn bbox_diagonal(&self) -> f64 {
        self.bounds().map(|(lo, hi)| hi.distance(lo)).unwrap_or(0.0)
    }

    /// Reverse one contour's orientation.
    pub fn reverse_contour(&self, index: usize) -> Result<Self> {
        let contour = self
            .contours
            .get(index)
            .ok_or_else(|| JefScadError::InvalidInput(format!("no contour {index}")))?;
        let mut rev = Contour::new(contour.current_point());
        for seg in contour.segments.iter().rev() {
            rev.append(reverse_curve(seg));
        }
        rev.closed = contour.closed;
        let mut next = self.clone();
        next.contours[index] = rev;
        Ok(next)
    }

    /// Scale the whole path uniformly about the origin.
    pub fn scaled(&self, s: f64) -> Self {
        let mut next = self.clone();
        for c in &mut next.contours {
            c.start = c.start * s;
            for seg in &mut c.segments {
                *seg = scale_curve(seg, s);
            }
        }
        next
    }

    /// The path under the linear map `l` (row-major 2x2, positive determinant): lines
    /// and Béziers map their control points, a circle or an ellipse becomes an
    /// ellipse (or a circle again when the map is conformal). The contour winding is
    /// kept, so the map must not reflect.
    pub fn linear_mapped(&self, l: [[f64; 2]; 2]) -> Result<Self> {
        let det = l[0][0] * l[1][1] - l[0][1] * l[1][0];
        if !(det > 0.0) {
            return unsupported(
                "a reflected (negative-determinant) map of a profile is not supported",
            );
        }
        let mut next = self.clone();
        for c in &mut next.contours {
            c.start = apply2(l, c.start);
            let mut out = Vec::with_capacity(c.segments.len());
            for seg in &c.segments {
                out.push(map_curve_linear(seg, l)?);
            }
            c.segments = out;
        }
        Ok(next)
    }

    pub fn translated(&self, du: f64, dv: f64) -> Self {
        let mut next = self.clone();
        for c in &mut next.contours {
            c.start = c.start + Point2::new(du, dv);
            for seg in &mut c.segments {
                *seg = translate_curve(seg, du, dv);
            }
        }
        next
    }

    /// Concatenate another closed contour set after this one.
    pub fn appended(&self, other: &Self) -> Result<Self> {
        if self.has_open_contour() || other.has_open_contour() {
            return invalid("path has open contours");
        }
        let mut next = self.clone();
        next.contours.extend(other.contours.iter().cloned());
        Ok(next)
    }

    /// Split a closed contour set into single-outer components, carrying each
    /// outer contour's holes with it. Disjoint islands become separate paths.
    pub fn components(&self) -> Result<Vec<Self>> {
        if self.has_open_contour() {
            return invalid("path has open contours");
        }
        if self.contours.is_empty() {
            return Ok(Vec::new());
        }
        let nesting = self.nesting()?;
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut outer_areas: Vec<f64> = Vec::new();
        for (i, n) in nesting.iter().enumerate() {
            if n.is_outer {
                groups.push(vec![i]);
                outer_areas.push(n.signed_area.abs());
            }
        }
        if groups.is_empty() {
            return Ok(Vec::new());
        }

        for (i, n) in nesting.iter().enumerate() {
            if n.is_outer {
                continue;
            }
            let contour = &self.contours[i];
            let representative = contour
                .segments
                .first()
                .map(|s| s.eval(s.domain().0))
                .ok_or_else(|| JefScadError::InvalidInput("contour has no segments".into()))?;
            let owner = groups
                .iter()
                .enumerate()
                .filter(|(_, group)| {
                    point_in_contour_approx(representative, &self.contours[group[0]])
                })
                .min_by(|(ia, _), (ib, _)| outer_areas[*ia].total_cmp(&outer_areas[*ib]))
                .map(|(gi, _)| gi);
            let Some(owner) = owner else {
                // most often it lies partly outside: say that, if so
                self.validate_apart()?;
                return invalid(format!("cannot assign contour {i} to an outer contour"));
            };
            groups[owner].push(i);
        }

        let mut out = Vec::with_capacity(groups.len());
        for group in groups {
            let mut component = PathData::new();
            component.contours = group
                .into_iter()
                .map(|i| self.contours[i].clone())
                .collect();
            out.push(component.finish()?);
        }
        Ok(out)
    }

    /// Approximate even-odd point-in-path test over sampled contours.
    /// Used only for nesting classification and winding validation.
    pub fn contains_point_approx(&self, p: Point2) -> bool {
        let mut inside = false;
        for c in &self.contours {
            if point_in_contour_approx(p, c) {
                inside = !inside;
            }
        }
        inside
    }

    /// Nesting depth (number of other contours containing a representative
    /// interior point) and the winding sign of each contour.
    pub fn nesting(&self) -> Result<Vec<ContourNesting>> {
        let diag = self.bbox_diagonal().max(crate::tolerance::MIN_SCALE);
        let tol = Tolerance::default();
        let mut reps = Vec::with_capacity(self.contours.len());
        for c in &self.contours {
            reps.push(representative_point(c, diag, &tol)?);
        }
        let mut out = Vec::with_capacity(self.contours.len());
        for (i, rep) in reps.iter().enumerate() {
            let mut depth = 0usize;
            for (j, other) in self.contours.iter().enumerate() {
                if i == j {
                    continue;
                }
                if point_in_contour_approx(*rep, other) {
                    depth += 1;
                }
            }
            out.push(ContourNesting {
                depth,
                is_outer: depth.is_multiple_of(2),
                signed_area: self.contours[i].signed_area(),
            });
        }
        Ok(out)
    }

    /// An error if two contours overlap: each must be apart from the others, or inside or around
    /// them. A letter and its mark can overlap in a font ("Ç", "ş").
    ///
    /// Two contours overlap when one has points clearly inside and points clearly outside the
    /// other. "Clearly" is farther than the chords of the sampled curves can be from the curves,
    /// so contours that touch, or run close to each other, pass.
    pub fn validate_apart(&self) -> Result<()> {
        if self.contours.len() < 2 {
            return Ok(());
        }
        // 32 chords to a segment of up to a full turn: less than 0.5% of its size off
        let tol = Tolerance {
            eps_rel: 5e-3,
            ..Tolerance::default()
        };
        let outlines = crate::pip2d::sampled_path(self);
        let points: Vec<Vec<Point2>> = self
            .contours
            .iter()
            .map(|c| {
                let at = |s: &Curve2, i: u32| {
                    let (t0, t1) = s.domain();
                    s.eval(t0 + (t1 - t0) * f64::from(i) / 16.0)
                };
                c.segments
                    .iter()
                    .flat_map(|s| (0..16).map(move |i| at(s, i)))
                    .collect()
            })
            .collect();
        for (i, own) in points.iter().enumerate() {
            for (j, other) in outlines.iter().enumerate() {
                if i == j {
                    continue;
                }
                let other = std::slice::from_ref(other);
                let (mut inside, mut outside) = (false, false);
                for &p in own {
                    match crate::pip2d::classify_sampled(p, other, &tol) {
                        Ok(crate::pip2d::Containment::Inside) => inside = true,
                        Ok(crate::pip2d::Containment::Outside) => outside = true,
                        _ => {}
                    }
                    if inside && outside {
                        return invalid(format!(
                            "contours {} and {} overlap: the outlines of a path must be apart, or \
                             one inside the other (some letters with a mark, such as \"Ç\", are \
                             drawn as two that overlap)",
                            i.min(j),
                            i.max(j)
                        ));
                    }
                }
            }
        }
        Ok(())
    }

    /// Validate outer CCW / hole CW against nesting depth.
    pub fn validate_winding(&self) -> Result<Vec<ContourNesting>> {
        let nesting = self.nesting()?;
        for (i, n) in nesting.iter().enumerate() {
            let ok = if n.is_outer {
                n.signed_area > 0.0
            } else {
                n.signed_area < 0.0
            };
            if !ok {
                return invalid(format!(
                    "contour {i} winding does not match nesting (outer={})",
                    n.is_outer
                ));
            }
        }
        Ok(nesting)
    }

    /// Force outer contours CCW and holes CW based on nesting depth.
    pub fn normalized_by_nesting(&self) -> Result<Self> {
        let nesting = self.nesting()?;
        let mut out = self.clone();
        for (i, n) in nesting.iter().enumerate() {
            let want_ccw = n.is_outer;
            let is_ccw = n.signed_area > 0.0;
            if want_ccw != is_ccw {
                out = out.reverse_contour(i)?;
            }
        }
        out.finish()
    }

    /// Normalize winding, uniformly scale so `max(width, height) =
    /// target_size * (1 - 2*margin)`, and center the bbox at the origin.
    pub fn prepare_glyph(&self, target_size: f64, margin: f64) -> Result<Self> {
        if !(target_size > 0.0) {
            return invalid("target_size must be positive");
        }
        if !(0.0..0.5).contains(&margin) {
            return invalid("margin must be in [0, 0.5)");
        }
        let normalized = self.normalized_by_nesting()?;
        let (lo, hi) = normalized.bounds()?;
        let width = hi.u - lo.u;
        let height = hi.v - lo.v;
        let extent = width.max(height);
        if !(extent > 0.0) {
            return invalid("glyph has zero extent");
        }
        let scale = target_size * (1.0 - 2.0 * margin) / extent;
        let center = Point2::new(0.5 * (lo.u + hi.u), 0.5 * (lo.v + hi.v));
        let mut out = normalized.scaled(scale);
        for c in &mut out.contours {
            c.start = c.start - center * scale;
            for seg in &mut c.segments {
                *seg = translate_curve(seg, -(center.u * scale), -(center.v * scale));
            }
        }
        out.finish()
    }

    /// Require exactly one outer contour (Tier 1 extrusion).
    pub fn single_outer(&self) -> Result<usize> {
        let nesting = self.validate_winding()?;
        let outers: Vec<usize> = nesting
            .iter()
            .enumerate()
            .filter(|(_, n)| n.is_outer)
            .map(|(i, _)| i)
            .collect();
        if outers.len() != 1 {
            return unsupported("multi-outer extrusion is not implemented in Tier 1");
        }
        Ok(outers[0])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ContourNesting {
    pub depth: usize,
    pub is_outer: bool,
    pub signed_area: f64,
}

fn representative_point(c: &Contour, diag: f64, tol: &Tolerance) -> Result<Point2> {
    let seg = c
        .segments
        .first()
        .ok_or_else(|| JefScadError::InvalidInput("contour has no segments".into()))?;
    let (t0, _) = seg.domain();
    let p = seg.eval(t0);
    let d = seg.dt(t0);
    let n = d
        .normalize()
        .ok_or_else(|| JefScadError::InvalidInput("degenerate contour segment".into()))?;
    let area = c.signed_area();
    // Left normal for CCW contours, right normal for CW.
    let inward = if area >= 0.0 { n.perp() } else { -n.perp() };
    let offset = (tol.eps_rel * diag).max(1e-9 * diag);
    Ok(p + inward * offset)
}

fn point_in_contour_approx(p: Point2, c: &Contour) -> bool {
    // Even-odd ray cast along +u over a 32-sample polyline per segment.
    //
    // The polyline is closed by construction: each segment continues from the
    // previous segment's last sample instead of re-evaluating its own start,
    // and the last sample joins the first. Adjacent segments can disagree at a
    // joint by an ulp (curves translated or scaled separately, an arc ending
    // at cos 2π, sin 2π); with an open polyline, a ray through such a joint
    // counts one crossing too few or too many. The half-open crossing rule is
    // exact for a closed polyline wherever the ray falls, including exactly at
    // a vertex height, which is where a translated copy of the same glyph puts
    // it ("11": the start of one "1" is level with the twin's vertex).
    let mut inside = false;
    let mut first: Option<Point2> = None;
    let mut prev = Point2::new(0.0, 0.0);
    for seg in &c.segments {
        let (t0, t1) = seg.domain();
        let n = 32;
        if first.is_none() {
            prev = seg.eval(t0);
            first = Some(prev);
        }
        for i in 1..=n {
            let t = t0 + (t1 - t0) * i as f64 / n as f64;
            let cur = seg.eval(t);
            if crosses_ray(p, prev, cur) {
                inside = !inside;
            }
            prev = cur;
        }
    }
    if first.is_some_and(|first| crosses_ray(p, prev, first)) {
        inside = !inside;
    }
    inside
}

fn crosses_ray(p: Point2, a: Point2, b: Point2) -> bool {
    // Ray from p along +u; count crossings strictly above p.v on one side.
    let (y0, y1) = (a.v, b.v);
    if (y0 > p.v) == (y1 > p.v) {
        return false;
    }
    let x = a.u + (p.v - y0) / (y1 - y0) * (b.u - a.u);
    x > p.u
}

fn reverse_curve(c: &Curve2) -> Curve2 {
    match c.clone() {
        Curve2::Line(l) => Curve2::line(l.p1, l.p0),
        Curve2::Arc(a) => Curve2::Arc(crate::geom::Arc2 {
            center: a.center,
            radius: a.radius,
            t0: a.t1,
            t1: a.t0,
        }),
        Curve2::Ellipse(e) => Curve2::Ellipse(crate::geom::Ellipse2 {
            t0: e.t1,
            t1: e.t0,
            ..e
        }),
        Curve2::Quad(q) => Curve2::Quad(crate::geom::QuadBezier2 {
            p0: q.p2,
            p1: q.p1,
            p2: q.p0,
        }),
        Curve2::Cubic(cu) => Curve2::Cubic(crate::geom::CubicBezier2 {
            p0: cu.p3,
            p1: cu.p2,
            p2: cu.p1,
            p3: cu.p0,
        }),
        Curve2::Ssi(s) => Curve2::Ssi(s.reversed()),
        Curve2::Numeric(n) => Curve2::Numeric(n.reversed()),
    }
}

fn apply2(l: [[f64; 2]; 2], p: Point2) -> Point2 {
    Point2::new(l[0][0] * p.u + l[0][1] * p.v, l[1][0] * p.u + l[1][1] * p.v)
}

/// A conic `c + a cos t + b sin t` under `l`, as an ellipse (a circle when conformal).
fn map_conic(
    l: [[f64; 2]; 2],
    c: Point2,
    a: Point2,
    b: Point2,
    t0: f64,
    t1: f64,
) -> Result<Curve2> {
    let (c2, a2, b2) = (apply2(l, c), apply2(l, a), apply2(l, b));
    let Some(e) = crate::geom::Ellipse2::from_conjugate(c2, a2, b2, t0, t1) else {
        return unsupported("a degenerate (rank-deficient) map of a profile is not supported");
    };
    if (e.rx - e.ry).abs() <= 1e-12 * e.rx.max(e.ry) {
        // a circle: `center + r (cos(t + rot), sin(t + rot))`
        return Ok(Curve2::Arc(crate::geom::Arc2 {
            center: e.center,
            radius: e.rx,
            t0: e.t0 + e.rot,
            t1: e.t1 + e.rot,
        }));
    }
    Ok(Curve2::Ellipse(e))
}

fn map_curve_linear(c: &Curve2, l: [[f64; 2]; 2]) -> Result<Curve2> {
    Ok(match c.clone() {
        Curve2::Line(ln) => Curve2::line(apply2(l, ln.p0), apply2(l, ln.p1)),
        Curve2::Quad(q) => Curve2::Quad(crate::geom::QuadBezier2 {
            p0: apply2(l, q.p0),
            p1: apply2(l, q.p1),
            p2: apply2(l, q.p2),
        }),
        Curve2::Cubic(cu) => Curve2::Cubic(crate::geom::CubicBezier2 {
            p0: apply2(l, cu.p0),
            p1: apply2(l, cu.p1),
            p2: apply2(l, cu.p2),
            p3: apply2(l, cu.p3),
        }),
        Curve2::Arc(a) => map_conic(
            l,
            a.center,
            Point2::new(a.radius, 0.0),
            Point2::new(0.0, a.radius),
            a.t0,
            a.t1,
        )?,
        Curve2::Ellipse(e) => {
            let (ex, ey) = e.axes();
            map_conic(l, e.center, ex * e.rx, ey * e.ry, e.t0, e.t1)?
        }
        Curve2::Ssi(_) | Curve2::Numeric(_) => {
            return unsupported("a numeric curve cannot be a profile segment");
        }
    })
}

fn scale_curve(c: &Curve2, s: f64) -> Curve2 {
    match c.clone() {
        Curve2::Line(l) => Curve2::line(l.p0 * s, l.p1 * s),
        Curve2::Arc(a) => Curve2::Arc(crate::geom::Arc2 {
            center: a.center * s,
            radius: a.radius * s,
            t0: a.t0,
            t1: a.t1,
        }),
        Curve2::Ellipse(e) => Curve2::Ellipse(crate::geom::Ellipse2 {
            center: e.center * s,
            rx: e.rx * s,
            ry: e.ry * s,
            ..e
        }),
        Curve2::Quad(q) => Curve2::Quad(crate::geom::QuadBezier2 {
            p0: q.p0 * s,
            p1: q.p1 * s,
            p2: q.p2 * s,
        }),
        Curve2::Cubic(cu) => Curve2::Cubic(crate::geom::CubicBezier2 {
            p0: cu.p0 * s,
            p1: cu.p1 * s,
            p2: cu.p2 * s,
            p3: cu.p3 * s,
        }),
        Curve2::Ssi(s) => Curve2::Ssi(s),
        Curve2::Numeric(n) => Curve2::Numeric(n),
    }
}

fn translate_curve(c: &Curve2, du: f64, dv: f64) -> Curve2 {
    let d = Point2::new(du, dv);
    match c.clone() {
        Curve2::Line(l) => Curve2::line(l.p0 + d, l.p1 + d),
        Curve2::Arc(a) => Curve2::Arc(crate::geom::Arc2 {
            center: a.center + d,
            radius: a.radius,
            t0: a.t0,
            t1: a.t1,
        }),
        Curve2::Ellipse(e) => Curve2::Ellipse(crate::geom::Ellipse2 {
            center: e.center + d,
            ..e
        }),
        Curve2::Quad(q) => Curve2::Quad(crate::geom::QuadBezier2 {
            p0: q.p0 + d,
            p1: q.p1 + d,
            p2: q.p2 + d,
        }),
        Curve2::Cubic(cu) => Curve2::Cubic(crate::geom::CubicBezier2 {
            p0: cu.p0 + d,
            p1: cu.p1 + d,
            p2: cu.p2 + d,
            p3: cu.p3 + d,
        }),
        Curve2::Ssi(s) => Curve2::Ssi(s),
        Curve2::Numeric(n) => Curve2::Numeric(n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_turns_are_split_into_half_turns_when_compiled() {
        let tau = std::f64::consts::TAU;
        let path = PathData::new()
            .start_contour(1.0, 0.0)
            .unwrap()
            .arc_to(0.0, 0.0, 1.0, 0.0, tau)
            .unwrap()
            .close()
            .unwrap()
            .start_contour(4.0, 0.0)
            .unwrap()
            .ellipse_arc_to(3.0, 0.0, 1.0, 0.5, 0.0, 0.0, tau)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        assert_eq!(path.contours[0].segments.len(), 1);
        let split = path.with_full_turns_split();
        for (c, before) in split.contours.iter().zip(&path.contours) {
            assert_eq!(c.segments.len(), 2);
            // contiguous, closed, and the same area
            let (a, b) = (&c.segments[0], &c.segments[1]);
            assert!(a.eval(a.domain().1).distance(b.eval(b.domain().0)) < 1e-15);
            assert!(b.eval(b.domain().1).distance(c.start) < 1e-12);
            assert!((c.signed_area() - before.signed_area()).abs() < 1e-12);
        }
        // a path of half turns is unchanged
        let halves = split.with_full_turns_split();
        assert_eq!(halves, split);
    }

    fn square() -> PathData {
        PathData::new()
            .start_contour(0.0, 0.0)
            .unwrap()
            .line_to(10.0, 0.0)
            .unwrap()
            .line_to(10.0, 10.0)
            .unwrap()
            .line_to(0.0, 10.0)
            .unwrap()
            .close()
            .unwrap()
    }

    #[test]
    fn value_semantics_of_builder() {
        let p0 = PathData::new();
        let p1 = p0.start_contour(0.0, 0.0).unwrap();
        let p2 = p1.line_to(10.0, 0.0).unwrap();
        let p3 = p2.line_to(10.0, 10.0).unwrap();
        let p4 = p3.line_to(0.0, 10.0).unwrap();
        assert!(p0.contours.is_empty());
        assert_eq!(p1.contours.len(), 1);
        assert!(!p1.contours[0].closed);
        assert_eq!(p2.contours[0].segments.len(), 1);
        assert!(p1.start_contour(0.0, 0.0).is_err());
        assert!(p2.area().is_err());
        let p5 = p4.close().unwrap().finish().unwrap();
        assert!((p5.area().unwrap() - 100.0).abs() < 1e-12);
        assert!(!p4.contours[0].closed);
    }

    #[test]
    fn finish_rejects_open_and_zero_area() {
        let open = PathData::new().start_contour(0.0, 0.0).unwrap();
        assert!(open.finish().is_err());
        let zero = PathData::new()
            .start_contour(0.0, 0.0)
            .unwrap()
            .line_to(1.0, 0.0)
            .unwrap()
            .line_to(2.0, 0.0)
            .unwrap()
            .close()
            .unwrap();
        assert!(zero.finish().is_err());
    }

    #[test]
    fn signed_area_of_square() {
        let p = square().finish().unwrap();
        assert!((p.area().unwrap() - 100.0).abs() < 1e-12);
        let (lo, hi) = p.bounds().unwrap();
        assert_eq!(lo, Point2::new(0.0, 0.0));
        assert_eq!(hi, Point2::new(10.0, 10.0));
    }

    #[test]
    fn arc_segment_area_is_exact() {
        // Quarter disc: square corner plus arc.
        let p = PathData::new()
            .start_contour(0.0, 0.0)
            .unwrap()
            .line_to(2.0, 0.0)
            .unwrap()
            .arc_to(0.0, 0.0, 2.0, 0.0, std::f64::consts::FRAC_PI_2)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        let expected = std::f64::consts::PI; // quarter of pi*r^2 with r=2
        assert!((p.area().unwrap() - expected).abs() < 1e-9);
    }

    #[test]
    fn quadratic_winding_area() {
        // A "lens" formed by a line and a quadratic bulge: area is exact.
        let p = PathData::new()
            .start_contour(0.0, 0.0)
            .unwrap()
            .line_to(2.0, 0.0)
            .unwrap()
            .quad_to(1.0, 2.0, 0.0, 0.0)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        // Integral for the quad returning to the start via control (1,2):
        // area = 2/3 * base * height with base 2, height 1 (apex of quad at t=.5
        // is (1,1)); area = 4/3.
        assert!((p.area().unwrap() - 4.0 / 3.0).abs() < 1e-12);
    }

    #[test]
    fn nesting_and_winding_validation() {
        let mut p = square();
        // Add a CW hole.
        p = p
            .start_contour(3.0, 3.0)
            .unwrap()
            .line_to(3.0, 7.0)
            .unwrap()
            .line_to(7.0, 7.0)
            .unwrap()
            .line_to(7.0, 3.0)
            .unwrap()
            .close()
            .unwrap();
        let p = p.finish().unwrap();
        let nesting = p.validate_winding().unwrap();
        assert!(nesting[0].is_outer && nesting[0].depth == 0);
        assert!(!nesting[1].is_outer && nesting[1].depth == 1);
        assert!(p.single_outer().is_ok());
    }

    #[test]
    fn wrong_hole_winding_is_rejected() {
        let mut p = square();
        p = p
            .start_contour(3.0, 3.0)
            .unwrap()
            .line_to(7.0, 3.0)
            .unwrap()
            .line_to(7.0, 7.0)
            .unwrap()
            .line_to(3.0, 7.0)
            .unwrap()
            .close()
            .unwrap();
        let p = p.finish().unwrap();
        assert!(p.validate_winding().is_err());
    }

    #[test]
    fn reverse_contour_flips_area() {
        let p = square().finish().unwrap();
        let r = p.reverse_contour(0).unwrap();
        assert!((r.area().unwrap() + 100.0).abs() < 1e-12);
    }

    #[test]
    fn append_combines_closed_paths_and_rejects_open_paths() {
        let a = square().finish().unwrap();
        let b = a.translated(20.0, 0.0);
        let c = a.appended(&b).unwrap();
        assert_eq!(c.contours.len(), 2);
        assert!((c.area().unwrap() - 200.0).abs() < 1e-12);

        let open = PathData::new().start_contour(0.0, 0.0).unwrap();
        assert!(a.appended(&open).is_err());
    }

    #[test]
    fn components_split_islands() {
        let a = square().finish().unwrap();
        let b = a.translated(20.0, 0.0);
        let c = a.appended(&b).unwrap();
        let parts = c.components().unwrap();
        assert_eq!(parts.len(), 2);
        assert!((parts[0].area().unwrap() - 100.0).abs() < 1e-12);
        assert!((parts[1].area().unwrap() - 100.0).abs() < 1e-12);
    }

    #[test]
    fn full_circle_from_two_arcs_closes_without_a_zero_length_segment() {
        let pi = std::f64::consts::PI;
        let p = PathData::new()
            .start_contour(1.0, 0.0)
            .unwrap()
            .arc_to(0.0, 0.0, 1.0, 0.0, pi)
            .unwrap()
            .arc_to(0.0, 0.0, 1.0, pi, 2.0 * pi)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        assert_eq!(p.contours[0].segments.len(), 2);
        assert!((p.area().unwrap() - pi).abs() < 1e-12);
    }

    #[test]
    fn arc_annulus_nests_despite_roundoff_gaps() {
        let pi = std::f64::consts::PI;
        let p = PathData::new()
            .start_contour(2.0, 0.0)
            .unwrap()
            .arc_to(0.0, 0.0, 2.0, 0.0, pi)
            .unwrap()
            .arc_to(0.0, 0.0, 2.0, pi, 2.0 * pi)
            .unwrap()
            .close()
            .unwrap()
            .start_contour(1.0, 0.0)
            .unwrap()
            .arc_to(0.0, 0.0, 1.0, 2.0 * pi, pi)
            .unwrap()
            .arc_to(0.0, 0.0, 1.0, pi, 0.0)
            .unwrap()
            .close()
            .unwrap()
            .finish()
            .unwrap();
        let nesting = p.validate_winding().unwrap();
        assert!(nesting[0].is_outer && !nesting[1].is_outer);
        assert!((p.area().unwrap() - 3.0 * pi).abs() < 1e-12);
    }
    #[test]
    fn a_ray_through_an_ulp_gap_at_a_joint_still_counts_parity() {
        // The ray from (0.5, 0) runs exactly level with the joint at y = 0 on
        // the right-hand side, where the two segments miss each other by an
        // ulp. The point is inside; an open polyline counted zero crossings.
        let eps = f64::EPSILON;
        let c = Contour {
            start: Point2::new(0.0, -1.0),
            segments: vec![
                Curve2::line(Point2::new(0.0, -1.0), Point2::new(2.0, -1.0)),
                Curve2::line(Point2::new(2.0, -1.0), Point2::new(2.0, eps)),
                Curve2::line(Point2::new(2.0, 0.0), Point2::new(2.0, 1.0)),
                Curve2::line(Point2::new(2.0, 1.0), Point2::new(0.0, 1.0)),
                Curve2::line(Point2::new(0.0, 1.0), Point2::new(0.0, -1.0)),
            ],
            closed: true,
        };
        assert!(point_in_contour_approx(Point2::new(0.5, 0.0), &c));
        assert!(!point_in_contour_approx(Point2::new(-0.5, 0.0), &c));
    }

    #[test]
    fn repeated_glyphs_are_separate_outers_at_every_size() {
        // "11": each "1" starts on a vertical edge, so its representative
        // point's ray runs level with the twin's matching vertex.
        let font =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/DejaVuSans.ttf");
        for text in ["11", "111", "1111", "88"] {
            for size in [0.05, 0.1, 0.3, 1.0, 1e-3, 1e3] {
                let p = crate::font::text_path(&font, text, Some(size), 0.15).unwrap();
                let nesting = p.validate_winding().unwrap();
                let outers = nesting.iter().filter(|n| n.is_outer).count();
                let glyphs = text.chars().count();
                assert_eq!(outers, glyphs, "{text:?} at {size}");
                assert_eq!(p.components().unwrap().len(), glyphs, "{text:?} at {size}");
            }
        }
    }

    #[test]
    fn overlapping_contours_are_told_from_touching_and_nested_ones() {
        let rect = |u0: f64, v0: f64, u1: f64, v1: f64| {
            let p = PathData::new().start_contour(u0, v0).unwrap();
            let p = p.line_to(u1, v0).unwrap().line_to(u1, v1).unwrap();
            p.line_to(u0, v1).unwrap().close().unwrap()
        };
        let with = |other: PathData| rect(0.0, 0.0, 4.0, 4.0).appended(&other).unwrap();
        for apart in [
            rect(5.0, 0.0, 6.0, 1.0),
            rect(1.0, 1.0, 2.0, 2.0),
            rect(4.0, 1.0, 5.0, 2.0),
            rect(-1.0, -1.0, 5.0, 5.0),
        ] {
            with(apart).validate_apart().unwrap();
        }
        let error = with(rect(3.0, 1.0, 6.0, 2.0)).validate_apart().unwrap_err();
        assert!(
            error.to_string().contains("contours 0 and 1 overlap"),
            "{error}"
        );
    }
}
