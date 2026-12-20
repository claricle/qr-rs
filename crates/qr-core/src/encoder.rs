//! The QR Code encoder: segments → data codewords → interleaved message →
//! module matrix.

use crate::bits::BitBuffer;
use crate::ec::EcLevel;
use crate::error::Error;
use crate::header::{Fnc1, StructuredAppend};
use crate::mask;
use crate::matrix::{QrMatrix, SymbolKind};
use crate::reed_solomon;
use crate::segment::Segment;
use crate::tables::{ALIGNMENT_POSITIONS, EC_BLOCKS};

/// Options for QR Code encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodeOptions {
    /// Error-correction level (default: [`EcLevel::M`]).
    pub ec_level: EcLevel,
    /// Fixed symbol version 1–40 (default: the smallest version that fits).
    pub version: Option<u8>,
    /// Fixed data mask 0–7 (default: the lowest-penalty mask).
    pub mask: Option<u8>,
    /// Optional ECI assignment number to signal the character set.
    pub eci: Option<u32>,
    /// Optional FNC1 mode (first or second position), placed after any ECI
    /// header and before the first data segment.
    pub fnc1: Option<Fnc1>,
}

impl Default for EncodeOptions {
    fn default() -> Self {
        Self {
            ec_level: EcLevel::M,
            version: None,
            mask: None,
            eci: None,
            fnc1: None,
        }
    }
}

/// Encodes `data` as a QR Code with the default options: automatic mode
/// (numeric / alphanumeric / byte), error-correction level M, automatic
/// version and mask selection.
pub fn encode(data: &str) -> Result<QrMatrix, Error> {
    encode_with(data, &EncodeOptions::default())
}

/// Encodes `data` as a QR Code with the given options.
pub fn encode_with(data: &str, options: &EncodeOptions) -> Result<QrMatrix, Error> {
    encode_segments(&[Segment::auto(data)], options)
}

/// Encodes a sequence of segments as one QR Code symbol.
pub fn encode_segments(segments: &[Segment], options: &EncodeOptions) -> Result<QrMatrix, Error> {
    build(segments, options, None)
}

/// Encodes `data` as a Structured Append sequence of `symbols` QR Codes
/// (1–16), split evenly at character boundaries.
///
/// Each symbol carries the Structured Append header with its position, the
/// symbol count and the parity of the whole data.
pub fn encode_structured(
    data: &str,
    symbols: u8,
    options: &EncodeOptions,
) -> Result<Vec<QrMatrix>, Error> {
    if !(1..=16).contains(&symbols) {
        return Err(Error::InvalidStructuredAppendCount(symbols));
    }
    let chars: Vec<char> = data.chars().collect();
    let parity = data.as_bytes().iter().fold(0u8, |acc, &b| acc ^ b);
    let count = usize::from(symbols);
    let k = chars.len() / count;
    let m = chars.len() % count;
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let start = index * k + index.min(m);
        let end = (index + 1) * k + (index + 1).min(m);
        let chunk: String = chars[start..end].iter().collect();
        let sa = StructuredAppend {
            index: index as u8,
            total: symbols,
            parity,
        };
        out.push(build(&[Segment::auto(&chunk)], options, Some(sa))?);
    }
    Ok(out)
}

