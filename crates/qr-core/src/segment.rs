use crate::bits::BitBuffer;
use crate::error::Error;

/// The QR Code data modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Numeric,
    Alphanumeric,
    Byte,
    Kanji,
    Hanzi,
}

/// The 45-character alphanumeric mode alphabet.
pub const ALPHANUMERIC_CHARS: &[u8; 45] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";

impl Mode {
    /// The 4-bit QR mode indicator.
    pub(crate) const fn indicator(self) -> u8 {
        match self {
            Mode::Numeric => 0b0001,
            Mode::Alphanumeric => 0b0010,
            Mode::Byte => 0b0100,
            Mode::Kanji => 0b1000,
            Mode::Hanzi => 0b1101,
        }
    }

    /// The character count indicator length for a QR Code version (1–40).
    pub(crate) const fn char_count_bits(self, version: u8) -> u8 {
        let group = if version <= 9 {
            0
        } else if version <= 26 {
            1
        } else {
            2
        };
        match self {
            Mode::Numeric => [10, 12, 14][group],
            Mode::Alphanumeric => [9, 11, 13][group],
            Mode::Byte => [8, 16, 16][group],
            Mode::Kanji | Mode::Hanzi => [8, 10, 12][group],
        }
    }
}

/// One input segment: its mode and its content.
///
/// `Kanji` carries Shift JIS double-byte pairs and `Hanzi` carries GB 2312
/// double-byte pairs (the standard's byte-level modes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    Numeric(String),
    Alphanumeric(String),
    Byte(Vec<u8>),
    Kanji(Vec<u8>),
    Hanzi(Vec<u8>),
}

impl Segment {
    /// Picks the most compact single mode for `text`
    /// (numeric / alphanumeric / byte).
    #[must_use]
    pub fn auto(text: &str) -> Self {
        if !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()) {
            Segment::Numeric(text.to_string())
        } else if !text.is_empty() && text.bytes().all(|b| ALPHANUMERIC_CHARS.contains(&b)) {
            Segment::Alphanumeric(text.to_string())
        } else {
            Segment::Byte(text.as_bytes().to_vec())
        }
    }

    /// The segment's mode.
    #[must_use]
    pub fn mode(&self) -> Mode {
        match self {
            Segment::Numeric(_) => Mode::Numeric,
            Segment::Alphanumeric(_) => Mode::Alphanumeric,
            Segment::Byte(_) => Mode::Byte,
            Segment::Kanji(_) => Mode::Kanji,
            Segment::Hanzi(_) => Mode::Hanzi,
        }
    }

    /// The character count as the standard counts it: characters for text
    /// modes, bytes for byte mode, double-byte characters for Kanji/Hanzi.
    #[must_use]
    pub fn char_count(&self) -> usize {
        match self {
            Segment::Numeric(s) | Segment::Alphanumeric(s) => s.chars().count(),
            Segment::Byte(b) => b.len(),
            Segment::Kanji(b) | Segment::Hanzi(b) => b.len() / 2,
        }
    }

    /// Validates the segment content for its mode.
    pub fn validate(&self) -> Result<(), Error> {
        match self {
            Segment::Numeric(s) => {
                for c in s.chars() {
                    if !c.is_ascii_digit() {
                        return Err(Error::InvalidCharacter(c));
                    }
                }
            }
            Segment::Alphanumeric(s) => {
                for c in s.chars() {
                    if !c.is_ascii() || !ALPHANUMERIC_CHARS.contains(&(c as u8)) {
                        return Err(Error::InvalidCharacter(c));
                    }
                }
            }
            Segment::Byte(_) => {}
            Segment::Kanji(bytes) => {
                if bytes.len() % 2 != 0 {
                    return Err(Error::InvalidInput(
                        "kanji input must be Shift JIS double-byte pairs".to_string(),
                    ));
                }
                for pair in bytes.chunks_exact(2) {
                    let code = u16::from_be_bytes([pair[0], pair[1]]);
                    if !matches!(code, 0x8140..=0x9FFC | 0xE040..=0xEBBF) {
                        return Err(Error::InvalidInput(format!(
                            "kanji pair 0x{code:04X} is outside the Shift JIS ranges"
                        )));
                    }
                }
            }
            Segment::Hanzi(bytes) => {
                if bytes.len() % 2 != 0 {
                    return Err(Error::InvalidInput(
                        "hanzi input must be GB 2312 double-byte pairs".to_string(),
                    ));
                }
                for pair in bytes.chunks_exact(2) {
                    let code = u16::from_be_bytes([pair[0], pair[1]]);
                    if !matches!(code, 0xA1A1..=0xAAFE | 0xB0A1..=0xF7FE) {
                        return Err(Error::InvalidInput(format!(
                            "hanzi pair 0x{code:04X} is outside the GB 2312 ranges"
                        )));
                    }
                }
            }
        }
        Ok(())
    }

    /// The number of bits this segment occupies in a QR Code of `version`,
    /// including its mode indicator and character count indicator.
    pub(crate) fn bit_len(&self, version: u8) -> usize {
        let mode = self.mode();
        let mut bits = 4 + usize::from(mode.char_count_bits(version));
        if mode == Mode::Hanzi {
            bits += 4; // GB 2312 subset indicator
        }
        bits + self.data_bit_len()
    }

    pub(crate) fn data_bit_len(&self) -> usize {
        match self {
            Segment::Numeric(s) => {
                let n = s.len();
                (n / 3) * 10
                    + match n % 3 {
                        1 => 4,
                        2 => 7,
                        _ => 0,
                    }
            }
            Segment::Alphanumeric(s) => (s.len() / 2) * 11 + (s.len() % 2) * 6,
            Segment::Byte(b) => b.len() * 8,
            Segment::Kanji(b) | Segment::Hanzi(b) => (b.len() / 2) * 13,
        }
    }

    /// Writes the mode indicator, character count and data bits into `buf`.
    pub(crate) fn write(&self, buf: &mut BitBuffer, version: u8) -> Result<(), Error> {
        self.validate()?;
        let mode = self.mode();
        buf.push(u32::from(mode.indicator()), 4);
        if mode == Mode::Hanzi {
            buf.push(1, 4); // GB 2312 subset
        }
        buf.push(self.char_count() as u32, mode.char_count_bits(version));
        self.write_data_bits(buf);
        Ok(())
    }

    /// Writes only the segment's data bits (no mode indicator or character
    /// count): the payload encoding shared with the Micro QR lane.
    pub(crate) fn write_data_bits(&self, buf: &mut BitBuffer) {
        match self {
            Segment::Numeric(s) => write_numeric(buf, s),
            Segment::Alphanumeric(s) => write_alphanumeric(buf, s),
            Segment::Byte(bytes) => {
                for &b in bytes {
                    buf.push(u32::from(b), 8);
                }
            }
            Segment::Kanji(bytes) => write_kanji(buf, bytes),
            Segment::Hanzi(bytes) => write_hanzi(buf, bytes),
        }
    }
}

