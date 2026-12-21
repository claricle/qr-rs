//! Micro QR Code (M1–M4) encoding (ISO/IEC 18004:2024, QR Code symbols).
//!
//! Micro QR trades capacity for size: one finder pattern, four mask patterns,
//! no alignment patterns or version information. M1 carries no
//! error-correction level (detection only); M2–M4 carry L/M (M4 also Q).

use crate::bits::BitBuffer;
use crate::ec::EcLevel;
use crate::error::Error;
use crate::mask;
use crate::matrix::{QrMatrix, SymbolKind};
use crate::reed_solomon;
use crate::segment::{Mode, Segment};

/// Options for Micro QR Code encoding.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MicroOptions {
    /// Error-correction level. `None` selects the version default: none for
    /// M1 (detection only) and L for M2–M4.
    pub ec_level: Option<EcLevel>,
    /// Fixed version 1–4 (M1–M4); `None` selects the smallest version that fits.
    pub version: Option<u8>,
    /// Fixed mask 0–3; `None` selects the highest-scoring mask.
    pub mask: Option<u8>,
}

/// Encodes `data` as a Micro QR Code with the default options.
pub fn encode_micro(data: &str) -> Result<QrMatrix, Error> {
    encode_micro_with(data, &MicroOptions::default())
}

/// Encodes `data` as a Micro QR Code with the given options.
pub fn encode_micro_with(data: &str, options: &MicroOptions) -> Result<QrMatrix, Error> {
    encode_micro_segments(&[Segment::auto(data)], options)
}

