//! rMQR (Rectangular Micro QR Code, ISO/IEC 23941) encoding.
//!
//! rMQR trades capacity for shape: 32 sizes from R7x43 to R17x139, error-
//! correction levels M and H, one 7×7 finder pattern (top-left) plus a 5×5
//! finder-sub pattern (bottom-right), alignment patterns on the top and
//! bottom edges, a single data mask, and two 18-bit format information copies.

use crate::bits::BitBuffer;
use crate::ec::EcLevel;
use crate::encoder::{eci_designator_bits, write_eci_designator};
use crate::error::Error;
use crate::header::Fnc1;
use crate::matrix::{QrMatrix, SymbolKind};
use crate::reed_solomon;
use crate::rmqr_tables::{alignment_columns, RmqrSpec, RMQR_SPECS};
use crate::segment::{Mode, Segment};

/// An rMQR symbol size (height × width in modules).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RmqrSize {
    height: u8,
    width: u8,
}

impl RmqrSize {
    /// The rMQR size with the given module dimensions, if it exists.
    #[must_use]
    pub fn from_dimensions(height: u8, width: u8) -> Option<Self> {
        RMQR_SPECS
            .iter()
            .find(|spec| spec.height == height && spec.width == width)
            .map(|_| Self { height, width })
    }

    /// All 32 rMQR sizes in version-indicator order.
    pub fn all() -> impl Iterator<Item = RmqrSize> {
        RMQR_SPECS.iter().map(|spec| Self {
            height: spec.height,
            width: spec.width,
        })
    }

    /// The symbol height in modules.
    #[must_use]
    pub fn height(self) -> u8 {
        self.height
    }

    /// The symbol width in modules.
    #[must_use]
    pub fn width(self) -> u8 {
        self.width
    }

    /// The ISO/IEC 23941 version indicator (0–31), if this is a known size.
    #[must_use]
    pub fn indicator(self) -> Option<u8> {
        RMQR_SPECS
            .iter()
            .find(|spec| spec.height == self.height && spec.width == self.width)
            .map(|spec| spec.indicator)
    }

    /// The conventional size name, e.g. `R7x43`.
    #[must_use]
    pub fn name(self) -> String {
        format!("R{}x{}", self.height, self.width)
    }
}

/// Options for rMQR encoding.
///
/// Structured Append is not defined for rMQR symbols by ISO/IEC 23941.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RmqrOptions {
    /// Error-correction level: [`EcLevel::M`] (default) or [`EcLevel::H`].
    pub ec_level: EcLevel,
    /// Fixed symbol size; `None` picks the smallest-area size that fits.
    pub size: Option<RmqrSize>,
    /// Optional ECI assignment number to signal the character set.
    pub eci: Option<u32>,
    /// Optional FNC1 mode (first or second position), placed before the
    /// first data segment.
    pub fnc1: Option<Fnc1>,
}

impl Default for RmqrOptions {
    fn default() -> Self {
        Self {
            ec_level: EcLevel::M,
            size: None,
            eci: None,
            fnc1: None,
        }
    }
}

/// Encodes `data` as an rMQR symbol with the default options (level M, the
/// smallest fitting size, automatic mode).
pub fn encode_rmqr(data: &str) -> Result<QrMatrix, Error> {
    encode_rmqr_with(data, &RmqrOptions::default())
}

/// Encodes `data` as an rMQR symbol with the given options.
pub fn encode_rmqr_with(data: &str, options: &RmqrOptions) -> Result<QrMatrix, Error> {
    encode_rmqr_segments(&[Segment::auto(data)], options)
}

