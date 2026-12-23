#![no_main]

//! Structure-aware fuzzing of the segment bitstream across all three symbol
//! families.
//!
//! The input drives a recipe of segments — Numeric, Alphanumeric, Byte,
//! Kanji and Hanzi modes, with varying character counts — together with the
//! encoder options (family, error-correction level, version/size, mask, ECI,
//! FNC1). Each recipe is validated, encoded into a symbol with the public
//! `encode_segments` / `encode_micro_segments` / `encode_rmqr_segments` API,
//! and decoded back with `decode`. This covers the mode indicator and
//! character count encodings, the 10/11/13-bit data group encodings, ECI
//! designators, FNC1 headers and the QR / Micro QR / rMQR payload parsers.
//!
//! Typed encoder errors (`Error`) and typed decoder errors (`DecodeError`)
//! are accepted outcomes. An encoded symbol that the decoder refuses is a bug
//! of the encoder/decoder pair, and a panic is a bug recorded by libFuzzer.

#[path = "../common.rs"]
mod common;

use eikomatrix_qr::segment::ALPHANUMERIC_CHARS;
use eikomatrix_qr::{
    decode, encode_micro_segments, encode_rmqr_segments, encode_segments, ApplicationIndicator,
    EcLevel, EncodeOptions, Fnc1, MicroOptions, QrMatrix, RmqrOptions, RmqrSize, Segment,
};
use libfuzzer_sys::fuzz_target;
use std::panic::catch_unwind;

/// The most segments one recipe builds.
const MAX_SEGMENTS: usize = 8;

fuzz_target!(|data: &[u8]| {
    // Fail outside the catch so libFuzzer records the crashing input.
    catch_unwind(|| check(data)).expect("QR segment bitstream panicked");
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

/// A Shift JIS double-byte pair inside the Kanji mode ranges.
fn kanji_pair(first: u8, second: u8) -> [u8; 2] {
    let code = if first & 1 == 0 {
        0x8140u16 + u16::from(second) % (0x9FFC - 0x8140 + 1)
    } else {
        0xE040u16 + (u16::from(first) << 8 | u16::from(second)) % (0xEBBF - 0xE040 + 1)
    };
    code.to_be_bytes()
}

/// A GB 2312 double-byte pair inside the Hanzi mode ranges.
fn hanzi_pair(first: u8, second: u8) -> [u8; 2] {
    let code = if first & 1 == 0 {
        0xA1A1u16 + u16::from(second) % (0xAAFE - 0xA1A1 + 1)
    } else {
        0xB0A1u16 + (u16::from(first) << 8 | u16::from(second)) % (0xFAFE - 0xB0A1 + 1)
    };
    code.to_be_bytes()
}

fn build_segments(recipe: &[u8]) -> Vec<Segment> {
    let mut segments = Vec::new();
    let mut cursor = 0usize;
    while cursor < recipe.len() && segments.len() < MAX_SEGMENTS {
        let control = recipe[cursor];
        cursor += 1;
        let mode = control % 5;
        let units = usize::from((control >> 4) % 9);
        let mut content: Vec<u8> = Vec::new();
        for _ in 0..units {
            let first = recipe.get(cursor).copied().unwrap_or(0);
            cursor += 1;
            match mode {
                0 => content.push(b'0' + first % 10),
                1 => content.push(ALPHANUMERIC_CHARS[usize::from(first) % ALPHANUMERIC_CHARS.len()]),
                2 => content.push(first),
                3 => {
                    let second = recipe.get(cursor).copied().unwrap_or(0);
                    cursor += 1;
                    content.extend_from_slice(&kanji_pair(first, second));
                }
                _ => {
                    let second = recipe.get(cursor).copied().unwrap_or(0);
                    cursor += 1;
                    content.extend_from_slice(&hanzi_pair(first, second));
                }
            }
        }
        let segment = match mode {
            0 => Segment::Numeric(String::from_utf8(content).expect("digits are ASCII")),
            1 => Segment::Alphanumeric(String::from_utf8(content).expect("alphabet is ASCII")),
            2 => Segment::Byte(content),
            3 => Segment::Kanji(content),
            _ => Segment::Hanzi(content),
        };
        // Validate and measure every segment; a rejected recipe is fine.
        let _ = segment.validate();
        let _ = segment.char_count();
        let _ = segment.mode();
        segments.push(segment);
    }
    segments
}

fn check(data: &[u8]) {
    if data.len() < 4 {
        return;
    }
    let recipe = &data[4..];
    // Exercise the automatic mode chooser and the segment accessors.
    let sample = String::from_utf8_lossy(recipe);
    let auto = Segment::auto(&sample);
    let _ = auto.validate();
    let _ = auto.char_count();
    let _ = auto.mode();

    let segments = build_segments(recipe);
    let family = data[0] % 3;
    let ec = ec_level(data[1]);
    let matrix = match family {
        0 => {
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
            encode_segments(
                &segments,
                &EncodeOptions {
                    ec_level: ec,
                    version,
                    mask,
                    eci: eci_for(data),
                    fnc1: fnc1_for(data),
                },
            )
        }
        1 => {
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
            encode_micro_segments(
                &segments,
                &MicroOptions {
                    ec_level,
                    version,
                    mask,
                },
            )
        }
        _ => {
            let sizes: Vec<RmqrSize> = RmqrSize::all().collect();
            let size = if data[2] & 0x80 == 0 {
                Some(sizes[usize::from(data[2] & 0x7F) % sizes.len()])
            } else {
                None
            };
            // rMQR carries only levels M and H.
            let ec_level = if ec == EcLevel::H { EcLevel::H } else { EcLevel::M };
            encode_rmqr_segments(
                &segments,
                &RmqrOptions {
                    ec_level,
                    size,
                    eci: eci_for(data),
                    fnc1: fnc1_for(data),
                },
            )
        }
    };
    let Ok(matrix) = matrix else {
        // A typed encoder error is an accepted outcome.
        return;
    };
    check_matrix(&matrix);
}

fn check_matrix(matrix: &QrMatrix) {
    let cells = matrix.width() * matrix.height();
    match decode(matrix) {
        Ok(decoded) => common::check_decoded(&decoded, cells),
        Err(error) => panic!(
            "an encoded {:?} segment symbol (version {}, mask {}) failed to decode: {error:?}",
            matrix.kind(),
            matrix.version(),
            matrix.mask()
        ),
    }
}