fn write_numeric(buf: &mut BitBuffer, digits: &str) {
    for chunk in digits.as_bytes().chunks(3) {
        let mut value = 0u32;
        for &b in chunk {
            value = value * 10 + u32::from(b - b'0');
        }
        let width = match chunk.len() {
            3 => 10,
            2 => 7,
            _ => 4,
        };
        buf.push(value, width);
    }
}

fn write_alphanumeric(buf: &mut BitBuffer, text: &str) {
    let bytes = text.as_bytes();
    for chunk in bytes.chunks(2) {
        let first = u32::from(alphanumeric_value(chunk[0]));
        if chunk.len() == 2 {
            let second = u32::from(alphanumeric_value(chunk[1]));
            buf.push(first * 45 + second, 11);
        } else {
            buf.push(first, 6);
        }
    }
}

fn alphanumeric_value(b: u8) -> u8 {
    ALPHANUMERIC_CHARS
        .iter()
        .position(|&c| c == b)
        .expect("validated alphanumeric character") as u8
}

fn write_kanji(buf: &mut BitBuffer, bytes: &[u8]) {
    for pair in bytes.chunks_exact(2) {
        let code = u16::from_be_bytes([pair[0], pair[1]]);
        let offset = if code <= 0x9FFC { 0x8140 } else { 0xC140 };
        let value = u32::from(code - offset);
        let encoded = (value >> 8) * 0xC0 + (value & 0xFF);
        buf.push(encoded, 13);
    }
}

fn write_hanzi(buf: &mut BitBuffer, bytes: &[u8]) {
    for pair in bytes.chunks_exact(2) {
        let code = u16::from_be_bytes([pair[0], pair[1]]);
        let offset = if code <= 0xAAFE { 0xA1A1 } else { 0xA6A1 };
        let value = u32::from(code - offset);
        let encoded = (value >> 8) * 0x60 + (value & 0xFF);
        buf.push(encoded, 13);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_selects_the_most_compact_mode() {
        assert_eq!(Segment::auto("12345"), Segment::Numeric("12345".into()));
        assert_eq!(
            Segment::auto("HELLO WORLD"),
            Segment::Alphanumeric("HELLO WORLD".into())
        );
        assert_eq!(
            Segment::auto("hello, world"),
            Segment::Byte(b"hello, world".to_vec())
        );
        assert_eq!(Segment::auto(""), Segment::Byte(Vec::new()));
    }

    #[test]
    fn numeric_encoding_splits_in_threes() {
        let mut buf = BitBuffer::new();
        Segment::Numeric("012".into()).write(&mut buf, 1).unwrap();
        // mode(4) + count(10) + 12 (10 bits)
        assert_eq!(buf.len(), 4 + 10 + 10);
        let bits = buf.to_bytes();
        // 0001 0000000011 0000001100 → 00010000 00001100 00001100
        assert_eq!(bits, vec![0b0001_0000, 0b0000_1100, 0b0000_1100]);
    }

    #[test]
    fn kanji_pairs_convert_to_13_bits() {
        let mut buf = BitBuffer::new();
        // 0x935F is a Shift JIS kanji (点 is 0x935F in Shift JIS).
        Segment::Kanji(vec![0x93, 0x5F]).write(&mut buf, 1).unwrap();
        assert_eq!(buf.len(), 4 + 8 + 13);
    }

    #[test]
    fn invalid_kanji_pair_is_rejected() {
        assert!(Segment::Kanji(vec![0x00, 0x00]).validate().is_err());
        assert!(Segment::Kanji(vec![0x93]).validate().is_err());
    }
}
