//! Opaque color value used as face appearance metadata.
//!
//! Consumers must use the accessors (`space`, `components`, `rgb`, `rgb01`,
//! `hex`) rather than depending on the internal color-space representation.
//! The representation is a tagged component vector so new spaces can be added
//! without changing the b-rep, mesh, or viewer interfaces.

use crate::error::{JefscadError, Result, invalid};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ColorSpace {
    Srgb,
    Oklab,
    Oklch,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Color {
    space: ColorSpace,
    components: Vec<f64>,
}

impl Color {
    /// Build an sRGB color from 8-bit components.
    pub fn from_srgb8(r: u8, g: u8, b: u8) -> Self {
        Self {
            space: ColorSpace::Srgb,
            components: vec![
                f64::from(r) / 255.0,
                f64::from(g) / 255.0,
                f64::from(b) / 255.0,
            ],
        }
    }

    /// Parse `#RRGGBB` (case-insensitive). Alpha is not supported.
    pub fn from_hex(hex: &str) -> Result<Self> {
        let digits = hex
            .strip_prefix('#')
            .ok_or_else(|| JefscadError::InvalidInput("color hex must start with '#'".into()))?;
        if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return invalid("color hex must be #RRGGBB");
        }
        let parse = |range: std::ops::Range<usize>| {
            u8::from_str_radix(&digits[range], 16)
                .map_err(|_| JefscadError::InvalidInput("color hex must be #RRGGBB".into()))
        };
        Ok(Self::from_srgb8(parse(0..2)?, parse(2..4)?, parse(4..6)?))
    }

    /// Build an OKLab color. Components are finite; out-of-gamut values are
    /// retained and clamped only when converted to sRGB for display.
    pub fn from_oklab(l: f64, a: f64, b: f64) -> Result<Self> {
        ensure_finite(&[l, a, b], "OKLab components")?;
        Ok(Self {
            space: ColorSpace::Oklab,
            components: vec![l, a, b],
        })
    }

    /// Build an OKLCh color. `h_rad` is in radians.
    pub fn from_oklch(l: f64, c: f64, h_rad: f64) -> Result<Self> {
        ensure_finite(&[l, c, h_rad], "OKLCh components")?;
        Ok(Self {
            space: ColorSpace::Oklch,
            components: vec![l, c, h_rad],
        })
    }

    /// Color-space name for diagnostics and round-tripping.
    pub fn space(&self) -> &'static str {
        match self.space {
            ColorSpace::Srgb => "srgb",
            ColorSpace::Oklab => "oklab",
            ColorSpace::Oklch => "oklch",
        }
    }

    /// Original components in this color's own space.
    pub fn components(&self) -> &[f64] {
        &self.components
    }

    /// Display sRGB components in `[0, 1]`.
    pub fn rgb01(&self) -> [f64; 3] {
        match self.space {
            ColorSpace::Srgb => [
                self.components[0].clamp(0.0, 1.0),
                self.components[1].clamp(0.0, 1.0),
                self.components[2].clamp(0.0, 1.0),
            ],
            ColorSpace::Oklab => {
                let linear = oklab_to_linear_srgb(
                    self.components[0],
                    self.components[1],
                    self.components[2],
                );
                [
                    linear_to_srgb(linear[0]).clamp(0.0, 1.0),
                    linear_to_srgb(linear[1]).clamp(0.0, 1.0),
                    linear_to_srgb(linear[2]).clamp(0.0, 1.0),
                ]
            }
            ColorSpace::Oklch => {
                let (a, b) = oklch_to_oklab(self.components[1], self.components[2]);
                let linear = oklab_to_linear_srgb(self.components[0], a, b);
                [
                    linear_to_srgb(linear[0]).clamp(0.0, 1.0),
                    linear_to_srgb(linear[1]).clamp(0.0, 1.0),
                    linear_to_srgb(linear[2]).clamp(0.0, 1.0),
                ]
            }
        }
    }

    /// Display sRGB components as 8-bit integers.
    pub fn rgb(&self) -> [u8; 3] {
        let [r, g, b] = self.rgb01();
        [
            (r * 255.0).round() as u8,
            (g * 255.0).round() as u8,
            (b * 255.0).round() as u8,
        ]
    }

    /// Canonical `#rrggbb` for the display sRGB color.
    pub fn hex(&self) -> String {
        let [r, g, b] = self.rgb();
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// Canonical constructor expression for `repr`.
    pub fn to_expression(&self) -> String {
        match self.space {
            ColorSpace::Srgb => format!("Color.from_hex(\"{}\")", self.hex()),
            ColorSpace::Oklab => format!(
                "Color.from_oklab({}, {}, {})",
                fmt_component(self.components[0]),
                fmt_component(self.components[1]),
                fmt_component(self.components[2])
            ),
            ColorSpace::Oklch => format!(
                "Color.from_oklch({}, {}, {})",
                fmt_component(self.components[0]),
                fmt_component(self.components[1]),
                fmt_component(self.components[2])
            ),
        }
    }
}