fn build(
    segments: &[Segment],
    options: &EncodeOptions,
    sa: Option<StructuredAppend>,
) -> Result<QrMatrix, Error> {
    if let Some(mask) = options.mask {
        if mask > 7 {
            return Err(Error::InvalidMask(mask));
        }
    }
    if let Some(version) = options.version {
        if !(1..=40).contains(&version) {
            return Err(Error::InvalidVersion(version));
        }
    }
    for segment in segments {
        segment.validate()?;
    }
    if let Some(value) = options.eci {
        eci_designator_bits(value)?;
    }
    let fnc1_bits = fnc1_header_bits(options.fnc1)?;

    let required_bits = |version: u8| -> usize {
        let mut bits = if sa.is_some() { 20 } else { 0 };
        if let Some(value) = options.eci {
            bits += 4 + usize::from(eci_designator_bits(value).expect("validated above"));
        }
        bits += fnc1_bits;
        bits + segments
            .iter()
            .map(|segment| segment.bit_len(version))
            .sum::<usize>()
    };

    let version = match options.version {
        Some(version) => {
            if required_bits(version) > data_bits(version, options.ec_level) {
                return Err(Error::DataTooLong);
            }
            version
        }
        None => (1..=40)
            .find(|&version| required_bits(version) <= data_bits(version, options.ec_level))
            .ok_or(Error::DataTooLong)?,
    };

    let data_codeword_count = data_codewords(version, options.ec_level);
    let capacity_bits = data_codeword_count * 8;

    // --- bit stream: header, segments, terminator, padding ---
    let mut bits = BitBuffer::new();
    if let Some(sa) = &sa {
        bits.push(0b0011, 4); // Structured Append mode indicator
        bits.push(u32::from(sa.index), 4);
        bits.push(u32::from(sa.total - 1), 4);
        bits.push(u32::from(sa.parity), 8);
    }
    if let Some(value) = options.eci {
        write_eci(&mut bits, value)?;
    }
    if let Some(fnc1) = options.fnc1 {
        bits.push(u32::from(fnc1.indicator(4)), 4);
        if let Some(indicator) = fnc1.application_indicator()? {
            bits.push(u32::from(indicator.to_byte()?), 8);
        }
    }
    for segment in segments {
        segment.write(&mut bits, version)?;
    }
    let remaining = capacity_bits - bits.len();
    bits.extend_zeroes(remaining.min(4)); // terminator
    let pad_bits = (8 - bits.len() % 8) % 8;
    bits.extend_zeroes(pad_bits);

    let mut data_cw = bits.to_bytes();
    let mut pad = 0xECu8;
    while data_cw.len() < data_codeword_count {
        data_cw.push(pad);
        pad = if pad == 0xEC { 0x11 } else { 0xEC };
    }

    // --- error-correction blocks ---
    let block_table = &EC_BLOCKS[usize::from(version - 1)][options.ec_level.index()];
    let mut data_blocks: Vec<Vec<u8>> = Vec::new();
    let mut ec_per_block = 0usize;
    let mut offset = 0usize;
    for block in block_table.iter() {
        ec_per_block = usize::from(block.ec());
        for _ in 0..block.count {
            let len = usize::from(block.data);
            data_blocks.push(data_cw[offset..offset + len].to_vec());
            offset += len;
        }
    }
    let ec_blocks: Vec<Vec<u8>> = data_blocks
        .iter()
        .map(|block| reed_solomon::remainder(block, ec_per_block))
        .collect();

    // --- interleave data codewords, then error-correction codewords ---
    let mut message = Vec::new();
    let longest = data_blocks.iter().map(Vec::len).max().unwrap_or(0);
    for i in 0..longest {
        for block in &data_blocks {
            if let Some(&byte) = block.get(i) {
                message.push(byte);
            }
        }
    }
    for i in 0..ec_per_block {
        for block in &ec_blocks {
            message.push(block[i]);
        }
    }

    // --- matrix ---
    let size = 17 + 4 * usize::from(version);
    let mut modules = vec![false; size * size];
    let mut function = vec![false; size * size];

    place_function_patterns(&mut modules, &mut function, size, version);

    // Data bit stream: message codewords + remainder bits (zeroes).
    let mut data_bits: Vec<bool> = Vec::with_capacity(message.len() * 8);
    for &byte in &message {
        for shift in (0..8).rev() {
            data_bits.push((byte >> shift) & 1 == 1);
        }
    }
    let free_modules = function.iter().filter(|&&is_function| !is_function).count();
    data_bits.resize(free_modules, false);

    place_data(&mut modules, &function, size, &data_bits);

    let chosen_mask = match options.mask {
        Some(mask) => mask,
        None => {
            let mut best = 0u8;
            let mut best_score = u32::MAX;
            for candidate in 0..8u8 {
                let mut trial = modules.clone();
                apply_mask(&mut trial, &function, size, candidate);
                // ISO/IEC 18004 §7.8.3 evaluates the masked symbol before
                // format and version information are inserted.
                let score = mask::penalty(&trial, size, size);
                if score < best_score {
                    best_score = score;
                    best = candidate;
                }
            }
            best
        }
    };
    apply_mask(&mut modules, &function, size, chosen_mask);
    write_format_info(
        &mut modules,
        size,
        format_info_bits(options.ec_level, chosen_mask),
    );
    write_version_info(&mut modules, size, version);

    Ok(QrMatrix::new(
        SymbolKind::Qr,
        version,
        Some(options.ec_level),
        chosen_mask,
        size,
        size,
        modules,
    ))
}