/// Encodes a sequence of segments as one Micro QR Code symbol.
///
/// Each segment's mode must be available in the selected version: Numeric in
/// M1–M4, Alphanumeric in M2–M4, Byte in M3–M4, and Kanji in M3–M4.
pub fn encode_micro_segments(
    segments: &[Segment],
    options: &MicroOptions,
) -> Result<QrMatrix, Error> {
    if let Some(mask) = options.mask {
        if mask > 3 {
            return Err(Error::InvalidMask(mask));
        }
    }
    if let Some(version) = options.version {
        if !(1..=4).contains(&version) {
            return Err(Error::InvalidVersion(version));
        }
    }
    for segment in segments {
        segment.validate()?;
        if segment.mode() == Mode::Hanzi {
            return Err(Error::InvalidOption(
                "Hanzi mode is not available in Micro QR".to_string(),
            ));
        }
    }

    let candidates: Vec<u8> = match options.version {
        Some(version) => vec![version],
        None => (1..=4).collect(),
    };
    let mut chosen = None;
    for version in candidates {
        let Some(ec) = candidate_ec(version, options.ec_level) else {
            if options.version.is_some() {
                return Err(Error::InvalidOption(format!(
                    "error-correction level {:?} is not available for Micro QR M{version}",
                    options.ec_level
                )));
            }
            continue;
        };
        let Some((num_total, num_data)) = micro_ec(version, ec) else {
            continue;
        };
        let capacity = micro_capacity_bits(version, ec);
        let mode_bits = if version > 1 {
            usize::from(micro_mode_bits(version))
        } else {
            0
        };
        let mut total_bits = 0usize;
        let mut fits_modes = true;
        for segment in segments {
            let Some(count_bits) = micro_char_count_bits(version, segment.mode()) else {
                fits_modes = false;
                break;
            };
            if segment.char_count() >= (1usize << count_bits) {
                fits_modes = false;
                break;
            }
            total_bits += mode_bits + usize::from(count_bits) + segment.data_bit_len();
        }
        if !fits_modes {
            if options.version.is_some() {
                return Err(Error::InvalidOption(format!(
                    "a segment mode is not available in Micro QR M{version}"
                )));
            }
            continue;
        }
        if total_bits <= capacity {
            chosen = Some((version, ec, num_total, num_data, capacity));
            break;
        }
    }
    let Some((version, ec, num_total, num_data, capacity)) = chosen else {
        return Err(Error::DataTooLong);
    };

    let mut bits = BitBuffer::new();
    for segment in segments {
        let mode = segment.mode();
        if version > 1 {
            let value = micro_mode_value(mode).ok_or_else(|| {
                Error::InvalidOption("mode is not available in Micro QR".to_string())
            })?;
            bits.push(value, micro_mode_bits(version));
        }
        let count_bits = micro_char_count_bits(version, mode)
            .ok_or_else(|| Error::InvalidOption("mode is not available in Micro QR".to_string()))?;
        bits.push(segment.char_count() as u32, count_bits);
        segment.write_data_bits(&mut bits);
    }
    let remaining = capacity - bits.len();
    bits.extend_zeroes(remaining.min(terminator_bits(version) as usize));

    let ec_count = num_total - num_data;
    let nibble_last = version == 1 || version == 3;
    let data_cw = if nibble_last {
        bits.extend_zeroes(capacity - bits.len());
        bits.to_bytes()
    } else {
        let pad = (8 - bits.len() % 8) % 8;
        bits.extend_zeroes(pad);
        let mut bytes = bits.to_bytes();
        let mut pad_byte = 0xECu8;
        while bytes.len() < num_data {
            bytes.push(pad_byte);
            pad_byte = if pad_byte == 0xEC { 0x11 } else { 0xEC };
        }
        bytes
    };
    let ec_bytes = reed_solomon::remainder(&data_cw, ec_count);

    let mut message = BitBuffer::new();
    if nibble_last {
        for &byte in &data_cw[..num_data - 1] {
            message.push(u32::from(byte), 8);
        }
        message.push(u32::from(data_cw[num_data - 1] >> 4), 4);
    } else {
        for &byte in &data_cw {
            message.push(u32::from(byte), 8);
        }
    }
    for &byte in &ec_bytes {
        message.push(u32::from(byte), 8);
    }

    let (mut modules, function) = micro_function_patterns(version);
    let size = 9 + 2 * usize::from(version);
    place_data_micro(&mut modules, &function, size, version, message.as_bits());

    let chosen_mask = match options.mask {
        Some(mask) => mask,
        None => {
            let mut best = 0u8;
            let mut best_score = 0u32;
            for candidate in 0..4u8 {
                let mut trial = modules.clone();
                apply_mask_micro(&mut trial, &function, size, candidate);
                let score = micro_score(&trial, size);
                if score > best_score {
                    best_score = score;
                    best = candidate;
                }
            }
            best
        }
    };
    apply_mask_micro(&mut modules, &function, size, chosen_mask);
    write_micro_format_info(
        &mut modules,
        size,
        micro_format_bits(version, ec, chosen_mask),
    );

    Ok(QrMatrix::new(
        SymbolKind::MicroQr,
        version,
        ec,
        chosen_mask,
        size,
        size,
        modules,
    ))
}

fn candidate_ec(version: u8, requested: Option<EcLevel>) -> Option<Option<EcLevel>> {
    match (version, requested) {
        (1, None) => Some(None),
        (1, Some(_)) => None,
        (_, Some(level)) => {
            if micro_ec(version, Some(level)).is_some() {
                Some(Some(level))
            } else {
                None
            }
        }
        (_, None) => Some(Some(EcLevel::L)),
    }
}

/// `(total codewords, data codewords)` of a Micro QR version and level.
pub(crate) fn micro_ec(version: u8, ec: Option<EcLevel>) -> Option<(usize, usize)> {
    match (version, ec) {
        (1, None) => Some((5, 3)),
        (2, Some(EcLevel::L)) => Some((10, 5)),
        (2, Some(EcLevel::M)) => Some((10, 4)),
        (3, Some(EcLevel::L)) => Some((17, 11)),
        (3, Some(EcLevel::M)) => Some((17, 9)),
        (4, Some(EcLevel::L)) => Some((24, 16)),
        (4, Some(EcLevel::M)) => Some((24, 14)),
        (4, Some(EcLevel::Q)) => Some((24, 10)),
        _ => None,
    }
}

