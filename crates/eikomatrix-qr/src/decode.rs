//! Model-level decoder: [`QrMatrix`] → decoded payload.
//!
//! The decoder reads the format and version information from the module grid,
//! reverses the data mask, extracts and de-interleaves the codewords,
//! corrects errors with Reed–Solomon decoding, and parses the segment bit
//! stream. QR Code, Micro QR Code and rMQR symbols are supported.

use std::fmt;

use crate::ec::EcLevel;
use crate::encoder::{
    data_positions, format_info_bits, place_function_patterns as qr_function_patterns,
    version_info_bits,
};
use crate::header::{ApplicationIndicator, Fnc1, StructuredAppend};
use crate::mask;
use crate::matrix::{QrMatrix, SymbolKind};
use crate::micro::{
    data_positions_micro, micro_capacity_bits, micro_char_count_bits, micro_ec, micro_format_bits,
    micro_function_patterns, micro_mode_bits, micro_mode_from_value, micro_symbol_info,
    terminator_bits, MICRO_MASK_PATTERNS,
};
use crate::reed_solomon;
use crate::rmqr::{data_path, format_bits as rmqr_format_bits, place_function_patterns};
use crate::rmqr_tables::{RmqrSpec, RMQR_SPECS};
use crate::segment::{Mode, ALPHANUMERIC_CHARS};
use crate::tables::EC_BLOCKS;

/// An error returned while decoding a [`QrMatrix`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    /// The matrix dimensions or module grid do not describe a valid symbol.
    InvalidMatrix,
    /// The format information could not be decoded.
    FormatInfo,
    /// The version information could not be decoded.
    VersionInfo,
    /// Reed–Solomon error correction failed.
    ErrorCorrection,
    /// The data bit stream is malformed.
    InvalidBitstream(String),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::InvalidMatrix => write!(f, "invalid symbol matrix"),
            DecodeError::FormatInfo => write!(f, "unreadable format information"),
            DecodeError::VersionInfo => write!(f, "unreadable version information"),
            DecodeError::ErrorCorrection => write!(f, "error correction failed"),
            DecodeError::InvalidBitstream(message) => {
                write!(f, "invalid bit stream: {message}")
            }
        }
    }
}

impl std::error::Error for DecodeError {}

/// One decoded segment, mirroring [`crate::Segment`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodedSegment {
    Numeric(String),
    Alphanumeric(String),
    Byte(Vec<u8>),
    /// Shift JIS double-byte pairs.
    Kanji(Vec<u8>),
    /// GB 2312 double-byte pairs.
    Hanzi(Vec<u8>),
}

impl DecodedSegment {
    /// The segment's mode.
    #[must_use]
    pub fn mode(&self) -> Mode {
        match self {
            DecodedSegment::Numeric(_) => Mode::Numeric,
            DecodedSegment::Alphanumeric(_) => Mode::Alphanumeric,
            DecodedSegment::Byte(_) => Mode::Byte,
            DecodedSegment::Kanji(_) => Mode::Kanji,
            DecodedSegment::Hanzi(_) => Mode::Hanzi,
        }
    }
}

/// The decoded payload of a symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    /// The transmitted text: numeric and alphanumeric characters, byte
    /// segments interpreted as UTF-8 where possible (falling back to
    /// ISO/IEC 8859-1), and once per symbol the FNC1 second position
    /// application indicator as the leading one or two characters. In
    /// Alphanumeric mode with FNC1 in effect a `%` is transmitted as GS
    /// (0x1D) and `%%` as a literal `%`.
    ///
    /// Kanji and Hanzi segments are exposed as raw byte pairs in
    /// [`Decoded::segments`]; their contribution to `text` is a lossy UTF-8
    /// rendering.
    pub text: String,
    /// The decoded data segments in stream order.
    pub segments: Vec<DecodedSegment>,
    /// The last ECI assignment number encountered, if any.
    pub eci: Option<u32>,
    /// The FNC1 mode, if present.
    pub fnc1: Option<Fnc1>,
    /// The Structured Append header, if present (QR Code only).
    pub structured_append: Option<StructuredAppend>,
}

/// Decodes a [`QrMatrix`] back to its payload.
pub fn decode(matrix: &QrMatrix) -> Result<Decoded, DecodeError> {
    match matrix.kind() {
        SymbolKind::Qr => decode_qr(matrix),
        SymbolKind::MicroQr => decode_micro(matrix),
        SymbolKind::Rmqr => decode_rmqr(matrix),
    }
}

struct BitReader<'a> {
    bits: &'a [bool],
    pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(bits: &'a [bool]) -> Self {
        Self { bits, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.bits.len() - self.pos
    }

    fn read(&mut self, width: u8) -> Option<u32> {
        let width = usize::from(width);
        if self.remaining() < width {
            return None;
        }
        let mut value = 0u32;
        for &bit in &self.bits[self.pos..self.pos + width] {
            value = (value << 1) | u32::from(bit);
        }
        self.pos += width;
        Some(value)
    }

    fn peek_all_zero(&self, count: usize) -> bool {
        let count = count.min(self.remaining());
        !self.bits[self.pos..self.pos + count].iter().any(|&bit| bit)
    }

    fn all_remaining_zero(&self) -> bool {
        self.peek_all_zero(self.remaining())
    }
}

fn invalid(message: impl Into<String>) -> DecodeError {
    DecodeError::InvalidBitstream(message.into())
}

fn bytes_to_bits(bytes: &[u8]) -> Vec<bool> {
    let mut bits = Vec::with_capacity(bytes.len() * 8);
    for &byte in bytes {
        for shift in (0..8).rev() {
            bits.push((byte >> shift) & 1 == 1);
        }
    }
    bits
}

fn bits_to_bytes(bits: &[bool]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bits.len().div_ceil(8));
    for chunk in bits.chunks(8) {
        let mut byte = 0u8;
        for (i, &bit) in chunk.iter().enumerate() {
            if bit {
                byte |= 0x80 >> i;
            }
        }
        out.push(byte);
    }
    out
}

