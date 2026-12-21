//! SVG projection: renders a [`QrMatrix`] as a scalable vector graphic.

use crate::matrix::QrMatrix;

/// The shape drawn for each dark module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleShape {
    /// Square modules joined into one path (default).
    Square,
    /// Rounded square modules.
    Rounded,
    /// Circular modules.
    Dot,
}

/// Options for the SVG projection.
#[derive(Debug, Clone, PartialEq)]
pub struct SvgOptions {
    /// The output width in millimetres (default: 32.0). The height follows
    /// the symbol's aspect ratio.
    pub size_mm: f64,
    /// Quiet zone in modules (default: the symbol's quiet zone metadata).
    pub border: Option<usize>,
    /// Foreground (dark module) colour (default `#000000`).
    pub dark: String,
    /// Background (light module) colour (default `#ffffff`).
    pub light: String,
    /// Module shape (default: [`ModuleShape::Square`]).
    pub shape: ModuleShape,
}

impl Default for SvgOptions {
    fn default() -> Self {
        Self {
            size_mm: 32.0,
            border: None,
            dark: "#000000".to_string(),
            light: "#ffffff".to_string(),
            shape: ModuleShape::Square,
        }
    }
}

/// Renders `matrix` as an SVG document (in `size_mm` millimetres).
///
/// The viewBox is in module units (including the quiet zone) so the output
/// scales without loss.
#[must_use]
pub fn to_svg(matrix: &QrMatrix, options: &SvgOptions) -> String {
    let border = options.border.unwrap_or(usize::from(matrix.quiet_zone()));
    let width = matrix.width() + 2 * border;
    let height = matrix.height() + 2 * border;
    let height_mm = options.size_mm * height as f64 / width as f64;

    let mut out = String::new();
    out.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {width} {height}\" width=\"{}mm\" height=\"{height_mm}mm\" shape-rendering=\"crispEdges\">\n",
        options.size_mm
    ));
    out.push_str(&format!(
        "<rect width=\"{width}\" height=\"{height}\" fill=\"{}\"/>\n",
        options.light
    ));

    let dark_cells = || {
        (0..matrix.height())
            .flat_map(|row| (0..matrix.width()).map(move |col| (row, col)))
            .filter(|&(row, col)| matrix.is_dark(row, col))
    };

    match options.shape {
        ModuleShape::Square => {
            let mut path = String::new();
            for (row, col) in dark_cells() {
                path.push_str(&format!("M{} {}h1v1h-1z", border + col, border + row));
            }
            out.push_str(&format!("<path fill=\"{}\" d=\"{path}\"/>\n", options.dark));
        }
        ModuleShape::Rounded => {
            for (row, col) in dark_cells() {
                out.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"1\" height=\"1\" rx=\"0.2\" fill=\"{}\"/>\n",
                    border + col,
                    border + row,
                    options.dark
                ));
            }
        }
        ModuleShape::Dot => {
            for (row, col) in dark_cells() {
                let cx = border as f64 + col as f64 + 0.5;
                let cy = border as f64 + row as f64 + 0.5;
                out.push_str(&format!(
                    "<circle cx=\"{cx}\" cy=\"{cy}\" r=\"0.45\" fill=\"{}\"/>\n",
                    options.dark
                ));
            }
        }
    }

    out.push_str("</svg>\n");
    out
}
