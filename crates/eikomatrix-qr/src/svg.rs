//! SVG projection: renders a [`QrMatrix`] as a scalable vector graphic.
//!
//! The projection is routed through the vector super-model
//! ([`eikogram::Drawing`]):
//!
//! * [`to_drawing`] projects the matrix into a format-free drawing (one unit
//!   per module, including the quiet zone);
//! * [`from_drawing`] recovers the [`QrMatrix`] back from a drawing (the
//!   module grid is read from the filled module shapes);
//! * [`to_svg`] is the direct byte projection (the standalone ISO/IEC 18004
//!   SVG form the language bindings expose).
//!
//! [`ToDrawing`] / [`FromDrawing`] implement the eikogram projection contract
//! with the default options; the hub composes QR <-> SVG through the drawing
//! model.

use eikogram::{
    Arrangement, Canvas, Color, Draw, DrawBody, Drawing, Fill, FromDrawing, Item, PathPaint,
    Preamble, ShapeDraw, ShapeKind, ToDrawing,
};
use eikomatrix::{FromMatrix, LossReport};

use crate::matrix::QrMatrix;

/// The radius-to-module ratio of the dot module shape (`r="0.45"` of a unit
/// module).
const DOT_RADIUS_RATIO: f64 = 0.45;

/// The corner-radius of the rounded module shape (`rx="0.2"` of a unit
/// module).
const ROUNDED_CORNER_RADIUS: f64 = 0.2;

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

/// Parses an `#RRGGBB` or `#RGB` colour string into an eikogram colour.
fn parse_color(value: &str) -> Result<Color, LossReport> {
    let hex = value.trim().strip_prefix('#').unwrap_or(value.trim());
    let expand = |pair: &str| -> Result<u8, LossReport> {
        u8::from_str_radix(pair, 16).map_err(|_| {
            LossReport::loss(
                "invalid-colour",
                format!("{value:?} is not a hexadecimal colour"),
            )
        })
    };
    let bytes = hex.as_bytes();
    match bytes.len() {
        6 => Ok(Color::new(
            expand(&hex[0..2])?,
            expand(&hex[2..4])?,
            expand(&hex[4..6])?,
        )),
        3 => {
            let digit = |index: usize| -> Result<u8, LossReport> {
                let d = expand(&hex[index..index + 1])?;
                Ok(d * 0x11)
            };
            Ok(Color::new(digit(0)?, digit(1)?, digit(2)?))
        }
        _ => Err(LossReport::loss(
            "invalid-colour",
            format!("{value:?} is not a #RRGGBB or #RGB colour"),
        )),
    }
}

fn solid_paint(color: Color) -> PathPaint {
    PathPaint {
        fill: Some(Fill::solid(color)),
        ..PathPaint::default()
    }
}