/// Encodes a sequence of segments as one rMQR symbol.
pub fn encode_rmqr_segments(
    segments: &[Segment],
    options: &RmqrOptions,
) -> Result<QrMatrix, Error> {
    if !matches!(options.ec_level, EcLevel::M | EcLevel::H) {
        return Err(Error::InvalidOption(format!(
            "rMQR supports error-correction levels M and H only (got {})",
            options.ec_level
        )));
    }
    for segment in segments {
        segment.validate()?;
        if segment.mode() == Mode::Hanzi {
            return Err(Error::InvalidOption(
                "Hanzi mode is not available in rMQR".to_string(),
            ));
        }
    }

    if let Some(value) = options.eci {
        eci_designator_bits(value)?;
    }
    let header_bits = header_bits(options)?;

    let spec = match options.size {
        Some(size) => {
            let spec = find_spec(size).ok_or_else(|| {
                Error::InvalidOption(format!("unknown rMQR size {}", size.name()))
            })?;
            if header_bits + required_bits(segments, spec) > capacity_bits(spec, options.ec_level) {
                return Err(Error::DataTooLong);
            }
            spec
        }
        None => RMQR_SPECS
            .iter()
            .filter(|spec| {
                header_bits + required_bits(segments, spec) <= capacity_bits(spec, options.ec_level)
            })
            .min_by_key(|spec| u16::from(spec.height) * u16::from(spec.width))
            .ok_or(Error::DataTooLong)?,
    };

    let capacity = capacity_bits(spec, options.ec_level);
    let mut bits = BitBuffer::new();
    if let Some(value) = options.eci {
        bits.push(0b111, 3); // ECI mode indicator
        write_eci_designator(&mut bits, value)?;
    }
    if let Some(fnc1) = options.fnc1 {
        bits.push(u32::from(fnc1.indicator(3)), 3);
        if let Some(indicator) = fnc1.application_indicator()? {
            bits.push(u32::from(indicator.to_byte()?), 8);
        }
    }
    for segment in segments {
        write_segment(&mut bits, segment, spec)?;
    }
    if bits.len() + 3 <= capacity {
        bits.extend_zeroes(3); // terminator
    }
    let pad = (8 - bits.len() % 8) % 8;
    bits.extend_zeroes(pad);

    let total_data = data_codewords(spec, options.ec_level);
    let mut data_cw = bits.to_bytes();
    let mut pad_byte = 0xECu8;
    while data_cw.len() < total_data {
        data_cw.push(pad_byte);
        pad_byte = if pad_byte == 0xEC { 0x11 } else { 0xEC };
    }

    let groups = blocks(spec, options.ec_level);
    let mut data_blocks: Vec<Vec<u8>> = Vec::new();
    let mut ec_blocks: Vec<Vec<u8>> = Vec::new();
    let mut pos = 0usize;
    for group in groups {
        let ec_num = usize::from(group.ec());
        for _ in 0..group.count {
            let len = usize::from(group.data);
            let block = data_cw[pos..pos + len].to_vec();
            pos += len;
            ec_blocks.push(reed_solomon::remainder(&block, ec_num));
            data_blocks.push(block);
        }
    }

    let mut interleaved = Vec::new();
    let max_k = data_blocks.iter().map(Vec::len).max().unwrap_or(0);
    for i in 0..max_k {
        for block in &data_blocks {
            if let Some(&byte) = block.get(i) {
                interleaved.push(byte);
            }
        }
    }
    let max_c = ec_blocks.iter().map(Vec::len).max().unwrap_or(0);
    for i in 0..max_c {
        for block in &ec_blocks {
            if let Some(&byte) = block.get(i) {
                interleaved.push(byte);
            }
        }
    }

    let mut stream: Vec<bool> = Vec::with_capacity(interleaved.len() * 8);
    for &byte in &interleaved {
        for shift in (0..8).rev() {
            stream.push((byte >> shift) & 1 == 1);
        }
    }
    stream.extend(std::iter::repeat_n(false, usize::from(spec.remainder_bits)));

    let width = usize::from(spec.width);
    let height = usize::from(spec.height);
    let mut modules = vec![false; width * height];
    let mut defined = vec![false; width * height];

    place_function_patterns(&mut modules, &mut defined, spec);
    place_format_info(&mut modules, &mut defined, spec, options.ec_level);

    let path = data_path(&defined, width, height, stream.len());
    debug_assert_eq!(path.len(), stream.len());
    for (&(x, y), &bit) in path.iter().zip(&stream) {
        modules[y * width + x] = bit;
    }
    for &(x, y) in &path {
        if (y / 2 + x / 3) % 2 == 0 {
            let cell = y * width + x;
            modules[cell] = !modules[cell];
        }
    }

    Ok(QrMatrix::new(
        SymbolKind::Rmqr,
        spec.indicator,
        Some(options.ec_level),
        0,
        width,
        height,
        modules,
    ))
}