fn bits_value(bits: &[bool]) -> u32 {
    let mut value = 0u32;
    for &bit in bits {
        value = (value << 1) | u32::from(bit);
    }
    value
}

fn read_numeric(reader: &mut BitReader, mut count: usize) -> Result<String, DecodeError> {
    let mut out = String::new();
    while count >= 3 {
        let value = reader
            .read(10)
            .ok_or_else(|| invalid("truncated numeric segment"))?;
        if value > 999 {
            return Err(invalid("numeric group out of range"));
        }
        out.push_str(&format!("{value:03}"));
        count -= 3;
    }
    if count == 2 {
        let value = reader
            .read(7)
            .ok_or_else(|| invalid("truncated numeric segment"))?;
        if value > 99 {
            return Err(invalid("numeric group out of range"));
        }
        out.push_str(&format!("{value:02}"));
    } else if count == 1 {
        let value = reader
            .read(4)
            .ok_or_else(|| invalid("truncated numeric segment"))?;
        if value > 9 {
            return Err(invalid("numeric digit out of range"));
        }
        out.push(char::from(b'0' + value as u8));
    }
    Ok(out)
}

fn read_alphanumeric(reader: &mut BitReader, mut count: usize) -> Result<String, DecodeError> {
    let mut out = String::new();
    while count >= 2 {
        let value = reader
            .read(11)
            .ok_or_else(|| invalid("truncated alphanumeric segment"))?;
        if value >= 45 * 45 {
            return Err(invalid("alphanumeric pair out of range"));
        }
        out.push(char::from(ALPHANUMERIC_CHARS[(value / 45) as usize]));
        out.push(char::from(ALPHANUMERIC_CHARS[(value % 45) as usize]));
        count -= 2;
    }
    if count == 1 {
        let value = reader
            .read(6)
            .ok_or_else(|| invalid("truncated alphanumeric segment"))?;
        if value >= 45 {
            return Err(invalid("alphanumeric character out of range"));
        }
        out.push(char::from(ALPHANUMERIC_CHARS[value as usize]));
    }
    Ok(out)
}

fn read_byte_segment(reader: &mut BitReader, count: usize) -> Result<Vec<u8>, DecodeError> {
    let mut bytes = Vec::new();
    for _ in 0..count {
        let value = reader
            .read(8)
            .ok_or_else(|| invalid("truncated byte segment"))?;
        bytes.push(value as u8);
    }
    Ok(bytes)
}

fn read_kanji(reader: &mut BitReader, count: usize) -> Result<Vec<u8>, DecodeError> {
    let mut bytes = Vec::new();
    for _ in 0..count {
        let value = reader
            .read(13)
            .ok_or_else(|| invalid("truncated Kanji segment"))?;
        let high = value / 0xC0;
        let low = value % 0xC0;
        let difference = (high << 8) | low;
        let code = if high < 0x1F {
            difference + 0x8140
        } else {
            difference + 0xC140
        };
        if !matches!(code, 0x8140..=0x9FFC | 0xE040..=0xEBBF) {
            return Err(invalid("Kanji codeword out of range"));
        }
        bytes.push((code >> 8) as u8);
        bytes.push((code & 0xFF) as u8);
    }
    Ok(bytes)
}

fn read_hanzi(reader: &mut BitReader, count: usize) -> Result<Vec<u8>, DecodeError> {
    let mut bytes = Vec::new();
    for _ in 0..count {
        let value = reader
            .read(13)
            .ok_or_else(|| invalid("truncated Hanzi segment"))?;
        let high = value / 0x60;
        let low = value % 0x60;
        let difference = (high << 8) | low;
        let code = if difference < 0x0A00 {
            difference + 0xA1A1
        } else {
            difference + 0xA6A1
        };
        if !matches!(code, 0xA1A1..=0xAAFE | 0xB0A1..=0xFAFE) {
            return Err(invalid("Hanzi codeword out of range"));
        }
        bytes.push((code >> 8) as u8);
        bytes.push((code & 0xFF) as u8);
    }
    Ok(bytes)
}

fn read_eci_value(reader: &mut BitReader) -> Result<u32, DecodeError> {
    let mut ones = 0u8;
    loop {
        let bit = reader
            .read(1)
            .ok_or_else(|| invalid("truncated ECI designator"))?;
        if bit == 0 {
            break;
        }
        ones += 1;
        if ones > 2 {
            return Err(invalid("invalid ECI designator prefix"));
        }
    }
    let value_bits = 7 * (ones + 1);
    let value = reader
        .read(value_bits)
        .ok_or_else(|| invalid("truncated ECI designator"))?;
    if ones == 2 && value > 999_999 {
        return Err(invalid("ECI assignment number out of range"));
    }
    Ok(value)
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| char::from(byte)).collect()
}

fn decode_byte_text(bytes: &[u8], eci: Option<u32>) -> String {
    match eci {
        Some(3) => latin1(bytes),
        Some(26) => String::from_utf8_lossy(bytes).into_owned(),
        _ => match std::str::from_utf8(bytes) {
            Ok(text) => text.to_string(),
            Err(_) => latin1(bytes),
        },
    }
}

/// Applies the FNC1 alphanumeric convention: a single `%` is the GS
/// separator (0x1D) and `%%` is a literal `%`.
fn apply_fnc1_alphanumeric(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'%' {
                out.push('%');
                i += 2;
            } else {
                out.push('\u{001D}');
                i += 1;
            }
        } else {
            out.push(char::from(bytes[i]));
            i += 1;
        }
    }
    out
}

