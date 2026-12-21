//! PNG raster projection: renders a [`QrMatrix`] as an RGBA PNG image.
//!
//! The projection is routed through the raster super-model
//! ([`eikopixel::Surface`]):
//!
//! * [`to_surface`] builds the format-free RGBA-8 pixel surface;
//! * [`from_surface`] recovers the [`QrMatrix`] back from a surface (the
//!   module grid is sampled from the finder-anchored symbol geometry);
//! * [`to_png`] is the direct byte projection (the standalone ISO/IEC 18004
//!   PNG form the language bindings expose).

use std::io::Write;

use eikomatrix::LossReport;
use eikopixel::{FromSurface, Surface, ToSurface};
use flate2::write::ZlibEncoder;
use flate2::Compression;

use crate::matrix::QrMatrix;
use eikomatrix::FromMatrix;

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

/// The RGBA-8 raster of `matrix` at the options' scale and border:
/// `(width, height, row-major RGBA pixels)`.
fn raster(matrix: &QrMatrix, options: &PngOptions) -> (usize, usize, Vec<u8>) {
    let scale = options.scale.max(1) as usize;
    let border = options.border.unwrap_or(usize::from(matrix.quiet_zone()));
    let width = (matrix.width() + 2 * border) * scale;
    let height = (matrix.height() + 2 * border) * scale;

    let mut pixels = Vec::with_capacity(width * height * 4);
    for py in 0..height {
        let module_row = py / scale;
        for px in 0..width {
            let module_col = px / scale;
            let dark = module_row >= border
                && module_col >= border
                && module_row < border + matrix.height()
                && module_col < border + matrix.width()
                && matrix.is_dark(module_row - border, module_col - border);
            pixels.extend_from_slice(if dark { &options.dark } else { &options.light });
        }
    }
    (width, height, pixels)
}

/// Projects `matrix` into the format-free Eikogram Pixel Model surface.
///
/// # Errors
///
/// Returns a [`LossReport`] when the surface cannot be built (an extent
/// exceeds the pixel-buffer size limits).
pub fn to_surface(matrix: &QrMatrix, options: &PngOptions) -> Result<Surface, LossReport> {
    let (width, height, pixels) = raster(matrix, options);
    let width = u32::try_from(width).map_err(|_| {
        LossReport::loss("surface-size", format!("surface width {width} exceeds u32"))
    })?;
    let height = u32::try_from(height).map_err(|_| {
        LossReport::loss(
            "surface-size",
            format!("surface height {height} exceeds u32"),
        )
    })?;
    Surface::from_rgba8(width, height, pixels)
        .map_err(|report| LossReport::loss("surface", report.to_string()))
}

/// Renders `matrix` as an 8-bit RGBA PNG image.
#[must_use]
pub fn to_png(matrix: &QrMatrix, options: &PngOptions) -> Vec<u8> {
    let (width, height, pixels) = raster(matrix, options);

    let mut raw = Vec::with_capacity((width * 4 + 1) * height);
    for row in pixels.chunks_exact(width * 4) {
        raw.push(0); // filter type: None
        raw.extend_from_slice(row);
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

/// Recovers the [`QrMatrix`] from an RGBA-8 pixel surface.
///
/// The symbol is located from the bounding box of its dark pixels (the finder
/// patterns reach every symbol edge), the module size from the seven-module
/// finder run on the top row, and the quiet zone from the uniform margin.
/// The recovered grid is rebuilt into a [`QrMatrix`] through
/// [`eikomatrix::FromMatrix`].
///
/// # Errors
///
/// Returns a [`LossReport`] when the surface is not RGBA-8, is empty, or its
/// geometry does not describe a matrix symbol (no dark modules, a non-finder
/// top-row run, a non-uniform quiet zone, or a grid that matches no QR symbol
/// family).
pub fn from_surface(surface: &Surface) -> Result<QrMatrix, LossReport> {
    let pixels = surface
        .rgba8_pixels()
        .map_err(|report| LossReport::loss("surface", report.to_string()))?;
    let width = surface.width as usize;
    let height = surface.height as usize;
    if width == 0 || height == 0 {
        return Err(LossReport::loss("empty-surface", "surface has zero extent"));
    }
    let is_dark = |x: usize, y: usize| -> bool {
        let index = (y * width + x) * 4;
        pixels[index..index + 4] != pixels[0..4]
    };

    // The bounding box of the dark pixels (the finder patterns reach every
    // symbol edge, so the box is the symbol grid).
    let mut min_x = usize::MAX;
    let mut min_y = usize::MAX;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    for y in 0..height {
        for x in 0..width {
            if is_dark(x, y) {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x + 1);
                max_y = max_y.max(y + 1);
            }
        }
    }
    if min_x == usize::MAX {
        return Err(LossReport::loss(
            "empty-surface",
            "surface contains no dark modules",
        ));
    }

    // The first dark run on the top symbol row is the seven-module finder.
    let mut run = 0usize;
    let mut x = min_x;
    while x < max_x && is_dark(x, min_y) {
        run += 1;
        x += 1;
    }
    if run == 0 || run % 7 != 0 {
        return Err(LossReport::loss(
            "module-size",
            format!("top-row finder run is {run} pixels (not a multiple of 7)"),
        ));
    }
    let cell = run / 7;
    if (max_x - min_x) % cell != 0 || (max_y - min_y) % cell != 0 {
        return Err(LossReport::loss(
            "module-size",
            format!(
                "symbol extent {}x{} pixels is not a multiple of the {cell}-pixel module",
                max_x - min_x,
                max_y - min_y
            ),
        ));
    }
    let grid_width = (max_x - min_x) / cell;
    let grid_height = (max_y - min_y) / cell;

    // The quiet zone is the uniform margin around the symbol.
    let margins = [min_x, min_y, width - max_x, height - max_y];
    if margins.iter().any(|margin| margin % cell != 0) {
        return Err(LossReport::loss(
            "quiet-zone",
            "symbol margins are not a whole number of modules",
        ));
    }
    let border = margins[0] / cell;
    if margins.iter().any(|margin| margin / cell != border) {
        return Err(LossReport::loss(
            "quiet-zone",
            "symbol margins are not a uniform quiet zone",
        ));
    }
    if border > usize::from(u8::MAX) {
        return Err(LossReport::loss(
            "quiet-zone",
            format!("quiet zone of {border} modules exceeds the matrix model's u8 limit"),
        ));
    }

    let mut modules = vec![false; grid_width * grid_height];
    for row in 0..grid_height {
        for col in 0..grid_width {
            let px = min_x + col * cell + cell / 2;
            let py = min_y + row * cell + cell / 2;
            modules[row * grid_width + col] = is_dark(px, py);
        }
    }
    let matrix = eikomatrix::Matrix::new(grid_width, grid_height, modules, border as u8)?;
    QrMatrix::from_matrix(&matrix)
}

impl ToSurface for QrMatrix {
    fn to_surface(&self) -> Result<Surface, eikopixel::LossReport> {
        crate::png::to_surface(self, &PngOptions::default()).map_err(pixel_loss)
    }
}

impl FromSurface for QrMatrix {
    fn from_surface(surface: &Surface) -> Result<Self, eikopixel::LossReport> {
        crate::png::from_surface(surface).map_err(pixel_loss)
    }
}

/// Converts an [`eikomatrix::LossReport`] into the raster super-model's
/// message-list report.
fn pixel_loss(report: LossReport) -> eikopixel::LossReport {
    let mut out = eikopixel::LossReport::new();
    for entry in report.entries() {
        out.push(format!("{}: {}", entry.code, entry.detail));
    }
    out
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
