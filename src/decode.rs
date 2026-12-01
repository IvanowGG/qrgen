//! Reading QR codes back from images (PNG or JPEG) with rqrr.

use anyhow::{Context, Result};
use std::path::Path;

/// All QR codes found in an image, in detection order.
pub fn decode_file(path: &Path) -> Result<Vec<String>> {
    let img = image::open(path)
        .with_context(|| format!("cannot open image {}", path.display()))?
        .to_luma8();
    let mut prepared = rqrr::PreparedImage::prepare(img);
    let mut texts = Vec::new();
    for grid in prepared.detect_grids() {
        let (_, text) = grid.decode().map_err(|e| {
            anyhow::anyhow!(
                "found a QR code in {} but could not read it: {e:?}",
                path.display()
            )
        })?;
        texts.push(text);
    }
    Ok(texts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{Ec, Matrix};

    #[test]
    fn round_trips_png() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.png");
        let m = Matrix::encode("round trip ✓", Ec::Q, 4).unwrap();
        m.save_png(&path, 6, [0, 0, 0, 255], [255, 255, 255, 255])
            .unwrap();
        assert_eq!(decode_file(&path).unwrap(), ["round trip ✓"]);
    }

    #[test]
    fn blank_image_has_no_codes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("blank.png");
        image::RgbaImage::from_pixel(50, 50, image::Rgba([255, 255, 255, 255]))
            .save(&path)
            .unwrap();
        assert!(decode_file(&path).unwrap().is_empty());
        assert!(decode_file(&dir.path().join("missing.png")).is_err());
    }
}