fn correct_blocks(interleaved: &[u8], layout: &[(usize, usize)]) -> Result<Vec<u8>, DecodeError> {
    let expected: usize = layout.iter().map(|&(data, ec)| data + ec).sum();
    if interleaved.len() != expected {
        return Err(DecodeError::InvalidMatrix);
    }
    let mut data_parts: Vec<Vec<u8>> = layout.iter().map(|&(data, _)| vec![0u8; data]).collect();
    let mut ec_parts: Vec<Vec<u8>> = layout.iter().map(|&(_, ec)| vec![0u8; ec]).collect();

    let mut index = 0usize;
    let max_data = layout.iter().map(|&(data, _)| data).max().unwrap_or(0);
    for i in 0..max_data {
        for (&(data, _), part) in layout.iter().zip(data_parts.iter_mut()) {
            if i < data {
                part[i] = interleaved[index];
                index += 1;
            }
        }
    }
    let max_ec = layout.iter().map(|&(_, ec)| ec).max().unwrap_or(0);
    for i in 0..max_ec {
        for (&(_, ec), part) in layout.iter().zip(ec_parts.iter_mut()) {
            if i < ec {
                part[i] = interleaved[index];
                index += 1;
            }
        }
    }
    debug_assert_eq!(index, interleaved.len());

    let mut data_cw = Vec::new();
    for (data, ec) in data_parts.iter().zip(&ec_parts) {
        let mut block = Vec::with_capacity(data.len() + ec.len());
        block.extend_from_slice(data);
        block.extend_from_slice(ec);
        if !ec.is_empty() {
            reed_solomon::correct(&mut block, ec.len()).ok_or(DecodeError::ErrorCorrection)?;
        }
        data_cw.extend_from_slice(&block[..data.len()]);
    }
    Ok(data_cw)
}

// --- QR Code -----------------------------------------------------------------

pub(crate) fn read_qr_format_info(modules: &[bool], size: usize) -> Option<(EcLevel, u8)> {
    let mut copy1 = 0u16;
    for i in 0..8usize {
        let row = if i >= 6 { i + 1 } else { i };
        if modules[row * size + 8] {
            copy1 |= 1 << i;
        }
        let col = if i >= 6 { i + 1 } else { i };
        if modules[8 * size + col] {
            copy1 |= 1 << (14 - i);
        }
    }
    let mut copy2 = 0u16;
    for i in 0..8usize {
        if modules[8 * size + (size - 1 - i)] {
            copy2 |= 1 << i;
        }
        if i < 7 && modules[(size - 1 - i) * size + 8] {
            copy2 |= 1 << (14 - i);
        }
    }

    let lookup = |bits: u16| -> Option<(EcLevel, u8)> {
        let mut best: Option<(u32, EcLevel, u8)> = None;
        for level in EcLevel::ALL {
            for mask in 0..8u8 {
                let candidate = format_info_bits(level, mask);
                let distance = (bits ^ candidate).count_ones();
                if best.is_none_or(|(d, _, _)| distance < d) {
                    best = Some((distance, level, mask));
                }
            }
        }
        let (distance, level, mask) = best?;
        (distance <= 3).then_some((level, mask))
    };
    lookup(copy1).or_else(|| lookup(copy2))
}

pub(crate) fn read_qr_version_info(modules: &[bool], size: usize) -> Option<u8> {
    let mut lower_left = 0u32;
    let mut upper_right = 0u32;
    for i in 0..6usize {
        for (offset, row) in [size - 11, size - 10, size - 9].into_iter().enumerate() {
            if modules[row * size + i] {
                lower_left |= 1 << (3 * i + offset);
            }
            if modules[i * size + row] {
                upper_right |= 1 << (3 * i + offset);
            }
        }
    }
    let lookup = |bits: u32| -> Option<u8> {
        let mut best: Option<(u32, u8)> = None;
        for version in 7..=40u8 {
            let candidate = version_info_bits(version);
            let distance = (bits ^ candidate).count_ones();
            if best.is_none_or(|(d, _)| distance < d) {
                best = Some((distance, version));
            }
        }
        let (distance, version) = best?;
        (distance <= 3).then_some(version)
    };
    lookup(lower_left).or_else(|| lookup(upper_right))
}

fn decode_qr(matrix: &QrMatrix) -> Result<Decoded, DecodeError> {
    let width = matrix.width();
    if matrix.height() != width || !(21..=177).contains(&width) || (width - 17) % 4 != 0 {
        return Err(DecodeError::InvalidMatrix);
    }
    let size = width;
    let version = ((size - 17) / 4) as u8;
    let modules = matrix.modules();
    if version >= 7 {
        let stored = read_qr_version_info(modules, size).ok_or(DecodeError::VersionInfo)?;
        if stored != version {
            return Err(DecodeError::VersionInfo);
        }
    }
    let (ec_level, mask_pattern) =
        read_qr_format_info(modules, size).ok_or(DecodeError::FormatInfo)?;

    let mut dummy = vec![false; size * size];
    let mut function = vec![false; size * size];
    qr_function_patterns(&mut dummy, &mut function, size, version);
    let positions = data_positions(&function, size);

    let group = EC_BLOCKS[usize::from(version - 1)][ec_level.index()];
    let mut layout = Vec::new();
    for block in group {
        for _ in 0..block.count {
            layout.push((usize::from(block.data), usize::from(block.ec())));
        }
    }
    let total_codewords: usize = layout.iter().map(|&(data, ec)| data + ec).sum();
    let needed_bits = total_codewords * 8;
    if positions.len() < needed_bits {
        return Err(DecodeError::InvalidMatrix);
    }

    let mut interleaved = Vec::with_capacity(total_codewords);
    let mut byte = 0u8;
    let mut bit_count = 0usize;
    for &(row, col) in positions.iter().take(needed_bits) {
        let mut dark = modules[row * size + col];
        if mask::condition(mask_pattern, row, col) {
            dark = !dark;
        }
        byte = (byte << 1) | u8::from(dark);
        bit_count += 1;
        if bit_count == 8 {
            interleaved.push(byte);
            byte = 0;
            bit_count = 0;
        }
    }
    let data_cw = correct_blocks(&interleaved, &layout)?;
    parse_qr_payload(&data_cw, version)
}