/// Data codewords available at `(version, level)`.
pub(crate) fn data_codewords(version: u8, level: EcLevel) -> usize {
    EC_BLOCKS[usize::from(version - 1)][level.index()]
        .iter()
        .map(|block| usize::from(block.count) * usize::from(block.data))
        .sum()
}

fn data_bits(version: u8, level: EcLevel) -> usize {
    data_codewords(version, level) * 8
}

/// The bit length of the ECI assignment-number designator (8, 16 or 24),
/// including its prefix bits (ISO/IEC 18004 Table 4).
pub(crate) fn eci_designator_bits(value: u32) -> Result<u8, Error> {
    if value < 128 {
        Ok(8)
    } else if value < 16_384 {
        Ok(16)
    } else if value < 1_000_000 {
        Ok(24)
    } else {
        Err(Error::InvalidEci(value))
    }
}

/// Writes the ECI assignment-number designator (without the mode indicator).
pub(crate) fn write_eci_designator(bits: &mut BitBuffer, value: u32) -> Result<(), Error> {
    if value < 128 {
        bits.push(value, 8);
    } else if value < 16_384 {
        bits.push(0b10, 2);
        bits.push(value, 14);
    } else if value < 1_000_000 {
        bits.push(0b110, 3);
        bits.push(value, 21);
    } else {
        return Err(Error::InvalidEci(value));
    }
    Ok(())
}

fn write_eci(bits: &mut BitBuffer, value: u32) -> Result<(), Error> {
    bits.push(0b0111, 4); // ECI mode indicator
    write_eci_designator(bits, value)
}

fn fnc1_header_bits(fnc1: Option<Fnc1>) -> Result<usize, Error> {
    match fnc1 {
        None => Ok(0),
        Some(Fnc1::FirstPosition) => Ok(4),
        Some(Fnc1::SecondPosition(indicator)) => {
            indicator.to_byte()?;
            Ok(4 + 8)
        }
    }
}

/// The 15-bit format information: BCH(15, 5) with generator 0x537,
/// masked with 0x5412.
pub(crate) fn format_info_bits(level: EcLevel, mask: u8) -> u16 {
    let data = u32::from((level.format_bits() << 3) | mask);
    let mut rem = data;
    for _ in 0..10 {
        rem = (rem << 1) ^ ((rem >> 9) * 0x537);
    }
    (((data << 10) | rem) ^ 0x5412) as u16
}

/// The 18-bit version information: BCH(18, 6) with generator 0x1F25.
pub(crate) fn version_info_bits(version: u8) -> u32 {
    let data = u32::from(version);
    let mut rem = data;
    for _ in 0..12 {
        rem = (rem << 1) ^ ((rem >> 11) * 0x1F25);
    }
    (data << 12) | rem
}

pub(crate) fn place_function_patterns(
    modules: &mut [bool],
    function: &mut [bool],
    size: usize,
    version: u8,
) {
    let set = |modules: &mut [bool], function: &mut [bool], row: usize, col: usize, dark: bool| {
        modules[row * size + col] = dark;
        function[row * size + col] = true;
    };

    // Finder patterns + separators (top-left, top-right, bottom-left).
    let corners = [
        (0isize, 0isize),
        (0, size as isize - 7),
        (size as isize - 7, 0),
    ];
    for (r0, c0) in corners {
        for dr in -1isize..=7 {
            for dc in -1isize..=7 {
                let row = r0 + dr;
                let col = c0 + dc;
                if row < 0 || col < 0 || row >= size as isize || col >= size as isize {
                    continue;
                }
                let dark = (0..7).contains(&dr)
                    && (0..7).contains(&dc)
                    && (dr == 0
                        || dr == 6
                        || dc == 0
                        || dc == 6
                        || ((2..=4).contains(&dr) && (2..=4).contains(&dc)));
                set(modules, function, row as usize, col as usize, dark);
            }
        }
    }

    // Timing patterns (row 6 and column 6).
    for i in 8..size - 8 {
        let dark = i % 2 == 0;
        set(modules, function, 6, i, dark);
        set(modules, function, i, 6, dark);
    }

    // Alignment patterns.
    if version >= 2 {
        let positions = ALIGNMENT_POSITIONS[usize::from(version)];
        let first = positions[0];
        let last = positions[positions.len() - 1];
        for &row_center in positions {
            for &col_center in positions {
                let corner = (row_center == first && (col_center == first || col_center == last))
                    || (row_center == last && col_center == first);
                if corner {
                    continue;
                }
                for dr in -2isize..=2 {
                    for dc in -2isize..=2 {
                        let dark = dr.abs() == 2 || dc.abs() == 2 || (dr == 0 && dc == 0);
                        let row = row_center as isize + dr;
                        let col = col_center as isize + dc;
                        set(modules, function, row as usize, col as usize, dark);
                    }
                }
            }
        }
    }

    // Reserve the format information areas and the dark module.
    for i in 0..9 {
        function[i * size + 8] = true;
        function[8 * size + i] = true;
    }
    for i in 0..8 {
        function[(size - 1 - i) * size + 8] = true;
        function[8 * size + (size - 1 - i)] = true;
    }
    // Reserve the fixed dark module; it is set dark after mask selection
    // (format, version and fixed bits are not present during evaluation).
    function[(size - 8) * size + 8] = true;

    // Reserve the version information areas (versions 7 and up). The bits
    // themselves are written after the data mask has been chosen.
    if version >= 7 {
        for i in 0..6 {
            for row in (size - 11)..=(size - 9) {
                function[row * size + i] = true;
            }
            for col in (size - 11)..=(size - 9) {
                function[i * size + col] = true;
            }
        }
    }
}