/// Projects `matrix` into the format-free Eikogram Drawing Model.
///
/// The drawing is in module units: one unit per module, including the quiet
/// zone (`options.border`, defaulting to the symbol's quiet zone). The
/// `options.shape`, `options.dark` and `options.light` style the modules;
/// `options.size_mm` is a presentation scale of the SVG byte projection and
/// is not carried by the drawing.
///
/// # Errors
///
/// Returns a [`LossReport`] when `options.dark` or `options.light` is not a
/// hexadecimal colour.
pub fn to_drawing(matrix: &QrMatrix, options: &SvgOptions) -> Result<Drawing, LossReport> {
    let dark = parse_color(&options.dark)?;
    let light = parse_color(&options.light)?;
    let border = options.border.unwrap_or(usize::from(matrix.quiet_zone()));
    let width = matrix.width() + 2 * border;
    let height = matrix.height() + 2 * border;
    let canvas = Canvas {
        width: width as f64,
        height: height as f64,
        preamble: Preamble { tx: 0.0, ty: 0.0 },
        degenerate_y_repair: false,
        alias_namespace: false,
        scale: 1,
    };
    let mut items = Vec::new();
    items.push(Item::Draw(Draw {
        paint: solid_paint(light),
        arrangement: Arrangement::RegionFillFirst,
        body: DrawBody::Shape(ShapeDraw {
            kind: ShapeKind::Rect {
                x: 0.0,
                y: 0.0,
                width: width as f64,
                height: height as f64,
            },
        }),
        ..Draw::default()
    }));
    for row in 0..matrix.height() {
        for col in 0..matrix.width() {
            if !matrix.is_dark(row, col) {
                continue;
            }
            let x = (border + col) as f64;
            let y = (border + row) as f64;
            let kind = match options.shape {
                ModuleShape::Square => ShapeKind::Rect {
                    x,
                    y,
                    width: 1.0,
                    height: 1.0,
                },
                ModuleShape::Rounded => ShapeKind::RoundedRect {
                    x,
                    y,
                    width: 1.0,
                    height: 1.0,
                    rx: ROUNDED_CORNER_RADIUS,
                    ry: ROUNDED_CORNER_RADIUS,
                },
                ModuleShape::Dot => ShapeKind::Ellipse {
                    cx: x + 0.5,
                    cy: y + 0.5,
                    rx: DOT_RADIUS_RATIO,
                    ry: DOT_RADIUS_RATIO,
                },
            };
            items.push(Item::Draw(Draw {
                paint: solid_paint(dark),
                arrangement: Arrangement::RegionFillFirst,
                body: DrawBody::Shape(ShapeDraw { kind }),
                ..Draw::default()
            }));
        }
    }
    Ok(Drawing { canvas, items })
}

/// One module cell recovered from a drawn shape: its center and extent in
/// drawing canvas units.
struct Cell {
    center_x: f64,
    center_y: f64,
    cell: f64,
}

