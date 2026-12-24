//! TrueType glyph outline ingestion via `ttf-parser`.

use std::path::Path;

use ttf_parser::{Face, GlyphId, OutlineBuilder};

use crate::error::{JefScadError, Result, invalid};
use crate::geom::Curve2;
use crate::linalg::Point2;
use crate::path::{Contour, PathData};

fn read_font(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path)
        .map_err(|e| JefScadError::Io(format!("cannot read font {}: {e}", path.display())))
}

/// Read a glyph outline and return it with the em normalized to 1.0 and y up.
///
/// The contours keep the font's own winding (TrueType: outer contours clockwise).
pub fn glyph_path(font_path: &Path, character: char) -> Result<PathData> {
    let data = read_font(font_path)?;
    let face = Face::parse(&data, 0)
        .map_err(|e| JefScadError::InvalidInput(format!("cannot parse font: {e}")))?;
    let gid = face
        .glyph_index(character)
        .ok_or_else(|| JefScadError::InvalidInput(format!("glyph not found: {character:?}")))?;
    let scale = 1.0 / face.units_per_em().max(1) as f64;
    let data = outline_glyph(&face, gid, scale)?;
    if data.contours.is_empty() {
        return invalid(format!("glyph {character:?} has an empty outline"));
    }
    Ok(data)
}

/// Lay out a short string with the font's horizontal advances.
///
/// Coordinates are in em units (y up). Newlines stack lines downwards using the
/// font's line height, and each line is centered horizontally. With
/// `target_size`, the finished block is also scaled and centered, by
/// `PathData::prepare_glyph`. Outer contours are CCW and holes CW either way.
pub fn text_path(
    font_path: &Path,
    text: &str,
    target_size: Option<f64>,
    margin: f64,
) -> Result<PathData> {
    let data = read_font(font_path)?;
    let face = Face::parse(&data, 0)
        .map_err(|e| JefScadError::InvalidInput(format!("cannot parse font: {e}")))?;
    let scale = 1.0 / face.units_per_em().max(1) as f64;
    let line_height = {
        let h = face.height() as f64 * scale;
        if h > 0.0 { h } else { 1.0 }
    };

    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut block = PathData::new();
    for (line_index, line) in normalized.split('\n').enumerate() {
        let mut line_path = PathData::new();
        let mut pen = 0.0;
        for character in line.chars() {
            let gid = face.glyph_index(character).ok_or_else(|| {
                JefScadError::InvalidInput(format!("glyph not found: {character:?}"))
            })?;
            let glyph = outline_glyph(&face, gid, scale)?;
            if !glyph.contours.is_empty() {
                line_path = line_path.appended(&glyph.translated(pen, 0.0))?;
            }
            pen += face.glyph_hor_advance(gid).unwrap_or(0) as f64 * scale;
        }
        if line_path.contours.is_empty() {
            continue;
        }
        let (lo, hi) = line_path.bounds()?;
        let line_path =
            line_path.translated(-0.5 * (lo.u + hi.u), -(line_index as f64) * line_height);
        block = block.appended(&line_path)?;
    }

    if block.contours.is_empty() {
        return invalid("text has no outline");
    }
    match target_size {
        Some(size) => block.prepare_glyph(size, margin),
        None => block.normalized_by_nesting(),
    }
}

fn outline_glyph(face: &Face<'_>, gid: GlyphId, scale: f64) -> Result<PathData> {
    let mut sink = PathSink {
        data: PathData::new(),
        scale,
        error: None,
    };
    let _ = face.outline_glyph(gid, &mut sink);
    if let Some(e) = sink.error {
        return Err(e);
    }
    let mut data = sink.data;
    drop_strays(&mut data);
    data.finish()
}

/// Take out what a font holds beside its outline, and what would not be an outline: contours that
/// enclose nothing (an anchor for accents, one point, in "u" of DejaVu Sans) and lines from a
/// point to itself ("a" in DejaVu Serif Italic repeats one).
fn drop_strays(data: &mut PathData) {
    data.contours.retain(|c| !c.closed || !draws_nothing(c));
    for contour in &mut data.contours {
        contour
            .segments
            .retain(|s| !matches!(s, Curve2::Line(l) if l.p0 == l.p1));
    }
}

/// Whether a contour of a font encloses nothing because it is a point, lies on one straight line,
/// or runs back along itself. A figure eight, whose two halves cancel, does enclose something.
fn draws_nothing(contour: &Contour) -> bool {
    // its control polygon, on-curve and off-curve points alike
    let mut points: Vec<Point2> = Vec::new();
    for segment in &contour.segments {
        match segment {
            Curve2::Line(l) => points.push(l.p0),
            Curve2::Quad(q) => points.extend([q.p0, q.p1]),
            Curve2::Cubic(c) => points.extend([c.p0, c.p1, c.p2]),
            _ => return false,
        }
    }
    let Some(&first) = points.first() else {
        return true;
    };
    // Font coordinates are integers over the em, here at most 16384 to 1: anything smaller than
    // this is rounding.
    const SAME: f64 = 1e-9;
    let far = points
        .iter()
        .copied()
        .max_by(|p, q| p.distance(first).total_cmp(&q.distance(first)))
        .unwrap_or(first);
    let along = far - first;
    if points
        .iter()
        .all(|&p| along.cross(p - first).abs() <= SAME * along.length())
    {
        return true;
    }
    let n = points.len();
    (0..n).any(|turn| {
        (1..n).all(|k| points[(turn + k) % n].distance(points[(turn + n - k) % n]) <= SAME)
    })
}

struct PathSink {
    data: PathData,
    scale: f64,
    error: Option<JefScadError>,
}