fn header_bits(options: &RmqrOptions) -> Result<usize, Error> {
    let mut bits = 0usize;
    if let Some(value) = options.eci {
        bits += 3 + usize::from(eci_designator_bits(value)?);
    }
    if let Some(fnc1) = options.fnc1 {
        bits += 3;
        if let Some(indicator) = fnc1.application_indicator()? {
            indicator.to_byte()?;
            bits += 8;
        }
    }
    Ok(bits)
}

fn find_spec(size: RmqrSize) -> Option<&'static RmqrSpec> {
    RMQR_SPECS
        .iter()
        .find(|spec| spec.height == size.height && spec.width == size.width)
}

fn blocks(spec: &RmqrSpec, ec: EcLevel) -> &'static [crate::tables::EcBlock] {
    if ec == EcLevel::H {
        spec.blocks_h
    } else {
        spec.blocks_m
    }
}

fn capacity_bits(spec: &RmqrSpec, ec: EcLevel) -> usize {
    data_codewords(spec, ec) * 8
}

fn data_codewords(spec: &RmqrSpec, ec: EcLevel) -> usize {
    blocks(spec, ec)
        .iter()
        .map(|block| usize::from(block.count) * usize::from(block.data))
        .sum()
}

fn count_bits(spec: &RmqrSpec, mode: Mode) -> Option<u8> {
    match mode {
        Mode::Numeric => Some(spec.count_bits[0]),
        Mode::Alphanumeric => Some(spec.count_bits[1]),
        Mode::Byte => Some(spec.count_bits[2]),
        Mode::Kanji => Some(spec.count_bits[3]),
        Mode::Hanzi => None,
    }
}

fn required_bits(segments: &[Segment], spec: &RmqrSpec) -> usize {
    segments
        .iter()
        .map(|segment| {
            let cc = count_bits(spec, segment.mode()).unwrap_or(0);
            3 + usize::from(cc) + segment.data_bit_len()
        })
        .sum()
}

fn write_segment(bits: &mut BitBuffer, segment: &Segment, spec: &RmqrSpec) -> Result<(), Error> {
    let mode = segment.mode();
    let indicator = match mode {
        Mode::Numeric => 0b001,
        Mode::Alphanumeric => 0b010,
        Mode::Byte => 0b011,
        Mode::Kanji => 0b100,
        Mode::Hanzi => {
            return Err(Error::InvalidOption(
                "Hanzi mode is not available in rMQR".to_string(),
            ));
        }
    };
    let cc = count_bits(spec, mode).unwrap_or(0);
    bits.push(indicator, 3);
    bits.push(segment.char_count() as u32, cc);
    segment.write_data_bits(bits);
    Ok(())
}

fn put(modules: &mut [bool], defined: &mut [bool], width: usize, x: usize, y: usize, dark: bool) {
    let cell = y * width + x;
    modules[cell] = dark;
    defined[cell] = true;
}