fn write_version_info(modules: &mut [bool], size: usize, version: u8) {
    if version < 7 {
        return;
    }
    let bits = version_info_bits(version);
    for i in 0..6 {
        let b1 = (bits >> (3 * i)) & 1 == 1;
        let b2 = (bits >> (3 * i + 1)) & 1 == 1;
        let b3 = (bits >> (3 * i + 2)) & 1 == 1;
        modules[(size - 11) * size + i] = b1;
        modules[(size - 10) * size + i] = b2;
        modules[(size - 9) * size + i] = b3;
        modules[i * size + (size - 11)] = b1;
        modules[i * size + (size - 10)] = b2;
        modules[i * size + (size - 9)] = b3;
    }
}

/// The coordinates of the data modules in placement order (ISO/IEC 18004
/// §7.7.3): two-module-wide columns from the right, zig-zagging up and down.
pub(crate) fn data_positions(function: &[bool], size: usize) -> Vec<(usize, usize)> {
    let mut positions = Vec::new();
    let mut right = size as isize - 1;
    while right > 0 {
        let mut column = right;
        if column <= 6 {
            column -= 1;
        }
        for vertical in 0..size {
            for z in 0..2 {
                let col = (column - z) as usize;
                let upwards = ((column & 2) == 0) ^ (col < 6);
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

fn place_data(modules: &mut [bool], function: &[bool], size: usize, bits: &[bool]) {
    let positions = data_positions(function, size);
    debug_assert_eq!(positions.len(), bits.len());
    for (&(row, col), &bit) in positions.iter().zip(bits) {
        modules[row * size + col] = bit;
    }
}

fn apply_mask(modules: &mut [bool], function: &[bool], size: usize, mask: u8) {
    for row in 0..size {
        for col in 0..size {
            let cell = row * size + col;
            if !function[cell] && mask::condition(mask, row, col) {
                modules[cell] = !modules[cell];
            }
        }
    }
}

fn write_format_info(modules: &mut [bool], size: usize, bits: u16) {
    let bit = |i: u8| (bits >> i) & 1 == 1;
    for i in 0..8u8 {
        let vbit = bit(i);
        let hbit = bit(14 - i);
        // Upper-left vertical column (column 8) skips the timing row.
        let vrow = if i >= 6 {
            usize::from(i) + 1
        } else {
            usize::from(i)
        };
        modules[vrow * size + 8] = vbit;
        // Upper-left horizontal row (row 8) skips the timing column.
        let hcol = if i >= 6 {
            usize::from(i) + 1
        } else {
            usize::from(i)
        };
        modules[8 * size + hcol] = hbit;
        // Upper-right horizontal (row 8, from the right edge).
        modules[8 * size + (size - 1 - usize::from(i))] = vbit;
        // Bottom-left vertical (column 8, from the bottom edge): the last
        // slot is the fixed dark module, which is not part of the format.
        if i < 7 {
            modules[(size - 1 - usize::from(i)) * size + 8] = hbit;
        }
    }
    modules[(size - 8) * size + 8] = true;
}
