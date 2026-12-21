//! The matrix symbol: the module grid plus its quiet zone.

use crate::projection::LossReport;

/// A 2-D matrix symbol: the module grid plus its quiet zone.
///
/// `modules` is the row-major module grid, `true` for a dark module. The
/// quiet zone is metadata — it is not part of the grid; projections apply it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matrix {
    pub width: usize,
    pub height: usize,
    pub modules: Vec<bool>,
    pub quiet_zone: u8,
}

impl Matrix {
    /// Builds a matrix symbol from its module grid.
    ///
    /// # Errors
    ///
    /// Returns a [`LossReport`] when an extent is zero, the module buffer
    /// length does not equal `width * height`, or `width * height` overflows.
    pub fn new(
        width: usize,
        height: usize,
        modules: Vec<bool>,
        quiet_zone: u8,
    ) -> Result<Self, LossReport> {
        if width == 0 || height == 0 {
            return Err(LossReport::loss(
                "empty-matrix",
                format!("matrix extent {width}x{height} must be non-zero"),
            ));
        }
        let expected = width.checked_mul(height).ok_or_else(|| {
            LossReport::loss(
                "dimension-overflow",
                format!("matrix extent {width}x{height} overflows"),
            )
        })?;
        if modules.len() != expected {
            return Err(LossReport::loss(
                "module-count",
                format!(
                    "matrix {width}x{height} expects {expected} modules, got {}",
                    modules.len()
                ),
            ));
        }
        Ok(Self {
            width,
            height,
            modules,
            quiet_zone,
        })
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

    /// The module rows as slices of length `width`.
    pub fn rows(&self) -> impl Iterator<Item = &[bool]> {
        self.modules.chunks_exact(self.width)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_degenerate_and_mismatched_grids() {
        let empty = Matrix::new(0, 1, Vec::new(), 4).expect_err("zero width rejected");
        assert_eq!(empty.entries()[0].code, "empty-matrix");
        let short = Matrix::new(2, 2, vec![true; 3], 4).expect_err("short buffer rejected");
        assert_eq!(short.entries()[0].code, "module-count");
        let overflow = Matrix::new(usize::MAX, 2, Vec::new(), 4).expect_err("overflow rejected");
        assert_eq!(overflow.entries()[0].code, "dimension-overflow");
    }

    #[test]
    fn grid_accessors_follow_row_major_order() {
        let matrix = Matrix::new(3, 2, vec![true, false, false, false, false, true], 2).unwrap();
        assert_eq!(matrix.module(0, 0), Some(true));
        assert_eq!(matrix.module(0, 2), Some(false));
        assert_eq!(matrix.module(1, 2), Some(true));
        assert_eq!(matrix.module(2, 0), None);
        assert_eq!(matrix.module(0, 3), None);
        assert!(!matrix.is_dark(2, 0));
        assert!(matrix.is_dark(1, 2));
        let rows: Vec<&[bool]> = matrix.rows().collect();
        assert_eq!(
            rows,
            vec![&[true, false, false][..], &[false, false, true][..]]
        );
        assert_eq!(matrix.to_ascii(), "#..\n..#\n");
    }
}
