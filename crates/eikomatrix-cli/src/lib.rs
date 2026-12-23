//! Validation of matrix symbol files for the `eikomatrix` command.
//!
//! A matrix symbol file is one of:
//!
//! * a module-grid text file — rows of `#` (dark) and `.` (light) modules,
//!   as produced by [`eikomatrix_qr::QrMatrix::to_ascii`];
//! * a PNG projection of a symbol, as produced by
//!   [`eikomatrix_qr::to_png`].
//!
//! Each is projected back to a [`eikomatrix_qr::QrMatrix`] — through the
//! [`eikomatrix::Matrix`] super-model for text grids and
//! [`eikomatrix_qr::from_surface`] for PNG — and decoded with
//! [`eikomatrix_qr::decode`]. A file is valid when every step succeeds: the
//! grid matches a supported QR symbol family (QR Code, Micro QR Code or
//! rMQR), its format and version information agree with the grid, and the
//! payload decodes.

use std::path::Path;

use eikomatrix::{FromMatrix, Matrix};
use eikomatrix_qr::{
    decode, from_surface, Decoded, EcLevel, Fnc1, QrMatrix, RmqrSize, StructuredAppend, SymbolKind,
};
use eikopixel::ToSurface;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The symbol metadata and decoded payload of a valid matrix symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    /// The symbol family (QR Code, Micro QR Code or rMQR).
    pub kind: SymbolKind,
    /// The symbol version: 1–40 for QR, 1–4 for Micro QR (M1–M4), and the
    /// ISO/IEC 23941 version indicator 0–31 for rMQR.
    pub version: u8,
    /// The error-correction level (`None` for Micro QR M1).
    pub error_level: Option<EcLevel>,
    /// The data mask pattern number.
    pub mask: u8,
    /// The module grid width in modules, excluding the quiet zone.
    pub width: usize,
    /// The module grid height in modules, excluding the quiet zone.
    pub height: usize,
    /// The quiet zone in modules (4 for QR; 2 for Micro QR and rMQR).
    pub quiet_zone: u8,
    /// The decoded text.
    pub payload: String,
    /// The last ECI assignment number, if any.
    pub eci: Option<u32>,
    /// The FNC1 mode: `"first"`, or the second-position application
    /// indicator, if any.
    pub fnc1: Option<String>,
    /// The Structured Append header, if any.
    pub structured_append: Option<StructuredAppend>,
}

impl Symbol {
    /// The symbol family as a JSON / snake_case slug: `qr`, `micro_qr` or
    /// `rmqr`.
    #[must_use]
    pub fn kind_slug(&self) -> &'static str {
        match self.kind {
            SymbolKind::Qr => "qr",
            SymbolKind::MicroQr => "micro_qr",
            SymbolKind::Rmqr => "rmqr",
        }
    }

    /// The symbol family as a display name: `QR Code`, `Micro QR Code` or
    /// `rMQR`.
    #[must_use]
    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            SymbolKind::Qr => "QR Code",
            SymbolKind::MicroQr => "Micro QR Code",
            SymbolKind::Rmqr => "rMQR",
        }
    }
}

/// The outcome of validating one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The file is a valid matrix symbol.
    Valid(Symbol),
    /// The file was read but is not a valid matrix symbol.
    Invalid(String),
    /// The file could not be read.
    Error(String),
}

impl Verdict {
    /// The process exit code this verdict contributes: 0 valid, 1 invalid,
    /// 2 error.
    #[must_use]
    pub fn exit_code(&self) -> u8 {
        match self {
            Verdict::Valid(_) => 0,
            Verdict::Invalid(_) => 1,
            Verdict::Error(_) => 2,
        }
    }
}

/// Validates the bytes of one matrix symbol file.
///
/// The input format is detected from the content: a PNG stream or a
/// module-grid text file (`#` dark, `.` light).
///
/// # Errors
///
/// Returns a human-readable reason when the bytes are not a valid matrix
/// symbol.
pub fn validate_bytes(bytes: &[u8]) -> Result<Symbol, String> {
    let matrix = if bytes.starts_with(PNG_SIGNATURE) {
        qr_matrix_from_png(bytes)?
    } else {
        qr_matrix_from_text(bytes)?
    };
    let decoded = decode(&matrix).map_err(|error| error.to_string())?;
    Ok(symbol_from(&matrix, decoded))
}

