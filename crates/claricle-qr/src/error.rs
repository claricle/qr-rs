use std::fmt;

/// Errors returned by QR encoding and projection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The data does not fit into the requested (or largest) version.
    DataTooLong,
    /// The requested version is outside the valid range for the symbol family.
    InvalidVersion(u8),
    /// The requested mask is outside the valid range.
    InvalidMask(u8),
    /// An invalid character for the segment's mode.
    InvalidCharacter(char),
    /// The input bytes are not valid for the mode (e.g. Kanji pairs).
    InvalidInput(String),
    /// The requested ECI assignment number is out of range.
    InvalidEci(u32),
    /// The structured append symbol count is outside 1..=16.
    InvalidStructuredAppendCount(u8),
    /// The FNC1 application indicator is not a two-digit number 00–99 or an
    /// ASCII letter A–Z / a–z.
    InvalidApplicationIndicator(String),
    /// Invalid option value.
    InvalidOption(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::DataTooLong => write!(f, "data does not fit into the symbol"),
            Error::InvalidVersion(v) => write!(f, "invalid version {v}"),
            Error::InvalidMask(m) => write!(f, "invalid mask {m}"),
            Error::InvalidCharacter(c) => write!(f, "invalid character {c:?} for the mode"),
            Error::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Error::InvalidEci(n) => write!(f, "invalid ECI assignment number {n}"),
            Error::InvalidStructuredAppendCount(n) => {
                write!(f, "structured append symbol count {n} is outside 1..=16")
            }
            Error::InvalidApplicationIndicator(msg) => {
                write!(f, "invalid application indicator: {msg}")
            }
            Error::InvalidOption(msg) => write!(f, "invalid option: {msg}"),
        }
    }
}

impl std::error::Error for Error {}
