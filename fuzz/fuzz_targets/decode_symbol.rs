#![no_main]

//! Structure-aware fuzzing of the symbol encoder/decoder round trip across
//! QR Code, Micro QR and rMQR.
//!
//! The input selects a symbol family, error-correction level and options
//! (version/size, mask, ECI, FNC1, Structured Append) and supplies the
//! payload text. The target encodes a valid symbol with the public encoder
//! API, asserts that the decoder accepts it, then flips a handful of modules
//! (including format/version information and codeword bits) and decodes the
//! damaged matrix again. The damaged decode exercises the format-information
//! reader's error tolerance, mask reversal, Reed–Solomon correction and its
//! failure paths, and the segment bitstream parser on corrupted payloads.
//!
//! Typed encoder errors (`Error`) and typed decoder errors (`DecodeError`)
//! are accepted outcomes. An encoded symbol that the decoder refuses is a bug
//! of the encoder/decoder pair, and a panic is a bug recorded by libFuzzer.

#[path = "../common.rs"]
mod common;

use eikomatrix::{FromMatrix, Matrix};
use eikomatrix_qr::{
    decode, encode_micro_with, encode_rmqr_with, encode_structured, encode_with,
    ApplicationIndicator, EcLevel, EncodeOptions, Fnc1, MicroOptions, QrMatrix, RmqrOptions,
    RmqrSize,
};
use libfuzzer_sys::fuzz_target;
use std::panic::catch_unwind;

/// The payload cap keeps encoding fast across all symbol families.
const MAX_PAYLOAD: usize = 512;

fuzz_target!(|data: &[u8]| {
    // Fail outside the catch so libFuzzer records the crashing input.
    catch_unwind(|| check(data)).expect("QR symbol decode panicked");
});

fn ec_level(value: u8) -> EcLevel {
    match value % 4 {
        0 => EcLevel::L,
        1 => EcLevel::M,
        2 => EcLevel::Q,
        _ => EcLevel::H,
    }
}

fn eci_for(data: &[u8]) -> Option<u32> {
    (data[3] & 0x20 != 0).then(|| u32::from(data[2]) << 8 | u32::from(data[1]))
}

fn fnc1_for(data: &[u8]) -> Option<Fnc1> {
    if data[3] & 0x10 == 0 {
        return None;
    }
    if data[2] & 0x01 == 0 {
        Some(Fnc1::FirstPosition)
    } else if data[3] & 0x04 == 0 {
        Some(Fnc1::SecondPosition(ApplicationIndicator::Digits(
            data[2] % 100,
        )))
    } else {
        let letter = b'a' + (data[2] % 26);
        Some(Fnc1::SecondPosition(ApplicationIndicator::Letter(
            char::from(letter),
        )))
    }
}

fn check(data: &[u8]) {
    if data.len() < 4 {
        return;
    }
    let family = data[0] % 3;
    let ec = ec_level(data[1]);
    let payload_end = data.len().min(4 + MAX_PAYLOAD);
    let payload = String::from_utf8_lossy(&data[4..payload_end]);
    match family {
        0 => check_qr(payload.as_ref(), data, ec),
        1 => check_micro(payload.as_ref(), data, ec),
        _ => check_rmqr(payload.as_ref(), data, ec),
    }
}

fn check_qr(payload: &str, data: &[u8], ec_level: EcLevel) {
    let version = if data[2] & 0x80 == 0 {
        Some(1 + (data[2] % 40))
    } else {
        None
    };
    let mask = if data[3] & 0x40 == 0 {
        Some(data[3] & 7)
    } else {
        None
    };
    let options = EncodeOptions {
        ec_level,
        version,
        mask,
        eci: eci_for(data),
        fnc1: fnc1_for(data),
    };
    if data[3] & 0x08 != 0 {
        let symbols = 1 + data[2] % 16;
        if let Ok(matrices) = encode_structured(payload, symbols, &options) {
            for matrix in matrices {
                check_matrix(&matrix, data);
            }
        }
    } else if let Ok(matrix) = encode_with(payload, &options) {
        check_matrix(&matrix, data);
    }
}

fn check_micro(payload: &str, data: &[u8], ec: EcLevel) {
    let version = if data[2] & 0x80 == 0 {
        Some(1 + (data[2] & 3) % 4)
    } else {
        None
    };
    let mask = if data[3] & 0x40 == 0 {
        Some(data[3] & 3)
    } else {
        None
    };
    let ec_level = if data[1] & 0x80 == 0 {
        Some(ec)
    } else {
        None
    };
    let options = MicroOptions {
        ec_level,
        version,
        mask,
    };
    if let Ok(matrix) = encode_micro_with(payload, &options) {
        check_matrix(&matrix, data);
    }
}

fn check_rmqr(payload: &str, data: &[u8], ec: EcLevel) {
    let sizes: Vec<RmqrSize> = RmqrSize::all().collect();
    let size = if data[2] & 0x80 == 0 {
        Some(sizes[usize::from(data[2] & 0x7F) % sizes.len()])
    } else {
        None
    };
    // rMQR carries only levels M and H.
    let ec_level = if ec == EcLevel::H { EcLevel::H } else { EcLevel::M };
    let options = RmqrOptions {
        ec_level,
        size,
        eci: eci_for(data),
        fnc1: fnc1_for(data),
    };
    if let Ok(matrix) = encode_rmqr_with(payload, &options) {
        check_matrix(&matrix, data);
    }
}

fn check_matrix(matrix: &QrMatrix, data: &[u8]) {
    let cells = matrix.width() * matrix.height();

    // The encoder's output decodes back.
    match decode(matrix) {
        Ok(decoded) => common::check_decoded(&decoded, cells),
        Err(error) => panic!(
            "an encoded {:?} symbol (version {}, mask {}) failed to decode: {error:?}",
            matrix.kind(),
            matrix.version(),
            matrix.mask()
        ),
    }

    // Flip a handful of modules and decode the damaged matrix again.
    let flips = usize::from(data[3] % 9);
    let mut modules = matrix.modules().to_vec();
    for step in 0..flips {
        let at = 4 + step * 2;
        let row = usize::from(data.get(at).copied().unwrap_or(0)) % matrix.height();
        let col = usize::from(data.get(at + 1).copied().unwrap_or(0)) % matrix.width();
        let index = row * matrix.width() + col;
        modules[index] = !modules[index];
    }
    let Ok(damaged) = Matrix::new(matrix.width(), matrix.height(), modules, matrix.quiet_zone())
    else {
        return;
    };
    let Ok(damaged) = QrMatrix::from_matrix(&damaged) else {
        return;
    };
    if let Ok(decoded) = decode(&damaged) {
        common::check_decoded(&decoded, cells);
    }
}