/// Validates one matrix symbol file on disk.
#[must_use]
pub fn validate_path(path: &Path) -> Verdict {
    match std::fs::read(path) {
        Ok(bytes) => match validate_bytes(&bytes) {
            Ok(symbol) => Verdict::Valid(symbol),
            Err(reason) => Verdict::Invalid(reason),
        },
        Err(error) => Verdict::Error(error.to_string()),
    }
}

fn symbol_from(matrix: &QrMatrix, decoded: Decoded) -> Symbol {
    Symbol {
        kind: matrix.kind(),
        version: matrix.version(),
        error_level: matrix.ec_level(),
        mask: matrix.mask(),
        width: matrix.width(),
        height: matrix.height(),
        quiet_zone: matrix.quiet_zone(),
        payload: decoded.text,
        eci: decoded.eci,
        fnc1: decoded.fnc1.map(|fnc1| match fnc1 {
            Fnc1::FirstPosition => "first".to_string(),
            Fnc1::SecondPosition(indicator) => indicator.to_string(),
        }),
        structured_append: decoded.structured_append,
    }
}

// --- Module-grid text files --------------------------------------------------

struct Grid {
    width: usize,
    height: usize,
    modules: Vec<bool>,
}

fn qr_matrix_from_text(bytes: &[u8]) -> Result<QrMatrix, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| {
        "not a matrix symbol: expected a module-grid text file or a PNG projection".to_string()
    })?;
    let trimmed = text.strip_prefix('\u{feff}').unwrap_or(text).trim_start();
    if trimmed.starts_with('<') {
        return Err(
            "SVG input is not supported yet: pass a module-grid text file or a PNG projection"
                .to_string(),
        );
    }
    let grid = parse_grid(text)?;
    let quiet_zone = expected_quiet_zone(grid.width, grid.height)?;
    let matrix = Matrix::new(grid.width, grid.height, grid.modules, quiet_zone)
        .map_err(|r| r.to_string())?;
    QrMatrix::from_matrix(&matrix).map_err(|report| report.to_string())
}

fn parse_grid(text: &str) -> Result<Grid, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<&str> = text.lines().collect();
    let mut end = lines.len();
    while end > 0 && lines[end - 1].trim().is_empty() {
        end -= 1;
    }
    let lines = &lines[..end];
    if lines.is_empty() {
        return Err("empty module grid".to_string());
    }
    let width = lines[0].trim_end().chars().count();
    let mut modules = Vec::with_capacity(width * lines.len());
    for (index, raw_line) in lines.iter().enumerate() {
        let number = index + 1;
        let line = raw_line.trim_end();
        if line.is_empty() {
            return Err(format!("line {number}: empty row in the module grid"));
        }
        let mut count = 0usize;
        for module in line.chars() {
            match module {
                '#' => modules.push(true),
                '.' => modules.push(false),
                other => {
                    return Err(format!(
                        "line {number}: expected '#' or '.', found {other:?}"
                    ))
                }
            }
            count += 1;
        }
        if count != width {
            return Err(format!(
                "line {number}: expected {width} modules, got {count}"
            ));
        }
    }
    Ok(Grid {
        width,
        height: lines.len(),
        modules,
    })
}

/// The quiet zone the matrix model expects for a grid of this extent, or an
/// error when the extent matches no supported QR symbol family.
fn expected_quiet_zone(width: usize, height: usize) -> Result<u8, String> {
    if width == height && (21..=177).contains(&width) && (width - 17) % 4 == 0 {
        return Ok(4);
    }
    if width == height && matches!(width, 11 | 13 | 15 | 17) {
        return Ok(2);
    }
    if let (Ok(h), Ok(w)) = (u8::try_from(height), u8::try_from(width)) {
        if RmqrSize::from_dimensions(h, w).is_some() {
            return Ok(2);
        }
    }
    Err(format!(
        "grid {width}x{height} matches no supported QR symbol family"
    ))
}

// --- PNG projection ----------------------------------------------------------