fn ensure_finite(values: &[f64], what: &str) -> Result<()> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        invalid(format!("{what} must be finite"))
    }
}

fn fmt_component(value: f64) -> String {
    if value == 0.0 {
        return "0.0".to_string();
    }
    let mut buffer = ryu::Buffer::new();
    buffer.format_finite(value).to_string()
}

fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn oklch_to_oklab(c: f64, h_rad: f64) -> (f64, f64) {
    (c * h_rad.cos(), c * h_rad.sin())
}

/// Björn Ottosson's OKLab -> linear sRGB conversion.
fn oklab_to_linear_srgb(l: f64, a: f64, b: f64) -> [f64; 3] {
    let l_ = l + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let m_ = l - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let s_ = l - 0.089_484_177_5 * a - 1.291_485_548 * b;
    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;
    [
        4.076_741_662_1 * l3 - 3.307_711_591_3 * m3 + 0.230_969_929_2 * s3,
        -1.268_438_004_6 * l3 + 2.609_757_401_1 * m3 - 0.341_319_396_5 * s3,
        -0.004_196_086_3 * l3 - 0.703_418_614_7 * m3 + 1.707_614_701 * s3,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips_and_rejects_bad_input() {
        let c = Color::from_hex("#ff8800").unwrap();
        assert_eq!(c.space(), "srgb");
        assert_eq!(c.hex(), "#ff8800");
        assert_eq!(c.rgb(), [255, 136, 0]);
        assert_eq!(Color::from_hex("#FF8800").unwrap(), c);
        assert!(Color::from_hex("ff8800").is_err());
        assert!(Color::from_hex("#ff88").is_err());
        assert!(Color::from_hex("#gg0000").is_err());
    }

    #[test]
    fn srgb_accessors_are_normalized() {
        let c = Color::from_srgb8(255, 128, 0);
        assert_eq!(c.components(), &[1.0, 128.0 / 255.0, 0.0]);
        assert_eq!(c.rgb01()[0], 1.0);
        assert!((c.rgb01()[1] - 128.0 / 255.0).abs() < 1e-12);
        assert_eq!(c.hex(), "#ff8000");
    }

    #[test]
    fn oklab_red_converts_to_srgb_red() {
        let c = Color::from_oklab(0.627_955, 0.224_863, 0.125_846).unwrap();
        assert_eq!(c.space(), "oklab");
        let [r, g, b] = c.rgb();
        assert!(r >= 254, "red={r}");
        assert!(g <= 2, "green={g}");
        assert!(b <= 2, "blue={b}");
        assert_eq!(c.components().len(), 3);
    }

    #[test]
    fn oklch_red_converts_to_srgb_red() {
        let c = Color::from_oklch(0.627_955, 0.257_683, 0.510_999).unwrap();
        let [r, g, b] = c.rgb();
        assert!(r >= 254, "red={r}");
        assert!(g <= 2, "green={g}");
        assert!(b <= 2, "blue={b}");
    }

    #[test]
    fn expression_is_a_canonical_constructor() {
        assert_eq!(
            Color::from_srgb8(255, 136, 0).to_expression(),
            "Color.from_hex(\"#ff8800\")"
        );
        let lab = Color::from_oklab(0.5, 0.1, -0.1).unwrap();
        assert_eq!(lab.to_expression(), "Color.from_oklab(0.5, 0.1, -0.1)");
        let lch = Color::from_oklch(0.5, 0.1, 1.2).unwrap();
        assert_eq!(lch.to_expression(), "Color.from_oklch(0.5, 0.1, 1.2)");
    }

    #[test]
    fn non_finite_components_are_rejected() {
        assert!(Color::from_oklab(f64::NAN, 0.0, 0.0).is_err());
        assert!(Color::from_oklch(0.5, f64::INFINITY, 0.0).is_err());
    }
}