fn parse_qr_payload(data_cw: &[u8], version: u8) -> Result<Decoded, DecodeError> {
    let bits = bytes_to_bits(data_cw);
    let mut reader = BitReader::new(&bits);
    let mut segments = Vec::new();
    let mut text = String::new();
    let mut eci = None;
    let mut fnc1 = None;
    let mut structured_append = None;
    let mut seen_data = false;

    loop {
        if reader.remaining() < 4 {
            if reader.all_remaining_zero() {
                break;
            }
            return Err(invalid("truncated mode indicator"));
        }
        let mode = reader.read(4).expect("checked remaining bits");
        match mode {
            0b0000 => break,
            0b0001 => {
                let count = reader
                    .read(Mode::Numeric.char_count_bits(version))
                    .ok_or_else(|| invalid("truncated numeric character count"))?
                    as usize;
                let segment = read_numeric(&mut reader, count)?;
                text.push_str(&segment);
                segments.push(DecodedSegment::Numeric(segment));
                seen_data = true;
            }
            0b0010 => {
                let count = reader
                    .read(Mode::Alphanumeric.char_count_bits(version))
                    .ok_or_else(|| invalid("truncated alphanumeric character count"))?
                    as usize;
                let raw = read_alphanumeric(&mut reader, count)?;
                let segment = if fnc1.is_some() {
                    apply_fnc1_alphanumeric(&raw)
                } else {
                    raw
                };
                text.push_str(&segment);
                segments.push(DecodedSegment::Alphanumeric(segment));
                seen_data = true;
            }
            0b0100 => {
                let count = reader
                    .read(Mode::Byte.char_count_bits(version))
                    .ok_or_else(|| invalid("truncated byte character count"))?
                    as usize;
                let bytes = read_byte_segment(&mut reader, count)?;
                text.push_str(&decode_byte_text(&bytes, eci));
                segments.push(DecodedSegment::Byte(bytes));
                seen_data = true;
            }
            0b0111 => {
                eci = Some(read_eci_value(&mut reader)?);
            }
            0b1000 => {
                let count = reader
                    .read(Mode::Kanji.char_count_bits(version))
                    .ok_or_else(|| invalid("truncated Kanji character count"))?
                    as usize;
                let bytes = read_kanji(&mut reader, count)?;
                text.push_str(&String::from_utf8_lossy(&bytes));
                segments.push(DecodedSegment::Kanji(bytes));
                seen_data = true;
            }
            0b0011 => {
                if structured_append.is_some() || seen_data || fnc1.is_some() {
                    return Err(invalid("misplaced Structured Append header"));
                }
                let index = reader
                    .read(4)
                    .ok_or_else(|| invalid("truncated Structured Append header"))?
                    as u8;
                let total = reader
                    .read(4)
                    .ok_or_else(|| invalid("truncated Structured Append header"))?
                    as u8
                    + 1;
                let parity = reader
                    .read(8)
                    .ok_or_else(|| invalid("truncated Structured Append header"))?
                    as u8;
                if index >= total {
                    return Err(invalid("Structured Append index out of range"));
                }
                structured_append = Some(StructuredAppend {
                    index,
                    total,
                    parity,
                });
            }
            0b0101 => {
                if fnc1.is_some() || seen_data {
                    return Err(invalid("misplaced FNC1 mode indicator"));
                }
                fnc1 = Some(Fnc1::FirstPosition);
            }
            0b1001 => {
                if fnc1.is_some() || seen_data {
                    return Err(invalid("misplaced FNC1 mode indicator"));
                }
                let byte = reader
                    .read(8)
                    .ok_or_else(|| invalid("truncated FNC1 application indicator"))?
                    as u8;
                let indicator = ApplicationIndicator::from_byte(byte)
                    .ok_or_else(|| invalid("reserved FNC1 application indicator"))?;
                fnc1 = Some(Fnc1::SecondPosition(indicator));
                text.push_str(&indicator.text());
            }
            0b1101 => {
                let subset = reader
                    .read(4)
                    .ok_or_else(|| invalid("truncated Hanzi subset indicator"))?;
                if subset != 1 {
                    return Err(invalid("unsupported Hanzi subset"));
                }
                let count = reader
                    .read(Mode::Hanzi.char_count_bits(version))
                    .ok_or_else(|| invalid("truncated Hanzi character count"))?
                    as usize;
                let bytes = read_hanzi(&mut reader, count)?;
                text.push_str(&String::from_utf8_lossy(&bytes));
                segments.push(DecodedSegment::Hanzi(bytes));
                seen_data = true;
            }
            other => return Err(invalid(format!("invalid mode indicator {other:04b}"))),
        }
    }
    Ok(Decoded {
        text,
        segments,
        eci,
        fnc1,
        structured_append,
    })
}

// --- Micro QR Code -----------------------------------------------------------

pub(crate) fn read_micro_format_info(
    modules: &[bool],
    size: usize,
) -> Option<(u8, Option<EcLevel>, u8)> {
    let mut value = 0u16;
    for i in 0..8usize {
        if modules[(i + 1) * size + 8] {
            value |= 1 << i;
        }
    }
    for i in 0..7usize {
        if modules[8 * size + (i + 1)] {
            value |= 1 << (14 - i);
        }
    }
    let mut best: Option<(u32, u8, Option<EcLevel>, u8)> = None;
    for symbol in 0..8u8 {
        let Some((version, ec)) = micro_symbol_info(symbol) else {
            continue;
        };
        for mask in 0..4u8 {
            let candidate = micro_format_bits(version, ec, mask);
            let distance = (value ^ candidate).count_ones();
            if best.is_none_or(|(d, _, _, _)| distance < d) {
                best = Some((distance, version, ec, mask));
            }
        }
    }
    let (distance, version, ec, mask) = best?;
    (distance <= 3).then_some((version, ec, mask))
}

