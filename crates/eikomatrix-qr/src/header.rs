//! Header constructs shared by the QR Code symbol families: the FNC1 mode
//! (ISO/IEC 18004 §7.4.8) and the Structured Append header (§8).

use std::fmt;

use crate::error::Error;

/// The FNC1 mode of a QR Code symbol.
///
/// FNC1 mode is not available in Micro QR Code symbols. In rMQR symbols the
/// same first/second position distinction uses the 3-bit mode indicator table
/// of ISO/IEC 23941.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fnc1 {
    /// FNC1 in first position: the data is formatted according to the GS1
    /// Application Identifiers specification. In Alphanumeric mode a single
    /// `%` represents the FNC1 separator and a literal `%` is encoded as
    /// `%%`; in Byte mode the separator is the GS character (0x1D).
    FirstPosition,
    /// FNC1 in second position: the data is formatted according to an AIM
    /// application specification identified by the application indicator.
    SecondPosition(ApplicationIndicator),
}

impl Fnc1 {
    /// The mode indicator (4 bits for QR Code, 3 bits for rMQR).
    pub(crate) const fn indicator(self, width: u8) -> u8 {
        match self {
            // 0101 (QR) and 101 (rMQR) have the same numeric value.
            Fnc1::FirstPosition => 0b101,
            Fnc1::SecondPosition(_) => {
                if width == 4 {
                    0b1001
                } else {
                    0b110
                }
            }
        }
    }

    /// The 8-bit Application Indicator of FNC1 in second position, if any.
    pub(crate) fn application_indicator(self) -> Result<Option<ApplicationIndicator>, Error> {
        match self {
            Fnc1::FirstPosition => Ok(None),
            Fnc1::SecondPosition(indicator) => {
                indicator.to_byte()?;
                Ok(Some(indicator))
            }
        }
    }
}

/// The Application Indicator of FNC1 in second position (ISO/IEC 18004
/// §7.4.8.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ApplicationIndicator {
    /// A two-digit number 00–99, encoded directly as its numeric value
    /// (0–99).
    Digits(u8),
    /// A single ASCII letter A–Z or a–z, encoded as its ASCII value + 100
    /// (165–190 or 197–222).
    Letter(char),
}

impl ApplicationIndicator {
    /// The 8-bit codeword value of the Application Indicator.
    pub fn to_byte(self) -> Result<u8, Error> {
        match self {
            ApplicationIndicator::Digits(value) if value <= 99 => Ok(value),
            ApplicationIndicator::Digits(value) => Err(Error::InvalidApplicationIndicator(
                format!("two-digit application indicator {value} is outside 00-99"),
            )),
            ApplicationIndicator::Letter(c) if c.is_ascii_alphabetic() => Ok((c as u8) + 100),
            ApplicationIndicator::Letter(c) => Err(Error::InvalidApplicationIndicator(format!(
                "application indicator {c:?} is not an ASCII letter A-Z or a-z"
            ))),
        }
    }

    /// Decodes an 8-bit Application Indicator codeword. Reserved values
    /// (100–164, 191–196 and 223–255) return `None`.
    #[must_use]
    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0..=99 => Some(ApplicationIndicator::Digits(byte)),
            165..=190 | 197..=222 => Some(ApplicationIndicator::Letter(char::from(byte - 100))),
            _ => None,
        }
    }

    /// The one or two characters a decoder transmits for this indicator:
    /// the two digits (with a leading zero when needed) or the letter.
    #[must_use]
    pub fn text(self) -> String {
        match self {
            ApplicationIndicator::Digits(value) => format!("{value:02}"),
            ApplicationIndicator::Letter(c) => c.to_string(),
        }
    }
}

impl fmt::Display for ApplicationIndicator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApplicationIndicator::Digits(value) => write!(f, "{value:02}"),
            ApplicationIndicator::Letter(c) => write!(f, "{c}"),
        }
    }
}

/// The Structured Append header (ISO/IEC 18004 §8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StructuredAppend {
    /// Zero-based position of this symbol in the sequence (0–15).
    pub index: u8,
    /// Total number of symbols in the sequence (1–16).
    pub total: u8,
    /// XOR parity of all bytes of the complete message.
    pub parity: u8,
}

impl StructuredAppend {
    /// Validates the header fields.
    pub fn validate(&self) -> Result<(), Error> {
        if !(1..=16).contains(&self.total) {
            return Err(Error::InvalidStructuredAppendCount(self.total));
        }
        if self.index >= self.total {
            return Err(Error::InvalidOption(format!(
                "structured append index {} is outside 0..{}",
                self.index,
                self.total - 1
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn application_indicator_round_trips() {
        for value in 0..=99u8 {
            let indicator = ApplicationIndicator::Digits(value);
            assert_eq!(indicator.to_byte().unwrap(), value);
            assert_eq!(ApplicationIndicator::from_byte(value), Some(indicator));
            assert_eq!(indicator.text().len(), 2);
        }
        for c in ('A'..='Z').chain('a'..='z') {
            let indicator = ApplicationIndicator::Letter(c);
            let byte = indicator.to_byte().unwrap();
            assert_eq!(byte, (c as u8) + 100);
            assert_eq!(ApplicationIndicator::from_byte(byte), Some(indicator));
            assert_eq!(indicator.text(), c.to_string());
        }
        assert_eq!(ApplicationIndicator::Digits(5).text(), "05");
        assert_eq!(ApplicationIndicator::Digits(37).text(), "37");
    }

    #[test]
    fn reserved_indicators_are_rejected() {
        assert!(ApplicationIndicator::Digits(100).to_byte().is_err());
        assert!(ApplicationIndicator::Letter('0').to_byte().is_err());
        for byte in [100, 164, 191, 196, 223, 255] {
            assert_eq!(ApplicationIndicator::from_byte(byte), None);
        }
    }

    #[test]
    fn structured_append_validates_its_range() {
        assert!(StructuredAppend {
            index: 0,
            total: 1,
            parity: 0
        }
        .validate()
        .is_ok());
        assert!(StructuredAppend {
            index: 1,
            total: 1,
            parity: 0
        }
        .validate()
        .is_err());
        assert!(StructuredAppend {
            index: 0,
            total: 17,
            parity: 0
        }
        .validate()
        .is_err());
    }
}
