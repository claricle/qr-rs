//! The projection contract between a format model and the Eikomatrix Matrix
//! Symbol Model: the [`ToMatrix`] / [`FromMatrix`] traits and the
//! [`LossReport`] every projection carries (faithful or loud).
//!
//! A format model projects into the format-free matrix model and back through
//! one projection pair; the projection lives with its format model (the
//! `eikomatrix.rs` module of a symbology crate). The hub composes projections
//! through the super-model.

use std::fmt;

use crate::matrix::Matrix;

/// The report a projection carries: empty when faithful, one entry per loss
/// when loud. It doubles as the projection error: a projection that cannot
/// run answers with a report whose entry explains the failure.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LossReport {
    entries: Vec<LossEntry>,
}

/// One recorded loss: a stable machine-readable code and a human-readable
/// detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LossEntry {
    pub code: String,
    pub detail: String,
}

impl LossReport {
    /// The faithful report: nothing was lost.
    #[must_use]
    pub fn faithful() -> Self {
        LossReport {
            entries: Vec::new(),
        }
    }

    /// A one-entry report.
    #[must_use]
    pub fn loss(code: impl Into<String>, detail: impl Into<String>) -> Self {
        LossReport {
            entries: vec![LossEntry {
                code: code.into(),
                detail: detail.into(),
            }],
        }
    }

    /// Whether the projection lost nothing.
    #[must_use]
    pub fn is_faithful(&self) -> bool {
        self.entries.is_empty()
    }

    /// The recorded losses in order.
    #[must_use]
    pub fn entries(&self) -> &[LossEntry] {
        &self.entries
    }

    /// Records one loss.
    pub fn push(&mut self, code: impl Into<String>, detail: impl Into<String>) {
        self.entries.push(LossEntry {
            code: code.into(),
            detail: detail.into(),
        });
    }

    /// Merges another report's losses into this one.
    pub fn merge(&mut self, other: LossReport) {
        self.entries.extend(other.entries);
    }
}

impl fmt::Display for LossReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.entries.is_empty() {
            return write!(f, "faithful projection");
        }
        for (index, entry) in self.entries.iter().enumerate() {
            if index > 0 {
                write!(f, "; ")?;
            }
            write!(f, "{}: {}", entry.code, entry.detail)?;
        }
        Ok(())
    }
}

impl std::error::Error for LossReport {}

/// Projects a format model into the format-free Eikomatrix Matrix Symbol
/// Model.
pub trait ToMatrix {
    /// Projects into a matrix, reporting any loss.
    ///
    /// # Errors
    ///
    /// Returns a [`LossReport`] describing why the projection could not run.
    fn to_matrix(&self) -> Result<Matrix, LossReport>;
}

/// Projects the Eikomatrix Matrix Symbol Model into a format model.
pub trait FromMatrix: Sized {
    /// Builds the format model from a matrix, reporting any loss.
    ///
    /// # Errors
    ///
    /// Returns a [`LossReport`] describing why the projection could not run.
    fn from_matrix(matrix: &Matrix) -> Result<Self, LossReport>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faithful_report_is_empty() {
        let report = LossReport::faithful();
        assert!(report.is_faithful());
        assert!(report.entries().is_empty());
        assert_eq!(report, LossReport::default());
        assert_eq!(report.to_string(), "faithful projection");
    }

    #[test]
    fn loss_report_records_and_merges() {
        let mut report = LossReport::loss("unsupported-symbol", "symbology dropped");
        assert!(!report.is_faithful());
        report.push("quiet-zone", "quiet zone approximated");
        let mut other = LossReport::faithful();
        other.push("mask", "mask unresolved");
        report.merge(other);
        assert_eq!(report.entries().len(), 3);
        assert_eq!(report.entries()[0].code, "unsupported-symbol");
        assert_eq!(report.entries()[2].detail, "mask unresolved");
        let text = report.to_string();
        assert!(
            text.contains("unsupported-symbol: symbology dropped"),
            "{text}"
        );
        assert!(text.contains("mask: mask unresolved"), "{text}");
    }
}