/// Data capacity in bits (M1 and M3 end in a half-length codeword).
pub(crate) fn micro_capacity_bits(version: u8, ec: Option<EcLevel>) -> usize {
    let (_, num_data) = micro_ec(version, ec).expect("validated version and level");
    num_data * 8 - if version == 1 || version == 3 { 4 } else { 0 }
}

pub(crate) fn micro_mode_bits(version: u8) -> u8 {
    match version {
        1 => 0,
        2 => 1,
        3 => 2,
        _ => 3,
    }
}

pub(crate) fn micro_mode_value(mode: Mode) -> Option<u32> {
    match mode {
        Mode::Numeric => Some(0),
        Mode::Alphanumeric => Some(1),
        Mode::Byte => Some(2),
        Mode::Kanji => Some(3),
        Mode::Hanzi => None,
    }
}

pub(crate) fn micro_char_count_bits(version: u8, mode: Mode) -> Option<u8> {
    Some(match (version, mode) {
        (1, Mode::Numeric) => 3,
        (2, Mode::Numeric) => 4,
        (2, Mode::Alphanumeric) => 3,
        (3, Mode::Numeric) => 5,
        (3, Mode::Alphanumeric) => 4,
        (3, Mode::Byte) => 4,
        (3, Mode::Kanji) => 3,
        (4, Mode::Numeric) => 6,
        (4, Mode::Alphanumeric) => 5,
        (4, Mode::Byte) => 5,
        (4, Mode::Kanji) => 4,
        _ => return None,
    })
}

pub(crate) fn terminator_bits(version: u8) -> u8 {
    match version {
        1 => 3,
        2 => 5,
        3 => 7,
        _ => 9,
    }
}

/// The Micro QR function patterns and the function-module map: the top-left
/// finder pattern with its separator, the timing patterns and the reserved
/// format information area.
pub(crate) fn micro_function_patterns(version: u8) -> (Vec<bool>, Vec<bool>) {
    let size = 9 + 2 * usize::from(version);
    let mut modules = vec![false; size * size];
    let mut function = vec![false; size * size];

    for row in 0..8 {
        for col in 0..8 {
            let dark = row < 7
                && col < 7
                && (row == 0
                    || row == 6
                    || col == 0
                    || col == 6
                    || ((2..=4).contains(&row) && (2..=4).contains(&col)));
            modules[row * size + col] = dark;
            function[row * size + col] = true;
        }
    }
    // Timing patterns: row 0 and column 0 from index 8.
    for i in 8..size {
        let dark = i % 2 == 0;
        modules[i] = dark;
        function[i] = true;
        modules[i * size] = dark;
        function[i * size] = true;
    }
    // Format information area.
    for i in 1..=8 {
        function[i * size + 8] = true;
        function[8 * size + i] = true;
    }
    (modules, function)
}

pub(crate) fn data_positions_micro(
    function: &[bool],
    size: usize,
    version: u8,
) -> Vec<(usize, usize)> {
    // M1 and M3 start one column pair further in (the half codeword layout).
    let inc: isize = if version == 1 || version == 3 { 2 } else { 0 };
    let mut positions = Vec::new();
    let mut right = size as isize - 1;
    while right > 0 {
        for vertical in 0..size {
            for z in 0..2 {
                let col = (right - z) as usize;
                let upwards = ((right + inc) & 2) == 0;
                let row = if upwards {
                    size - 1 - vertical
                } else {
                    vertical
                };
                let cell = row * size + col;
                if !function[cell] {
                    positions.push((row, col));
                }
            }
        }
        right -= 2;
    }
    positions
}

