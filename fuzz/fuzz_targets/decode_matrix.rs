#![no_main]

//! Byte-level fuzzing of the matrix decoder.
//!
//! The first input byte selects one of the supported symbol geometries:
//! QR Code versions 1–40, Micro QR M1–M4, or one of the 32 rMQR sizes. The
//! remaining bits fill the module grid, which is rebuilt through the public
//! `eikomatrix::Matrix` super-model (`QrMatrix::from_matrix`) and decoded
//! with `decode`. That exercises the format-information and version-
//! information readers, the function-pattern and data-position maps, the
//! mask reversal, the Reed–Solomon error-correction path and the segment
//! bitstream parser for all three symbol families.
//!
//! A typed `DecodeError` (or a loud `LossReport` from `from_matrix`) is the
//! accepted outcome for most grids; a panic is a bug that libFuzzer records
//! as a crash artifact. Every accepted matrix must project to the super-model
//! and rebuild identically, and a successful decode must stay bounded by the
//! grid size.

#[path = "../common.rs"]
mod common;

use eikomatrix::{FromMatrix, Matrix, ToMatrix};
use eikomatrix_qr::{decode, QrMatrix, RmqrSize};
use libfuzzer_sys::fuzz_target;
use std::panic::catch_unwind;

/// The number of supported geometries: 40 QR versions, 4 Micro QR versions,
/// 32 rMQR sizes.
const GEOMETRIES: usize = 40 + 4 + 32;

fuzz_target!(|data: &[u8]| {
    // Fail outside the catch so libFuzzer records the crashing input.
    catch_unwind(|| check(data)).expect("QR matrix decode panicked");
});

/// Maps the selector byte to `(width, height, quiet_zone)` for a supported
/// symbol geometry.
fn geometry(selector: u8) -> (usize, usize, u8) {
    let index = usize::from(selector) % GEOMETRIES;
    if index < 40 {
        let version = (index + 1) as u8;
        let size = 17 + 4 * usize::from(version);
        (size, size, 4)
    } else if index < 44 {
        let version = (index - 40 + 1) as u8;
        let size = 8 + 2 * usize::from(version) + 1;
        (size, size, 2)
    } else {
        let sizes: Vec<RmqrSize> = RmqrSize::all().collect();
        let size = sizes[(index - 44) % sizes.len()];
        (usize::from(size.width()), usize::from(size.height()), 2)
    }
}

fn check(data: &[u8]) {
    let selector = data.first().copied().unwrap_or(0);
    let (width, height, quiet_zone) = geometry(selector);
    let bits = data.get(1..).unwrap_or(&[]);
    let cells = width * height;
    let modules: Vec<bool> = (0..cells)
        .map(|i| {
            if bits.is_empty() {
                return false;
            }
            let byte = bits[(i / 8) % bits.len()];
            (byte >> (7 - (i % 8))) & 1 == 1
        })
        .collect();

    let Ok(matrix) = Matrix::new(width, height, modules, quiet_zone) else {
        return;
    };
    let Ok(qr) = QrMatrix::from_matrix(&matrix) else {
        // A grid without readable format/version information is loud.
        return;
    };

    // A valid QR matrix projects to the super-model and rebuilds identically.
    let projected = qr
        .to_matrix()
        .expect("a valid QR matrix projects to the super-model");
    assert_eq!(projected.width, width);
    assert_eq!(projected.height, height);
    assert_eq!(projected.modules, qr.modules());
    assert_eq!(projected.quiet_zone, quiet_zone);
    let rebuilt = QrMatrix::from_matrix(&projected).expect("a valid matrix rebuilds");
    assert_eq!(rebuilt, qr);

    // A typed decode error is accepted; a successful decode is bounded.
    if let Ok(decoded) = decode(&qr) {
        common::check_decoded(&decoded, cells);
    }
}