/// Recovers the [`QrMatrix`] from an Eikogram drawing.
///
/// The drawing is expected to be a matrix-symbol projection (as produced by
/// [`to_drawing`]): a full-canvas background shape and one filled shape per
/// dark module (square/rounded rect or dot), in module units. The grid is
/// rebuilt from the dark shapes' bounding box and the uniform margin, then
/// projected through [`eikomatrix::FromMatrix`].
///
/// # Errors
///
/// Returns a [`LossReport`] when the drawing holds no module shapes, the
/// module shapes are irregular or do not tile a grid, the margins are not a
/// uniform quiet zone, or the recovered grid matches no QR symbol family.
pub fn from_drawing(drawing: &Drawing) -> Result<QrMatrix, LossReport> {
    let scale = if drawing.canvas.scale == 0 {
        1.0
    } else {
        drawing.canvas.scale as f64
    };
    let canvas_width = drawing.canvas.width;
    let canvas_height = drawing.canvas.height;
    let eps: f64 = 1e-6;

    let mut cells = Vec::new();
    for item in &drawing.items {
        let Item::Draw(draw) = item else {
            continue;
        };
        let DrawBody::Shape(shape) = &draw.body else {
            continue;
        };
        let (center_x, center_y, cell, box_width, box_height) = match shape.kind {
            ShapeKind::Rect {
                x,
                y,
                width,
                height,
            }
            | ShapeKind::RoundedRect {
                x,
                y,
                width,
                height,
                ..
            } => (x + width / 2.0, y + height / 2.0, width, width, height),
            ShapeKind::Ellipse { cx, cy, rx, ry } => {
                if (rx - ry).abs() > eps.max(rx.abs() * 1e-3) {
                    return Err(LossReport::loss(
                        "irregular-module",
                        format!("elliptical module has unequal radii {rx} and {ry}"),
                    ));
                }
                let cell = rx / DOT_RADIUS_RATIO;
                (cx, cy, cell, cell, cell)
            }
        };
        let center_x = center_x / scale;
        let center_y = center_y / scale;
        let cell = cell / scale;
        let box_width = box_width / scale;
        let box_height = box_height / scale;
        // The full-canvas shape is the light background, not a module.
        if box_width >= canvas_width - eps && box_height >= canvas_height - eps {
            continue;
        }
        if cell <= 0.0 {
            return Err(LossReport::loss(
                "irregular-module",
                format!("module shape has non-positive extent {cell}"),
            ));
        }
        if (box_width - box_height).abs() > cell * 1e-3 {
            return Err(LossReport::loss(
                "irregular-module",
                format!("module shape is not square ({box_width} x {box_height})"),
            ));
        }
        cells.push(Cell {
            center_x,
            center_y,
            cell,
        });
    }
    if cells.is_empty() {
        return Err(LossReport::loss(
            "empty-matrix",
            "drawing contains no matrix modules",
        ));
    }

    let cell = cells[0].cell;
    if cells
        .iter()
        .any(|candidate| (candidate.cell - cell).abs() > cell * 1e-3)
    {
        return Err(LossReport::loss(
            "irregular-module",
            "module shapes have differing extents",
        ));
    }

    let half = cell / 2.0;
    let min_x = cells
        .iter()
        .map(|c| c.center_x - half)
        .fold(f64::INFINITY, f64::min);
    let min_y = cells
        .iter()
        .map(|c| c.center_y - half)
        .fold(f64::INFINITY, f64::min);
    let max_x = cells
        .iter()
        .map(|c| c.center_x + half)
        .fold(f64::NEG_INFINITY, f64::max);
    let max_y = cells
        .iter()
        .map(|c| c.center_y + half)
        .fold(f64::NEG_INFINITY, f64::max);

    let grid_width_f = (max_x - min_x) / cell;
    let grid_height_f = (max_y - min_y) / cell;
    if (grid_width_f - grid_width_f.round()).abs() > 1e-3
        || (grid_height_f - grid_height_f.round()).abs() > 1e-3
        || grid_width_f.round() < 1.0
        || grid_height_f.round() < 1.0
    {
        return Err(LossReport::loss(
            "irregular-grid",
            format!("module shapes do not tile a grid ({grid_width_f} x {grid_height_f})"),
        ));
    }
    let grid_width = grid_width_f.round() as usize;
    let grid_height = grid_height_f.round() as usize;

    let margins = [
        min_x / cell,
        min_y / cell,
        (canvas_width - max_x) / cell,
        (canvas_height - max_y) / cell,
    ];
    let border = margins[0].round();
    if margins
        .iter()
        .any(|margin| *margin < -1e-3 || (*margin - border).abs() > 1e-3)
    {
        return Err(LossReport::loss(
            "quiet-zone",
            format!("drawing margins {margins:?} are not a uniform quiet zone"),
        ));
    }
    if border < 0.0 || border > f64::from(u8::MAX) {
        return Err(LossReport::loss(
            "quiet-zone",
            format!("quiet zone of {border} modules exceeds the matrix model's u8 limit"),
        ));
    }

    let mut modules = vec![false; grid_width * grid_height];
    for candidate in &cells {
        let col = ((candidate.center_x - min_x) / cell).floor();
        let row = ((candidate.center_y - min_y) / cell).floor();
        if col < 0.0 || row < 0.0 || col >= grid_width as f64 || row >= grid_height as f64 {
            return Err(LossReport::loss(
                "irregular-grid",
                "module shape falls outside the recovered grid",
            ));
        }
        modules[row as usize * grid_width + col as usize] = true;
    }

    let matrix = eikomatrix::Matrix::new(grid_width, grid_height, modules, border as u8)?;
    QrMatrix::from_matrix(&matrix)
}

impl ToDrawing for QrMatrix {
    fn to_drawing(&self) -> Result<Drawing, eikogram::LossReport> {
        crate::svg::to_drawing(self, &SvgOptions::default()).map_err(eikogram_loss)
    }
}

impl FromDrawing for QrMatrix {
    fn from_drawing(drawing: &Drawing) -> Result<Self, eikogram::LossReport> {
        crate::svg::from_drawing(drawing).map_err(eikogram_loss)
    }
}

/// Converts an [`eikomatrix::LossReport`] into the vector super-model's
/// report (the same code/detail entries).
fn eikogram_loss(report: LossReport) -> eikogram::LossReport {
    let mut out = eikogram::LossReport::faithful();
    for entry in report.entries() {
        out.push(entry.code.clone(), entry.detail.clone());
    }
    out
}
