//! TrueType glyph outline ingestion via `ttf-parser`.

use std::path::Path;

use ttf_parser::{Face, OutlineBuilder};

use crate::error::{JefscadError, Result, invalid};
use crate::path::PathData;

/// Read a glyph outline and return it with the em normalized to 1.0 and y up.
pub fn glyph_path(font_path: &Path, character: char) -> Result<PathData> {
    let data =
        std::fs::read(font_path).map_err(|e| JefscadError::Io(format!("cannot read font: {e}")))?;
    let face = Face::parse(&data, 0)
        .map_err(|e| JefscadError::InvalidInput(format!("cannot parse font: {e}")))?;
    let gid = face
        .glyph_index(character)
        .ok_or_else(|| JefscadError::InvalidInput(format!("glyph not found: {character:?}")))?;
    let scale = 1.0 / face.units_per_em().max(1) as f64;
    let mut sink = PathSink {
        data: PathData::new(),
        scale,
        error: None,
    };
    let _ = face.outline_glyph(gid, &mut sink);
    if let Some(e) = sink.error {
        return Err(e);
    }
    let data = sink.data.finish()?;
    if data.contours.is_empty() {
        return invalid(format!("glyph {character:?} has an empty outline"));
    }
    Ok(data)
}

struct PathSink {
    data: PathData,
    scale: f64,
    error: Option<JefscadError>,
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
}
