//! PNG raster projection: renders a [`QrMatrix`] as an RGBA PNG image.

use std::io::Write;

use flate2::write::ZlibEncoder;
use flate2::Compression;

use crate::matrix::QrMatrix;

/// Options for the PNG projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngOptions {
    /// Pixels per module (default: 4).
    pub scale: u32,
    /// Quiet zone in modules (default: the symbol's quiet zone metadata).
    pub border: Option<usize>,
    /// Foreground RGBA colour (default: opaque black).
    pub dark: [u8; 4],
    /// Background RGBA colour (default: opaque white).
    pub light: [u8; 4],
}

impl Default for PngOptions {
    fn default() -> Self {
        Self {
            scale: 4,
            border: None,
            dark: [0, 0, 0, 255],
            light: [255, 255, 255, 255],
        }
    }
}

/// Renders `matrix` as an 8-bit RGBA PNG image.
#[must_use]
pub fn to_png(matrix: &QrMatrix, options: &PngOptions) -> Vec<u8> {
    let scale = options.scale.max(1) as usize;
    let border = options.border.unwrap_or(usize::from(matrix.quiet_zone()));
    let width = (matrix.width() + 2 * border) * scale;
    let height = (matrix.height() + 2 * border) * scale;

    let mut raw = Vec::with_capacity((width * 4 + 1) * height);
    for py in 0..height {
        raw.push(0); // filter type: None
        let module_row = py / scale;
        for px in 0..width {
            let module_col = px / scale;
            let dark = module_row >= border
                && module_col >= border
                && module_row < border + matrix.height()
                && module_col < border + matrix.width()
                && matrix.is_dark(module_row - border, module_col - border);
            raw.extend_from_slice(if dark { &options.dark } else { &options.light });
        }
    }

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(&raw)
        .expect("writing to a Vec cannot fail");
    let compressed = encoder.finish().expect("writing to a Vec cannot fail");

    let mut png = Vec::new();
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // colour type: RGBA
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    write_chunk(&mut png, b"IHDR", &ihdr);
    write_chunk(&mut png, b"IDAT", &compressed);
    write_chunk(&mut png, b"IEND", &[]);
    png
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc = 0xFFFF_FFFFu32;
    for byte in kind.iter().chain(data.iter()) {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            if crc & 1 == 1 {
                crc = (crc >> 1) ^ 0xEDB8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    out.extend_from_slice(&(!crc).to_be_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_the_reference_value() {
        // CRC-32 of "IEND" chunk type with empty payload is 0xAE426082.
        let mut out = Vec::new();
        write_chunk(&mut out, b"IEND", &[]);
        assert_eq!(&out[4..], &[b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]);
    }
}