fn qr_matrix_from_png(bytes: &[u8]) -> Result<QrMatrix, String> {
    let png = eikopixel_png::Png::decode(bytes).map_err(|error| format!("PNG: {error}"))?;
    let surface = png
        .to_surface()
        .map_err(|report| format!("PNG: {report}"))?;
    from_surface(&surface).map_err(|report| format!("PNG: {report}"))
}

// --- Output rendering --------------------------------------------------------

/// One human-readable result line for a valid or invalid file, or `None` for
/// an unreadable file (reported on stderr).
#[must_use]
pub fn text_line(path: &str, verdict: &Verdict) -> Option<String> {
    match verdict {
        Verdict::Valid(symbol) => Some(format!("{path}: valid: {}", describe(symbol))),
        Verdict::Invalid(reason) => Some(format!("{path}: invalid: {reason}")),
        Verdict::Error(_) => None,
    }
}

/// The one-line description of a valid symbol: family, version, error
/// level, mask, module grid and decoded payload.
#[must_use]
pub fn describe(symbol: &Symbol) -> String {
    let error_level = match symbol.error_level {
        Some(level) => format!("error level {level}"),
        None => "no error correction".to_string(),
    };
    format!(
        "{} version {}, {error_level}, mask {}, {}x{} modules, payload {:?}",
        symbol.kind_name(),
        symbol.version,
        symbol.mask,
        symbol.width,
        symbol.height,
        symbol.payload
    )
}

/// Renders the `--json` output: a JSON array with one object per file.
#[must_use]
pub fn render_json(items: &[(String, Verdict)]) -> String {
    let mut out = String::from("[");
    for (index, (path, verdict)) in items.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push('\n');
        out.push_str("  ");
        render_json_item(&mut out, path, verdict);
    }
    if !items.is_empty() {
        out.push('\n');
    }
    out.push(']');
    out
}

fn render_json_item(out: &mut String, path: &str, verdict: &Verdict) {
    out.push_str("{\"path\":");
    push_json_string(out, path);
    match verdict {
        Verdict::Valid(symbol) => {
            out.push_str(",\"status\":\"valid\",\"kind\":");
            push_json_string(out, symbol.kind_slug());
            out.push_str(&format!(",\"version\":{}", symbol.version));
            out.push_str(",\"error_level\":");
            match symbol.error_level {
                Some(level) => push_json_string(out, &level.to_string()),
                None => out.push_str("null"),
            }
            out.push_str(&format!(
                ",\"mask\":{},\"width\":{},\"height\":{},\"quiet_zone\":{}",
                symbol.mask, symbol.width, symbol.height, symbol.quiet_zone
            ));
            out.push_str(",\"payload\":");
            push_json_string(out, &symbol.payload);
            out.push_str(",\"eci\":");
            match symbol.eci {
                Some(eci) => out.push_str(&eci.to_string()),
                None => out.push_str("null"),
            }
            out.push_str(",\"fnc1\":");
            match &symbol.fnc1 {
                Some(fnc1) => push_json_string(out, fnc1),
                None => out.push_str("null"),
            }
            out.push_str(",\"structured_append\":");
            match symbol.structured_append {
                Some(append) => out.push_str(&format!(
                    "{{\"index\":{},\"total\":{},\"parity\":{}}}",
                    append.index, append.total, append.parity
                )),
                None => out.push_str("null"),
            }
            out.push('}');
        }
        Verdict::Invalid(reason) => {
            out.push_str(",\"status\":\"invalid\",\"error\":");
            push_json_string(out, reason);
            out.push('}');
        }
        Verdict::Error(message) => {
            out.push_str(",\"status\":\"error\",\"error\":");
            push_json_string(out, message);
            out.push('}');
        }
    }
}

