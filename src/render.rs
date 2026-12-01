//! Rendering a QR matrix to the terminal, SVG and PNG.

use anyhow::{Context, Result};
use clap::ValueEnum;
use image::{Rgba, RgbaImage};
use qrcode::{EcLevel, QrCode};
use std::fmt::Write as _;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum Ec {
    /// ~7% damage can be restored
    L,
    /// ~15%
    #[default]
    M,
    /// ~25%
    Q,
    /// ~30% (best for printed codes and logos)
    H,
}

impl From<Ec> for EcLevel {
    fn from(e: Ec) -> Self {
        match e {
            Ec::L => EcLevel::L,
            Ec::M => EcLevel::M,
            Ec::Q => EcLevel::Q,
            Ec::H => EcLevel::H,
        }
    }
}

#[derive(Debug, Error, PartialEq)]
#[error("invalid color '{0}' (use #rgb, #rrggbb, #rrggbbaa, or black/white/transparent)")]
pub struct ColorError(pub String);

/// Parses `#rgb`, `#rrggbb`, `#rrggbbaa` or a few names into RGBA.
pub fn parse_color(s: &str) -> Result<[u8; 4], ColorError> {
    let err = || ColorError(s.to_string());
    match s.trim().to_ascii_lowercase().as_str() {
        "black" => return Ok([0, 0, 0, 255]),
        "white" => return Ok([255, 255, 255, 255]),
        "transparent" | "none" => return Ok([255, 255, 255, 0]),
        _ => {}
    }
    let hex = s.trim().strip_prefix('#').unwrap_or(s.trim());
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(err());
    }
    let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| err());
    match hex.len() {
        3 => {
            let d = |i: usize| {
                u8::from_str_radix(&hex[i..i + 1], 16)
                    .map(|v| v * 17)
                    .map_err(|_| err())
            };
            Ok([d(0)?, d(1)?, d(2)?, 255])
        }
        6 => Ok([byte(0)?, byte(2)?, byte(4)?, 255]),
        8 => Ok([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => Err(err()),
    }
}

fn hex(c: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// A square grid of modules (true = dark) including the quiet zone.
#[derive(Debug, Clone)]
pub struct Matrix {
    pub size: usize,
    pub modules: Vec<bool>,
    pub version: i16,
    pub ec: Ec,
}

impl Matrix {
    pub fn encode(data: &str, ec: Ec, margin: usize) -> Result<Self> {
        let code =
            QrCode::with_error_correction_level(data.as_bytes(), ec.into()).map_err(|e| {
                anyhow::anyhow!("cannot encode {} bytes at level {ec:?}: {e}", data.len())
            })?;
        let inner = code.width();
        let size = inner + 2 * margin;
        let colors = code.to_colors();
        let mut modules = vec![false; size * size];
        for y in 0..inner {
            for x in 0..inner {
                modules[(y + margin) * size + x + margin] =
                    colors[y * inner + x] == qrcode::Color::Dark;
            }
        }
        let version = match code.version() {
            qrcode::Version::Normal(v) | qrcode::Version::Micro(v) => v,
        };
        Ok(Matrix {
            size,
            modules,
            version,
            ec,
        })
    }

    pub fn dark(&self, x: usize, y: usize) -> bool {
        x < self.size && y < self.size && self.modules[y * self.size + x]
    }

    /// Two module rows per text line using half blocks. With `invert` (for dark terminals)
    /// light modules are drawn as blocks so the code reads dark-on-light.
    pub fn to_terminal(&self, invert: bool) -> String {
        let mut out = String::new();
        for y in (0..self.size).step_by(2) {
            for x in 0..self.size {
                let top = self.dark(x, y) != invert;
                let bottom = if y + 1 < self.size {
                    self.dark(x, y + 1) != invert
                } else {
                    invert // outside the code counts as a light module
                };
                out.push(match (top, bottom) {
                    (true, true) => '█',
                    (true, false) => '▀',
                    (false, true) => '▄',
                    (false, false) => ' ',
                });
            }
            out.push('\n');
        }
        out
    }

    /// SVG with one path; horizontal runs of dark modules are merged into single rectangles.
    pub fn to_svg(&self, scale: u32, fg: [u8; 4], bg: [u8; 4]) -> String {
        let px = self.size as u32 * scale;
        let mut path = String::new();
        for y in 0..self.size {
            let mut x = 0;
            while x < self.size {
                if self.dark(x, y) {
                    let start = x;
                    while x < self.size && self.dark(x, y) {
                        x += 1;
                    }
                    let _ = write!(path, "M{start} {y}h{}v1h-{}z", x - start, x - start);
                } else {
                    x += 1;
                }
            }
        }
        let opacity = |c: [u8; 4]| {
            if c[3] == 255 {
                String::new()
            } else {
                format!(r#" fill-opacity="{:.3}""#, c[3] as f32 / 255.0)
            }
        };
        let background = if bg[3] == 0 {
            String::new()
        } else {
            format!(
                r#"<rect width="{n}" height="{n}" fill="{}"{}/>"#,
                hex(bg),
                opacity(bg),
                n = self.size
            )
        };
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" width="{px}" height="{px}" viewBox="0 0 {n} {n}" shape-rendering="crispEdges">{background}<path fill="{}"{} d="{path}"/></svg>
"#,
            hex(fg),
            opacity(fg),
            n = self.size
        )
    }

    pub fn to_image(&self, scale: u32, fg: [u8; 4], bg: [u8; 4]) -> RgbaImage {
        let scale = scale.max(1);
        let px = self.size as u32 * scale;
        RgbaImage::from_fn(px, px, |x, y| {
            if self.dark((x / scale) as usize, (y / scale) as usize) {
                Rgba(fg)
            } else {
                Rgba(bg)
            }
        })
    }

    pub fn save_png(&self, path: &Path, scale: u32, fg: [u8; 4], bg: [u8; 4]) -> Result<()> {
        self.to_image(scale, fg, bg)
            .save_with_format(path, image::ImageFormat::Png)
            .with_context(|| format!("cannot write {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        assert_eq!(parse_color("#000").unwrap(), [0, 0, 0, 255]);
        assert_eq!(parse_color("#1e90ff").unwrap(), [0x1e, 0x90, 0xff, 255]);
        assert_eq!(parse_color("FFFFFF80").unwrap(), [255, 255, 255, 0x80]);
        assert_eq!(parse_color("transparent").unwrap()[3], 0);
        assert!(parse_color("#12").is_err());
        assert!(parse_color("blue-ish").is_err());
    }

    #[test]
    fn matrix_has_quiet_zone_and_finder() {
        let m = Matrix::encode("hello", Ec::M, 4).unwrap();
        assert_eq!(m.version, 1);
        assert_eq!(m.size, 21 + 8);
        assert!(!m.dark(0, 0));
        assert!(m.dark(4, 4)); // top-left finder pattern corner
        assert!(!m.dark(100, 100));
    }

    #[test]
    fn higher_ec_needs_bigger_codes() {
        let data = "x".repeat(100);
        let l = Matrix::encode(&data, Ec::L, 0).unwrap();
        let h = Matrix::encode(&data, Ec::H, 0).unwrap();
        assert!(h.version > l.version);
        assert!(Matrix::encode(&"x".repeat(5000), Ec::H, 0).is_err());
    }

    #[test]
    fn terminal_rows_are_halved() {
        let m = Matrix::encode("hello", Ec::L, 1).unwrap();
        let t = m.to_terminal(false);
        assert_eq!(t.lines().count(), m.size.div_ceil(2));
        assert!(t.lines().all(|l| l.chars().count() == m.size));
    }

    #[test]
    fn svg_and_png_decode() {
        let m = Matrix::encode("https://example.com", Ec::M, 4).unwrap();
        let svg = m.to_svg(8, [0, 0, 0, 255], [255, 255, 255, 255]);
        assert!(svg.contains(r#"viewBox="0 0 33 33""#));
        assert!(svg.contains("<path fill=\"#000000\""));
        let img =
            image::DynamicImage::ImageRgba8(m.to_image(6, [20, 20, 80, 255], [255, 255, 240, 255]));
        let mut prepared = rqrr::PreparedImage::prepare(img.to_luma8());
        let grids = prepared.detect_grids();
        assert_eq!(grids.len(), 1);
        assert_eq!(grids[0].decode().unwrap().1, "https://example.com");
    }
}