fn decode_micro(matrix: &QrMatrix) -> Result<Decoded, DecodeError> {
    let width = matrix.width();
    if matrix.height() != width || !matches!(width, 11 | 13 | 15 | 17) {
        return Err(DecodeError::InvalidMatrix);
    }
    let size = width;
    let size_version = ((size - 9) / 2) as u8;
    let modules = matrix.modules();
    let (version, ec, mask_index) =
        read_micro_format_info(modules, size).ok_or(DecodeError::FormatInfo)?;
    if version != size_version {
        return Err(DecodeError::FormatInfo);
    }
    let (num_total, num_data) = micro_ec(version, ec).ok_or(DecodeError::InvalidMatrix)?;
    let capacity = micro_capacity_bits(version, ec);
    let ec_count = num_total - num_data;

    let (_modules, function) = micro_function_patterns(version);
    let positions = data_positions_micro(&function, size, version);
    let needed_bits = capacity + ec_count * 8;
    if positions.len() < needed_bits {
        return Err(DecodeError::InvalidMatrix);
    }
    let qr_mask = MICRO_MASK_PATTERNS[usize::from(mask_index)];
    let message_bits: Vec<bool> = positions
        .iter()
        .map(|&(row, col)| {
            let mut dark = modules[row * size + col];
            if mask::condition(qr_mask, row, col) {
                dark = !dark;
            }
            dark
        })
        .collect();

    let nibble_last = version == 1 || version == 3;
    let (mut data_cw, ec_cw) = if nibble_last {
        let full = num_data - 1;
        let mut data = bits_to_bytes(&message_bits[..full * 8]);
        let nibble = bits_value(&message_bits[full * 8..full * 8 + 4]) as u8;
        data.push(nibble << 4);
        let ec_start = full * 8 + 4;
        let ec = bits_to_bytes(&message_bits[ec_start..ec_start + ec_count * 8]);
        (data, ec)
    } else {
        let data_end = num_data * 8;
        let data = bits_to_bytes(&message_bits[..data_end]);
        let ec = bits_to_bytes(&message_bits[data_end..data_end + ec_count * 8]);
        (data, ec)
    };
    data_cw.extend_from_slice(&ec_cw);
    if ec_count > 0 {
        reed_solomon::correct(&mut data_cw, ec_count).ok_or(DecodeError::ErrorCorrection)?;
    }
    let data_cw = &data_cw[..num_data];

    let mut data_bits = Vec::with_capacity(capacity);
    for (i, &byte) in data_cw.iter().enumerate() {
        if nibble_last && i + 1 == num_data {
            for shift in (4..8).rev() {
                data_bits.push((byte >> shift) & 1 == 1);
            }
        } else {
            for shift in (0..8).rev() {
                data_bits.push((byte >> shift) & 1 == 1);
            }
        }
    }
    parse_micro_payload(&data_bits, version)
}

fn parse_micro_payload(data_bits: &[bool], version: u8) -> Result<Decoded, DecodeError> {
    let mut reader = BitReader::new(data_bits);
    let mut segments = Vec::new();
    let mut text = String::new();
    loop {
        let remaining = reader.remaining();
        if remaining == 0 {
            break;
        }
        let terminator = usize::from(terminator_bits(version)).min(remaining);
        if reader.peek_all_zero(terminator) {
            break;
        }
        let mode = if version == 1 {
            Mode::Numeric
        } else {
            let value = reader
                .read(micro_mode_bits(version))
                .ok_or_else(|| invalid("truncated Micro QR mode indicator"))?;
            let mode = micro_mode_from_value(value)
                .ok_or_else(|| invalid("invalid Micro QR mode indicator"))?;
            if micro_char_count_bits(version, mode).is_none() {
                return Err(invalid("mode not available in this Micro QR version"));
            }
            mode
        };
        let count_bits = micro_char_count_bits(version, mode)
            .ok_or_else(|| invalid("mode not available in this Micro QR version"))?;
        let count = reader
            .read(count_bits)
            .ok_or_else(|| invalid("truncated Micro QR character count"))?
            as usize;
        match mode {
            Mode::Numeric => {
                let segment = read_numeric(&mut reader, count)?;
                text.push_str(&segment);
                segments.push(DecodedSegment::Numeric(segment));
            }
            Mode::Alphanumeric => {
                let segment = read_alphanumeric(&mut reader, count)?;
                text.push_str(&segment);
                segments.push(DecodedSegment::Alphanumeric(segment));
            }
            Mode::Byte => {
                let bytes = read_byte_segment(&mut reader, count)?;
                text.push_str(&decode_byte_text(&bytes, None));
                segments.push(DecodedSegment::Byte(bytes));
            }
            Mode::Kanji => {
                let bytes = read_kanji(&mut reader, count)?;
                text.push_str(&String::from_utf8_lossy(&bytes));
                segments.push(DecodedSegment::Kanji(bytes));
            }
            Mode::Hanzi => return Err(invalid("Hanzi is not available in Micro QR")),
        }
    }
    Ok(Decoded {
        text,
        segments,
        eci: None,
        fnc1: None,
        structured_append: None,
    })
}

// --- rMQR --------------------------------------------------------------------