impl PathSink {
    fn set(&mut self, result: Result<PathData>) {
        match result {
            Ok(d) => self.data = d,
            Err(e) => {
                if self.error.is_none() {
                    self.error = Some(e);
                }
            }
        }
    }

    fn close_open(&mut self) {
        if self.data.has_open_contour() {
            let d = self.data.clone();
            self.set(d.close());
        }
    }
}

impl OutlineBuilder for PathSink {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close_open();
        let d = self.data.clone();
        self.set(d.start_contour(x as f64 * self.scale, y as f64 * self.scale));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let d = self.data.clone();
        self.set(d.line_to(x as f64 * self.scale, y as f64 * self.scale));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let d = self.data.clone();
        self.set(d.quad_to(
            x1 as f64 * self.scale,
            y1 as f64 * self.scale,
            x as f64 * self.scale,
            y as f64 * self.scale,
        ));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let d = self.data.clone();
        self.set(d.cubic_to(
            x1 as f64 * self.scale,
            y1 as f64 * self.scale,
            x2 as f64 * self.scale,
            y2 as f64 * self.scale,
            x as f64 * self.scale,
            y as f64 * self.scale,
        ));
    }

    fn close(&mut self) {
        self.close_open();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/DejaVuSans.ttf")
    }

    #[test]
    fn glyph_contour_counts() {
        for (ch, n) in [('A', 2), ('O', 2), ('B', 3), ('H', 1)] {
            let p = glyph_path(&font(), ch).unwrap();
            assert_eq!(p.contours.len(), n, "glyph {ch}");
            assert!(p.area().unwrap().abs() > 0.0);
        }
    }

    #[test]
    fn prepared_glyph_is_centered_and_sized() {
        let p = glyph_path(&font(), 'A').unwrap();
        let prep = p.prepare_glyph(20.0, 0.15).unwrap();
        let (lo, hi) = prep.bounds().unwrap();
        let w = hi.u - lo.u;
        let h = hi.v - lo.v;
        assert!((w.max(h) - 20.0 * 0.7).abs() < 1e-9);
        assert!((0.5 * (lo.u + hi.u)).abs() < 1e-9);
        assert!((0.5 * (lo.v + hi.v)).abs() < 1e-9);
        let nesting = prep.nesting().unwrap();
        let outer = nesting.iter().find(|n| n.is_outer).unwrap();
        let hole = nesting.iter().find(|n| !n.is_outer).unwrap();
        assert!(outer.signed_area > 0.0);
        assert!(hole.signed_area < 0.0);
    }

    #[test]
    fn text_uses_advances_and_multiline_layout() {
        let p = text_path(&font(), "12", Some(20.0), 0.15).unwrap();
        assert_eq!(p.contours.len(), 2);
        let (lo, hi) = p.bounds().unwrap();
        assert!(((hi.u - lo.u).max(hi.v - lo.v) - 20.0 * 0.7).abs() < 1e-9);
        assert!((0.5 * (lo.u + hi.u)).abs() < 1e-9);
        assert!((0.5 * (lo.v + hi.v)).abs() < 1e-9);

        let p = text_path(&font(), "6.\n9.", Some(20.0), 0.15).unwrap();
        assert_eq!(p.contours.len(), 6);
        let (lo, hi) = p.bounds().unwrap();
        assert!(((hi.u - lo.u).max(hi.v - lo.v) - 20.0 * 0.7).abs() < 1e-9);
        assert!((0.5 * (lo.u + hi.u)).abs() < 1e-9);
        assert!((0.5 * (lo.v + hi.v)).abs() < 1e-9);
    }

    #[test]
    fn only_contours_that_draw_nothing_are_dropped() {
        // "u" has an anchor of one point beside its outline
        assert_eq!(glyph_path(&font(), 'u').unwrap().contours.len(), 1);
        let contour = |points: &[(f64, f64)]| {
            let mut p = PathData::new()
                .start_contour(points[0].0, points[0].1)
                .unwrap();
            for &(u, v) in &points[1..] {
                p = p.line_to(u, v).unwrap();
            }
            p.close().unwrap().contours.remove(0)
        };
        assert!(draws_nothing(&contour(&[(0.3, 0.5)])));
        assert!(draws_nothing(&contour(&[
            (0.0, 0.0),
            (1.0, 0.5),
            (0.4, 0.2)
        ])));
        // there and back along a bent line
        let bent = [(0.0, 0.0), (0.5, 0.1), (0.7, 0.6), (0.5, 0.1)];
        assert!(draws_nothing(&contour(&bent)));
        assert!(!draws_nothing(&contour(&[
            (0.0, 0.0),
            (1.0, 0.0),
            (0.5, 0.001)
        ])));
        // a figure eight: no net area, but not nothing
        let eight = [(0.0, 0.0), (1.0, 1.0), (1.0, 0.0), (0.0, 1.0)];
        assert!(!draws_nothing(&contour(&eight)));
    }

    #[test]
    fn a_repeated_point_is_dropped_and_the_outline_kept() {
        let square = |repeat: bool| {
            let p = PathData::new().start_contour(0.0, 0.0).unwrap();
            let mut p = p.line_to(1.0, 0.0).unwrap();
            if repeat {
                p = p.line_to(1.0, 0.0).unwrap();
            }
            p.line_to(1.0, 1.0).unwrap().close().unwrap()
        };
        let mut path = square(true);
        assert_eq!(path.contours[0].segments.len(), 4);
        drop_strays(&mut path);
        assert_eq!(path, square(false));
    }

    #[test]
    fn empty_text_and_whitespace_are_rejected() {
        assert!(text_path(&font(), "", None, 0.0).is_err());
        assert!(text_path(&font(), "   ", None, 0.0).is_err());
    }
}