fn place_data_micro(
    modules: &mut [bool],
    function: &[bool],
    size: usize,
    version: u8,
    bits: &[bool],
) {
    let positions = data_positions_micro(function, size, version);
    debug_assert_eq!(positions.len(), bits.len());
    for (&(row, col), &bit) in positions.iter().zip(bits) {
        modules[row * size + col] = bit;
    }
}

/// The QR Code mask pattern corresponding to each Micro QR mask (Table 10).
pub(crate) const MICRO_MASK_PATTERNS: [u8; 4] = [1, 4, 6, 7];

fn apply_mask_micro(modules: &mut [bool], function: &[bool], size: usize, mask: u8) {
    // The four Micro QR masks are QR masks 1, 4, 6 and 7 (Table 10).
    let qr_mask = MICRO_MASK_PATTERNS[usize::from(mask)];
    for row in 0..size {
        for col in 0..size {
            let cell = row * size + col;
            if !function[cell] && mask::condition(qr_mask, row, col) {
                modules[cell] = !modules[cell];
            }
        }
    }
}

/// The Micro QR mask evaluation: the highest score wins.
fn micro_score(modules: &[bool], size: usize) -> u32 {
    let mut column = 0u32;
    let mut row = 0u32;
    for i in 1..size {
        if modules[i * size + (size - 1)] {
            column += 1;
        }
        if modules[(size - 1) * size + i] {
            row += 1;
        }
    }
    if column <= row {
        column * 16 + row
    } else {
        row * 16 + column
    }
}

/// The version and error-correction level of a Micro QR symbol number
/// (Table 13).
pub(crate) fn micro_symbol_info(symbol_number: u8) -> Option<(u8, Option<EcLevel>)> {
    Some(match symbol_number {
        0 => (1, None),
        1 => (2, Some(EcLevel::L)),
        2 => (2, Some(EcLevel::M)),
        3 => (3, Some(EcLevel::L)),
        4 => (3, Some(EcLevel::M)),
        5 => (4, Some(EcLevel::L)),
        6 => (4, Some(EcLevel::M)),
        7 => (4, Some(EcLevel::Q)),
        _ => return None,
    })
}

/// The mode for a Micro QR mode-indicator value (Table 2).
pub(crate) fn micro_mode_from_value(value: u32) -> Option<Mode> {
    Some(match value {
        0 => Mode::Numeric,
        1 => Mode::Alphanumeric,
        2 => Mode::Byte,
        3 => Mode::Kanji,
        _ => return None,
    })
}

pub(crate) fn micro_symbol_number(version: u8, ec: Option<EcLevel>) -> u8 {
    match (version, ec) {
        (1, None) => 0,
        (2, Some(EcLevel::L)) => 1,
        (2, Some(EcLevel::M)) => 2,
        (3, Some(EcLevel::L)) => 3,
        (3, Some(EcLevel::M)) => 4,
        (4, Some(EcLevel::L)) => 5,
        (4, Some(EcLevel::M)) => 6,
        (4, Some(EcLevel::Q)) => 7,
        _ => unreachable!("validated against micro_ec"),
    }
}

/// The 15-bit Micro QR format information: BCH(15, 5) with generator 0x537,
/// masked with 0x4445.
pub(crate) fn micro_format_bits(version: u8, ec: Option<EcLevel>, mask: u8) -> u16 {
    let symbol_number = micro_symbol_number(version, ec);
    let data = u32::from((symbol_number << 2) | mask);
    let mut rem = data;
    for _ in 0..10 {
        rem = (rem << 1) ^ ((rem >> 9) * 0x537);
    }
    (((data << 10) | rem) ^ 0x4445) as u16
}

fn write_micro_format_info(modules: &mut [bool], size: usize, bits: u16) {
    for i in 0..8usize {
        let vbit = (bits >> i) & 1 == 1;
        let hbit = (bits >> (14 - i)) & 1 == 1;
        modules[(i + 1) * size + 8] = vbit;
        modules[8 * size + (i + 1)] = hbit;
    }
}