pub(crate) fn read_rmqr_format_info(modules: &[bool], spec: &RmqrSpec) -> Option<(EcLevel, u8)> {
    let width = usize::from(spec.width);
    let height = usize::from(spec.height);
    let mut value_a = 0u32;
    for n in 0..18usize {
        let x = 8 + n / 5;
        let y = 1 + n % 5;
        if modules[y * width + x] {
            value_a |= 1 << n;
        }
    }
    let mut value_b = 0u32;
    for n in 0..15usize {
        let x = width - 8 + n / 5;
        let y = height - 6 + n % 5;
        if modules[y * width + x] {
            value_b |= 1 << n;
        }
    }
    for i in 0..3usize {
        let x = width - 5 + i;
        let y = height - 6;
        if modules[y * width + x] {
            value_b |= 1 << (15 + i);
        }
    }
    let mask_a = 0b011111101010110010u32;
    let mask_b = 0b100000101001111011u32;
    let lookup = |codeword: u32| -> Option<(EcLevel, u8)> {
        let mut best: Option<(u32, EcLevel, u8)> = None;
        for indicator in 0..32u8 {
            for ec in [EcLevel::M, EcLevel::H] {
                let candidate = rmqr_format_bits(indicator, ec);
                let distance = (codeword ^ candidate).count_ones();
                if best.is_none_or(|(d, _, _)| distance < d) {
                    best = Some((distance, ec, indicator));
                }
            }
        }
        let (distance, ec, indicator) = best?;
        (distance <= 3).then_some((ec, indicator))
    };
    lookup(value_a ^ mask_a).or_else(|| lookup(value_b ^ mask_b))
}

fn rmqr_count_bits(spec: &RmqrSpec, mode: Mode) -> u8 {
    match mode {
        Mode::Numeric => spec.count_bits[0],
        Mode::Alphanumeric => spec.count_bits[1],
        Mode::Byte => spec.count_bits[2],
        Mode::Kanji => spec.count_bits[3],
        Mode::Hanzi => 0,
    }
}

fn decode_rmqr(matrix: &QrMatrix) -> Result<Decoded, DecodeError> {
    let width = matrix.width();
    let height = matrix.height();
    let spec = RMQR_SPECS
        .iter()
        .find(|spec| usize::from(spec.height) == height && usize::from(spec.width) == width)
        .ok_or(DecodeError::InvalidMatrix)?;
    let modules = matrix.modules();
    let (ec, indicator) = read_rmqr_format_info(modules, spec).ok_or(DecodeError::FormatInfo)?;
    if indicator != spec.indicator {
        return Err(DecodeError::FormatInfo);
    }

    let mut dummy = vec![false; width * height];
    let mut defined = vec![false; width * height];
    place_function_patterns(&mut dummy, &mut defined, spec);

    let groups = if ec == EcLevel::H {
        spec.blocks_h
    } else {
        spec.blocks_m
    };
    let mut layout = Vec::new();
    for block in groups {
        for _ in 0..block.count {
            layout.push((usize::from(block.data), usize::from(block.ec())));
        }
    }
    let total_codewords: usize = layout.iter().map(|&(data, ec)| data + ec).sum();
    let stream_len = total_codewords * 8 + usize::from(spec.remainder_bits);
    let path = data_path(&defined, width, height, stream_len);
    if path.len() != stream_len {
        return Err(DecodeError::InvalidMatrix);
    }
    let mut stream_bits = Vec::with_capacity(stream_len);
    for &(x, y) in &path {
        let mut dark = modules[y * width + x];
        if (y / 2 + x / 3) % 2 == 0 {
            dark = !dark;
        }
        stream_bits.push(dark);
    }
    let interleaved = bits_to_bytes(&stream_bits[..total_codewords * 8]);
    let data_cw = correct_blocks(&interleaved, &layout)?;
    parse_rmqr_payload(&data_cw, spec)
}

