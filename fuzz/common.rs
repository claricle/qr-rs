//! Shared invariants for the QR decoder fuzz targets.
//!
//! `decode` returns `Ok` or a typed `DecodeError`; a panic is a bug. Whenever
//! a matrix decodes, the decoded payload must stay bounded by what the module
//! grid can carry — a fixed matrix cannot expand into an unbounded string, a
//! segment list, or segment payload.

use eikomatrix_qr::{Decoded, DecodedSegment};

/// Check that a decoded payload is bounded by `cells` modules.
pub fn check_decoded(decoded: &Decoded, cells: usize) {
    let bound = cells.saturating_mul(16).saturating_add(64);
    assert!(
        decoded.text.len() <= bound,
        "decoded text of {} bytes from {cells} modules",
        decoded.text.len()
    );
    assert!(
        decoded.segments.len() <= bound,
        "{} decoded segments from {cells} modules",
        decoded.segments.len()
    );
    for segment in &decoded.segments {
        let size = match segment {
            DecodedSegment::Numeric(text) | DecodedSegment::Alphanumeric(text) => text.len(),
            DecodedSegment::Byte(bytes)
            | DecodedSegment::Kanji(bytes)
            | DecodedSegment::Hanzi(bytes) => bytes.len(),
        };
        assert!(
            size <= bound,
            "a decoded segment of {size} units from {cells} modules"
        );
    }
}
