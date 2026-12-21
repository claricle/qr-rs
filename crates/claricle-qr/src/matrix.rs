use crate::ec::EcLevel;

/// The family of 2D matrix symbols.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymbolKind {
    /// A standard QR Code symbol (versions 1–40).
    Qr,
    /// A Micro QR Code symbol (versions M1–M4).
    MicroQr,
    /// An rMQR symbol.
    Rmqr,
}

/// A 2D matrix symbol: the module grid plus its symbol metadata.
///
/// `modules` is the square (or rectangular) module grid in row-major order,
/// `true` for a dark module. The quiet zone is metadata — it is not part of
/// the grid; projections apply it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrMatrix {
    kind: SymbolKind,
    version: u8,
    ec_level: Option<EcLevel>,
    mask: u8,
    width: usize,
    height: usize,
    modules: Vec<bool>,
    quiet_zone: u8,
}

impl QrMatrix {
    pub(crate) fn new(
        kind: SymbolKind,
        version: u8,
        ec_level: Option<EcLevel>,
        mask: u8,
        width: usize,
        height: usize,
        modules: Vec<bool>,
    ) -> Self {
        assert_eq!(modules.len(), width * height);
        let quiet_zone = match kind {
            SymbolKind::Qr => 4,
            SymbolKind::MicroQr | SymbolKind::Rmqr => 2,
        };
        Self {
            kind,
            version,
            ec_level,
            mask,
            width,
            height,
            modules,
            quiet_zone,
        }
    }

    /// The symbol family.
    #[must_use]
    pub fn kind(&self) -> SymbolKind {
        self.kind
    }

    /// The symbol version: 1–40 for QR, 1–4 for Micro QR (M1–M4), and the
    /// ISO/IEC 23941 version indicator 0–31 for rMQR.
    #[must_use]
    pub fn version(&self) -> u8 {
        self.version
    }

    /// The error-correction level (`None` for Micro QR M1, which has none).
    #[must_use]
    pub fn ec_level(&self) -> Option<EcLevel> {
        self.ec_level
    }

    /// The data mask pattern number.
    #[must_use]
    pub fn mask(&self) -> u8 {
        self.mask
    }

    /// The module grid width (excluding the quiet zone).
    #[must_use]
    pub fn width(&self) -> usize {
        self.width
    }

    /// The module grid height (excluding the quiet zone).
    #[must_use]
    pub fn height(&self) -> usize {
        self.height
    }

    /// The quiet zone width in modules (4 for QR; 2 for Micro QR / rMQR).
    #[must_use]
    pub fn quiet_zone(&self) -> u8 {
        self.quiet_zone
    }

    /// Returns whether the module at `(row, column)` is dark, or `None` when
    /// either index is out of bounds.
    #[must_use]
    pub fn module(&self, row: usize, column: usize) -> Option<bool> {
        if row < self.height && column < self.width {
            Some(self.modules[row * self.width + column])
        } else {
            None
        }
    }

    /// Returns whether the module at `(row, column)` is dark; out-of-bounds
    /// reads are light (`false`).
    #[must_use]
    pub fn is_dark(&self, row: usize, column: usize) -> bool {
        self.module(row, column).unwrap_or(false)
    }

    /// The module rows as slices of length `width()`.
    pub fn rows(&self) -> impl Iterator<Item = &[bool]> {
        self.modules.chunks_exact(self.width)
    }

    /// The raw module grid in row-major order.
    #[must_use]
    pub fn modules(&self) -> &[bool] {
        &self.modules
    }

    /// A compact ASCII rendering of the module grid (`#` dark, `.` light),
    /// one line per row. Intended for diagnostics and tests.
    #[must_use]
    pub fn to_ascii(&self) -> String {
        let mut out = String::with_capacity(self.height * (self.width + 1));
        for row in self.rows() {
            for &dark in row {
                out.push(if dark { '#' } else { '.' });
            }
            out.push('\n');
        }
        out
    }
}