fn parse_rmqr_payload(data_cw: &[u8], spec: &RmqrSpec) -> Result<Decoded, DecodeError> {
    let bits = bytes_to_bits(data_cw);
    let mut reader = BitReader::new(&bits);
    let mut segments = Vec::new();
    let mut text = String::new();
    let mut eci = None;
    let mut fnc1 = None;
    let mut seen_data = false;

    loop {
        if reader.remaining() < 3 {
            if reader.all_remaining_zero() {
                break;
            }
            return Err(invalid("truncated rMQR mode indicator"));
        }
        let indicator = reader.read(3).expect("checked remaining bits");
        match indicator {
            0b000 => break,
            0b001..=0b100 => {
                let mode = match indicator {
                    0b001 => Mode::Numeric,
                    0b010 => Mode::Alphanumeric,
                    0b011 => Mode::Byte,
                    _ => Mode::Kanji,
                };
                let count_bits = rmqr_count_bits(spec, mode);
                let count = reader
                    .read(count_bits)
                    .ok_or_else(|| invalid("truncated rMQR character count"))?
                    as usize;
                match mode {
                    Mode::Numeric => {
                        let segment = read_numeric(&mut reader, count)?;
                        text.push_str(&segment);
                        segments.push(DecodedSegment::Numeric(segment));
                    }
                    Mode::Alphanumeric => {
                        let raw = read_alphanumeric(&mut reader, count)?;
                        let segment = if fnc1.is_some() {
                            apply_fnc1_alphanumeric(&raw)
                        } else {
                            raw
                        };
                        text.push_str(&segment);
                        segments.push(DecodedSegment::Alphanumeric(segment));
                    }
                    Mode::Byte => {
                        let bytes = read_byte_segment(&mut reader, count)?;
                        text.push_str(&decode_byte_text(&bytes, eci));
                        segments.push(DecodedSegment::Byte(bytes));
                    }
                    Mode::Kanji => {
                        let bytes = read_kanji(&mut reader, count)?;
                        text.push_str(&String::from_utf8_lossy(&bytes));
                        segments.push(DecodedSegment::Kanji(bytes));
                    }
                    Mode::Hanzi => return Err(invalid("Hanzi is not available in rMQR")),
                }
                seen_data = true;
            }
            0b101 => {
                if fnc1.is_some() || seen_data {
                    return Err(invalid("misplaced FNC1 mode indicator"));
                }
                fnc1 = Some(Fnc1::FirstPosition);
            }
            0b110 => {
                if fnc1.is_some() || seen_data {
                    return Err(invalid("misplaced FNC1 mode indicator"));
                }
                let byte = reader
                    .read(8)
                    .ok_or_else(|| invalid("truncated FNC1 application indicator"))?
                    as u8;
                let indicator = ApplicationIndicator::from_byte(byte)
                    .ok_or_else(|| invalid("reserved FNC1 application indicator"))?;
                fnc1 = Some(Fnc1::SecondPosition(indicator));
                text.push_str(&indicator.text());
            }
            0b111 => {
                eci = Some(read_eci_value(&mut reader)?);
            }
            _ => unreachable!("3-bit value"),
        }
    }
    Ok(Decoded {
        text,
        segments,
        eci,
        fnc1,
        structured_append: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{encode_segments, encode_with, EncodeOptions, Segment};

    fn decode_text(data: &str) -> String {
        decode(&crate::encode(data).unwrap()).unwrap().text
    }

    #[test]
    fn round_trips_simple_text() {
        assert_eq!(decode_text("HELLO WORLD"), "HELLO WORLD");
        assert_eq!(decode_text("1234567890"), "1234567890");
        assert_eq!(
            decode_text("https://example.org/x?y=1"),
            "https://example.org/x?y=1"
        );
        assert_eq!(
            decode_text("The quick brown fox jumps over the lazy dog — 0123456789"),
            "The quick brown fox jumps over the lazy dog — 0123456789"
        );
    }

    #[test]
    fn round_trips_heights_and_error_levels() {
        for level in EcLevel::ALL {
            for version in [1u8, 2, 7, 10, 27, 40] {
                let options = EncodeOptions {
                    ec_level: level,
                    version: Some(version),
                    ..EncodeOptions::default()
                };
                let matrix = encode_with("HELLO 123", &options).unwrap();
                let decoded = decode(&matrix).unwrap();
                assert_eq!(decoded.text, "HELLO 123");
            }
        }
    }

    #[test]
    fn decodes_mixed_segments_and_eci() {
        let options = EncodeOptions {
            eci: Some(26),
            ..EncodeOptions::default()
        };
        let segments = [
            Segment::Numeric("12345".into()),
            Segment::Alphanumeric("ABC $%*".into()),
            Segment::Byte("héllo".as_bytes().to_vec()),
        ];
        let matrix = encode_segments(&segments, &options).unwrap();
        let decoded = decode(&matrix).unwrap();
        assert_eq!(decoded.text, "12345ABC $%*héllo");
        assert_eq!(decoded.eci, Some(26));
        assert!(decoded.fnc1.is_none());
    }

    #[test]
    fn decodes_kanji_and_hanzi_segments() {
        let kanji = encode_segments(
            &[Segment::Kanji(vec![0x93, 0x5F])],
            &EncodeOptions::default(),
        )
        .unwrap();
        let decoded = decode(&kanji).unwrap();
        assert_eq!(
            decoded.segments,
            vec![DecodedSegment::Kanji(vec![0x93, 0x5F])]
        );

        let hanzi = encode_segments(
            &[Segment::Hanzi(vec![0xB5, 0xE3])],
            &EncodeOptions::default(),
        )
        .unwrap();
        let decoded = decode(&hanzi).unwrap();
        assert_eq!(
            decoded.segments,
            vec![DecodedSegment::Hanzi(vec![0xB5, 0xE3])]
        );
    }

    #[test]
    fn decodes_structured_append_header() {
        let options = EncodeOptions {
            mask: Some(0),
            ..EncodeOptions::default()
        };
        let symbols =
            crate::encode_structured("ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789", 3, &options).unwrap();
        let parity = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"
            .iter()
            .fold(0u8, |acc, &b| acc ^ b);
        for (index, matrix) in symbols.iter().enumerate() {
            let decoded = decode(matrix).unwrap();
            assert_eq!(
                decoded.structured_append,
                Some(StructuredAppend {
                    index: index as u8,
                    total: 3,
                    parity,
                })
            );
        }
    }

    #[test]
    fn decodes_fnc1_first_and_second_position() {
        let options = EncodeOptions {
            fnc1: Some(Fnc1::FirstPosition),
            ..EncodeOptions::default()
        };
        let matrix = encode_segments(
            &[
                Segment::Numeric("0104912345123459".into()),
                Segment::Alphanumeric("%10ABC".into()),
            ],
            &options,
        )
        .unwrap();
        let decoded = decode(&matrix).unwrap();
        assert_eq!(decoded.fnc1, Some(Fnc1::FirstPosition));
        assert_eq!(decoded.text, "0104912345123459\u{001D}10ABC");

        let options = EncodeOptions {
            fnc1: Some(Fnc1::SecondPosition(ApplicationIndicator::Digits(37))),
            ..EncodeOptions::default()
        };
        let matrix = encode_with("AA1234BBB112", &options).unwrap();
        let decoded = decode(&matrix).unwrap();
        assert_eq!(
            decoded.fnc1,
            Some(Fnc1::SecondPosition(ApplicationIndicator::Digits(37)))
        );
        assert_eq!(decoded.text, "37AA1234BBB112");

        let options = EncodeOptions {
            fnc1: Some(Fnc1::SecondPosition(ApplicationIndicator::Letter('a'))),
            ..EncodeOptions::default()
        };
        let matrix = encode_with("HELLO", &options).unwrap();
        let decoded = decode(&matrix).unwrap();
        assert_eq!(decoded.text, "aHELLO");
    }

    #[test]
    fn decodes_micro_and_rmqr() {
        let micro = crate::encode_micro("12345").unwrap();
        assert_eq!(decode(&micro).unwrap().text, "12345");
        let micro = crate::encode_micro("Hello!").unwrap();
        assert_eq!(decode(&micro).unwrap().text, "Hello!");

        let rmqr = crate::encode_rmqr("hello world").unwrap();
        assert_eq!(decode(&rmqr).unwrap().text, "hello world");
        let rmqr = crate::encode_rmqr("HELLO WORLD").unwrap();
        assert_eq!(decode(&rmqr).unwrap().text, "HELLO WORLD");
    }

    #[test]
    fn decodes_rmqr_eci_and_fnc1() {
        let options = crate::RmqrOptions {
            eci: Some(26),
            ..crate::RmqrOptions::default()
        };
        let matrix = crate::encode_rmqr_with("héllo", &options).unwrap();
        let decoded = decode(&matrix).unwrap();
        assert_eq!(decoded.text, "héllo");
        assert_eq!(decoded.eci, Some(26));

        let options = crate::RmqrOptions {
            fnc1: Some(Fnc1::SecondPosition(ApplicationIndicator::Digits(5))),
            ..crate::RmqrOptions::default()
        };
        let matrix = crate::encode_rmqr_with("AA1234", &options).unwrap();
        let decoded = decode(&matrix).unwrap();
        assert_eq!(decoded.text, "05AA1234");
        assert_eq!(
            decoded.fnc1,
            Some(Fnc1::SecondPosition(ApplicationIndicator::Digits(5)))
        );
    }

    #[test]
    fn corrects_damaged_data_modules() {
        // Flip a few data modules and verify Reed–Solomon recovery.
        let matrix = encode_with(
            "HELLO WORLD",
            &EncodeOptions {
                ec_level: EcLevel::H,
                mask: Some(0),
                ..EncodeOptions::default()
            },
        )
        .unwrap();
        let size = matrix.width();
        let version = matrix.version();
        let mut dummy = vec![false; size * size];
        let mut function = vec![false; size * size];
        qr_function_patterns(&mut dummy, &mut function, size, version);
        let positions = data_positions(&function, size);
        let mut modules = matrix.modules().to_vec();
        for &(row, col) in positions.iter().take(8) {
            let cell = row * size + col;
            modules[cell] = !modules[cell];
        }
        let damaged = QrMatrix::new(
            SymbolKind::Qr,
            matrix.version(),
            matrix.ec_level(),
            matrix.mask(),
            size,
            size,
            modules,
        );
        assert_eq!(decode(&damaged).unwrap().text, "HELLO WORLD");
    }

    #[test]
    fn decodes_mixed_micro_segments() {
        let matrix = crate::encode_micro_segments(
            &[
                Segment::Numeric("12345".to_string()),
                Segment::Alphanumeric("AB".to_string()),
            ],
            &crate::MicroOptions {
                version: Some(4),
                ..crate::MicroOptions::default()
            },
        )
        .unwrap();
        let decoded = decode(&matrix).unwrap();
        assert_eq!(decoded.text, "12345AB");
        assert_eq!(decoded.segments.len(), 2);
    }

    #[test]
    fn decodes_hanzi_at_the_extended_range_boundary() {
        for pair in [vec![0xB5, 0xE3], vec![0xF8, 0xA1], vec![0xFA, 0xFE]] {
            let matrix =
                encode_segments(&[Segment::Hanzi(pair.clone())], &EncodeOptions::default())
                    .unwrap();
            let decoded = decode(&matrix).unwrap();
            assert_eq!(decoded.segments, vec![DecodedSegment::Hanzi(pair)]);
        }
    }

    #[test]
    fn corrects_format_and_version_information_errors() {
        let options = EncodeOptions {
            ec_level: EcLevel::M,
            version: Some(7),
            mask: Some(2),
            ..EncodeOptions::default()
        };
        let matrix = encode_with("HELLO", &options).unwrap();
        let size = matrix.width();
        let mut dummy = vec![false; size * size];
        let mut function = vec![false; size * size];
        qr_function_patterns(&mut dummy, &mut function, size, version_of(&matrix));

        // Three errors in the first format copy and three in the lower-left
        // version information copy are corrected by the BCH decoders.
        let mut modules = matrix.modules().to_vec();
        for row in 0..3 {
            let cell = row * size + 8;
            modules[cell] = !modules[cell];
        }
        for row in [size - 11, size - 10, size - 9] {
            let cell = row * size;
            modules[cell] = !modules[cell];
        }
        let damaged = QrMatrix::new(
            SymbolKind::Qr,
            matrix.version(),
            matrix.ec_level(),
            matrix.mask(),
            size,
            size,
            modules,
        );
        assert_eq!(decode(&damaged).unwrap().text, "HELLO");

        // Beyond the correction capacity of the first format copy, the
        // second copy is used.
        let mut modules = matrix.modules().to_vec();
        for row in 0..4 {
            let cell = row * size + 8;
            modules[cell] = !modules[cell];
        }
        let cell = 8 * size + (size - 1);
        modules[cell] = !modules[cell];
        let damaged = QrMatrix::new(
            SymbolKind::Qr,
            matrix.version(),
            matrix.ec_level(),
            matrix.mask(),
            size,
            size,
            modules,
        );
        assert_eq!(decode(&damaged).unwrap().text, "HELLO");
    }

    fn version_of(matrix: &QrMatrix) -> u8 {
        ((matrix.width() - 17) / 4) as u8
    }

    #[test]
    fn rejects_invalid_headers() {
        assert!(encode_with(
            "HELLO",
            &EncodeOptions {
                eci: Some(1_000_000),
                ..EncodeOptions::default()
            }
        )
        .is_err());
        for indicator in [
            ApplicationIndicator::Digits(100),
            ApplicationIndicator::Letter('0'),
        ] {
            assert!(encode_with(
                "HELLO",
                &EncodeOptions {
                    fnc1: Some(Fnc1::SecondPosition(indicator)),
                    ..EncodeOptions::default()
                }
            )
            .is_err());
        }
        assert!(crate::encode_rmqr_with(
            "HELLO",
            &crate::RmqrOptions {
                eci: Some(1_000_000),
                ..crate::RmqrOptions::default()
            }
        )
        .is_err());
    }
}