fn push_json_string(out: &mut String, value: &str) {
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use eikomatrix_qr::{encode, encode_micro, encode_rmqr, to_png, PngOptions};

    #[test]
    fn validates_a_qr_text_grid() {
        let matrix = encode("HELLO WORLD").unwrap();
        let symbol = validate_bytes(matrix.to_ascii().as_bytes()).unwrap();
        assert_eq!(symbol.kind, SymbolKind::Qr);
        assert_eq!(symbol.version, matrix.version());
        assert_eq!(symbol.payload, "HELLO WORLD");
        assert_eq!(symbol.width, 21);
        assert_eq!(symbol.quiet_zone, 4);
        assert_eq!(symbol.kind_slug(), "qr");
        assert_eq!(symbol.kind_name(), "QR Code");
    }

    #[test]
    fn validates_micro_and_rmqr_text_grids() {
        let micro = encode_micro("12345").unwrap();
        let symbol = validate_bytes(micro.to_ascii().as_bytes()).unwrap();
        assert_eq!(symbol.kind, SymbolKind::MicroQr);
        assert_eq!(symbol.payload, "12345");
        assert_eq!(symbol.quiet_zone, 2);

        let rmqr = encode_rmqr("HELLO WORLD").unwrap();
        let symbol = validate_bytes(rmqr.to_ascii().as_bytes()).unwrap();
        assert_eq!(symbol.kind, SymbolKind::Rmqr);
        assert_eq!(symbol.payload, "HELLO WORLD");
    }

    #[test]
    fn validates_a_png_projection() {
        let matrix = encode("PNG PAYLOAD").unwrap();
        let png = to_png(&matrix, &PngOptions::default());
        let symbol = validate_bytes(&png).unwrap();
        assert_eq!(symbol.payload, "PNG PAYLOAD");
        assert_eq!(symbol.kind, SymbolKind::Qr);
    }

    #[test]
    fn rejects_a_grid_with_broken_format_information() {
        let row = "#".repeat(21);
        let text = (0..21)
            .map(|_| row.clone())
            .collect::<Vec<String>>()
            .join("\n");
        let reason = validate_bytes(text.as_bytes()).unwrap_err();
        assert!(
            reason.contains("format information"),
            "an all-dark grid has no readable format information: {reason}"
        );
    }

    #[test]
    fn rejects_malformed_and_unknown_extents() {
        assert_eq!(validate_bytes(b"").unwrap_err(), "empty module grid");
        assert!(validate_bytes(b"#.#.\n")
            .unwrap_err()
            .contains("matches no supported QR symbol family"));
        assert!(validate_bytes(b"###\n#.\n")
            .unwrap_err()
            .contains("expected 3 modules, got 2"));
        assert!(validate_bytes(b"#x\n")
            .unwrap_err()
            .contains("expected '#' or '.'"));
        assert!(
            validate_bytes(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>")
                .unwrap_err()
                .contains("SVG input is not supported yet")
        );
        assert!(validate_bytes(b"\xff\xfe").is_err());
    }

    #[test]
    fn json_escapes_strings() {
        let mut out = String::new();
        push_json_string(&mut out, "a\"b\\c\nd\u{1d}");
        assert_eq!(out, "\"a\\\"b\\\\c\\nd\\u001d\"");
    }

    #[test]
    fn renders_text_and_json_reports() {
        let matrix = encode("HELLO").unwrap();
        let valid = Verdict::Valid(validate_bytes(matrix.to_ascii().as_bytes()).unwrap());
        let invalid = Verdict::Invalid("unreadable format information".to_string());
        let error = Verdict::Error("No such file".to_string());

        let line = text_line("ok.txt", &valid).unwrap();
        assert!(line.starts_with("ok.txt: valid: QR Code version 1, error level "));
        assert!(line.contains("payload \"HELLO\""));
        assert_eq!(
            text_line("bad.txt", &invalid).unwrap(),
            "bad.txt: invalid: unreadable format information"
        );
        assert_eq!(text_line("missing.txt", &error), None);
        assert_eq!(valid.exit_code(), 0);
        assert_eq!(invalid.exit_code(), 1);
        assert_eq!(error.exit_code(), 2);

        let json = render_json(&[
            ("ok.txt".to_string(), valid),
            ("bad.txt".to_string(), invalid),
            ("missing.txt".to_string(), error),
        ]);
        assert!(json.starts_with("[\n  {\"path\":\"ok.txt\",\"status\":\"valid\",\"kind\":\"qr\""));
        assert!(json.contains("\"payload\":\"HELLO\""));
        assert!(json.contains("{\"path\":\"bad.txt\",\"status\":\"invalid\",\"error\":\"unreadable format information\"}"));
        assert!(json.contains(
            "{\"path\":\"missing.txt\",\"status\":\"error\",\"error\":\"No such file\"}"
        ));
        assert!(json.ends_with(']'));
    }
}