pub(crate) fn place_function_patterns(modules: &mut [bool], defined: &mut [bool], spec: &RmqrSpec) {
    let width = usize::from(spec.width);
    let height = usize::from(spec.height);

    // Finder pattern (top-left): ring + 3×3 core, with the separator.
    for y in 0..7 {
        for x in 0..7 {
            let ring = x == 0 || x == 6 || y == 0 || y == 6;
            let core = (2..=4).contains(&x) && (2..=4).contains(&y);
            put(modules, defined, width, x, y, ring || core);
        }
    }
    for n in 0..8 {
        if n < height {
            put(modules, defined, width, 7, n, false);
        }
        if height >= 9 {
            put(modules, defined, width, n, 7, false);
        }
    }

    // Finder-sub pattern (bottom-right): 5×5 ring + centre.
    for i in 0..5 {
        for j in 0..5 {
            let dark = i == 0 || i == 4 || j == 0 || j == 4;
            put(modules, defined, width, width - 1 - j, height - 1 - i, dark);
        }
    }
    put(modules, defined, width, width - 3, height - 3, true);

    // Corner finder patterns.
    put(modules, defined, width, 0, height - 1, true);
    put(modules, defined, width, 1, height - 1, true);
    put(modules, defined, width, 2, height - 1, true);
    if height >= 11 {
        put(modules, defined, width, 0, height - 2, true);
        put(modules, defined, width, 1, height - 2, false);
    }
    put(modules, defined, width, width - 1, 0, true);
    put(modules, defined, width, width - 2, 0, true);
    put(modules, defined, width, width - 1, 1, true);
    put(modules, defined, width, width - 2, 1, false);

    // Alignment patterns on the top and bottom edges.
    for &cx in alignment_columns(spec.width) {
        let cx = usize::from(cx);
        for i in 0..3 {
            for j in 0..3 {
                let dark = i == 0 || i == 2 || j == 0 || j == 2;
                let x = cx + j - 1;
                put(modules, defined, width, x, i, dark);
                put(modules, defined, width, x, height - 1 - i, dark);
            }
        }
    }

    // Timing patterns: horizontal along the top and bottom rows, vertical
    // along the left/right edges and the alignment columns.
    for x in 0..width {
        let dark = x % 2 == 0;
        for y in [0, height - 1] {
            if !defined[y * width + x] {
                put(modules, defined, width, x, y, dark);
            }
        }
    }
    let mut columns = vec![0usize, width - 1];
    columns.extend(
        alignment_columns(spec.width)
            .iter()
            .map(|&c| usize::from(c)),
    );
    for y in 0..height {
        let dark = y % 2 == 0;
        for &x in &columns {
            if !defined[y * width + x] {
                put(modules, defined, width, x, y, dark);
            }
        }
    }

    // Reserve the two format information areas.
    for n in 0..18 {
        let cell = (1 + n % 5) * width + (8 + n / 5);
        defined[cell] = true;
    }
    for n in 0..15 {
        let cell = (height - 6 + n % 5) * width + (width - 8 + n / 5);
        defined[cell] = true;
    }
    for x in [width - 5, width - 4, width - 3] {
        defined[(height - 6) * width + x] = true;
    }
}

/// The 18-bit rMQR format information codeword for a version indicator and
/// error-correction level: 6 data bits (five-bit indicator + level bit),
/// BCH(18, 6) with generator 0x1F25.
pub(crate) fn format_bits(indicator: u8, ec: EcLevel) -> u32 {
    let data = u32::from(indicator) | if ec == EcLevel::H { 1 << 5 } else { 0 };
    let mut rem = data;
    for _ in 0..12 {
        rem = (rem << 1) ^ (((rem >> 11) & 1) * 0x1F25);
    }
    (data << 12) | (rem & 0xFFF)
}

fn place_format_info(modules: &mut [bool], _defined: &mut [bool], spec: &RmqrSpec, ec: EcLevel) {
    let width = usize::from(spec.width);
    let height = usize::from(spec.height);
    let fmt = format_bits(spec.indicator, ec);

    let value_a = fmt ^ 0b011111101010110010;
    for n in 0..18u32 {
        let x = 8 + (n / 5) as usize;
        let y = 1 + (n % 5) as usize;
        modules[y * width + x] = (value_a >> n) & 1 != 0;
    }
    let value_b = fmt ^ 0b100000101001111011;
    for n in 0..15u32 {
        let x = width - 8 + (n / 5) as usize;
        let y = height - 6 + (n % 5) as usize;
        modules[y * width + x] = (value_b >> n) & 1 != 0;
    }
    for (i, x) in [width - 5, width - 4, width - 3].iter().enumerate() {
        modules[(height - 6) * width + x] = (value_b >> (15 + i)) & 1 != 0;
    }
}

pub(crate) fn data_path(
    defined: &[bool],
    width: usize,
    height: usize,
    count: usize,
) -> Vec<(usize, usize)> {
    let w = width as isize;
    let h = height as isize;
    let mut path = Vec::with_capacity(count);
    let mut cx: isize = w - 2;
    let mut cy: isize = h - 6;
    let mut dy: isize = -1;
    while path.len() < count && cx >= -1 {
        for x in [cx, cx - 1] {
            if x < 0 || x >= w {
                continue;
            }
            let xi = x as usize;
            let yi = cy as usize;
            if !defined[yi * width + xi] {
                path.push((xi, yi));
                if path.len() == count {
                    return path;
                }
            }
        }
        if dy < 0 && cy == 1 {
            cx -= 2;
            dy = 1;
        } else if dy > 0 && cy == h - 2 {
            cx -= 2;
            dy = -1;
        } else {
            cy += dy;
        }
    }
    path
}
