//! QR code (ISO/IEC 18004) model and encoder.
//!
//! The crate is a clean-room implementation: a [`QrMatrix`] model, a
//! segment / error-correction / mask encoder, and SVG and PNG projections.
//! The [`eikomatrix`] module projects the model to and from the format-free
//! `eikomatrix::Matrix` super-model (`ToMatrix` / `FromMatrix`).
//!
//! ```
//! use eikomatrix_qr::{encode, to_png, to_svg, PngOptions, SvgOptions};
//!
//! let matrix = encode("https://example.org").unwrap();
//! let svg = to_svg(&matrix, &SvgOptions::default());
//! let png = to_png(&matrix, &PngOptions::default());
//! assert!(svg.starts_with("<svg"));
//! assert!(png.starts_with(b"\x89PNG"));
//! ```

mod bits;
pub mod decode;
pub mod ec;
pub mod eikomatrix;
pub mod encoder;
pub mod error;
pub mod header;
mod mask;
pub mod matrix;
pub mod micro;
pub mod png;
mod reed_solomon;
pub mod rmqr;
mod rmqr_tables;
pub mod segment;
pub mod svg;
mod tables;

pub use decode::{decode, DecodeError, Decoded, DecodedSegment};
pub use ec::EcLevel;
pub use encoder::{encode, encode_segments, encode_structured, encode_with, EncodeOptions};
pub use error::Error;
pub use header::{ApplicationIndicator, Fnc1, StructuredAppend};
pub use matrix::{QrMatrix, SymbolKind};
pub use micro::{encode_micro, encode_micro_segments, encode_micro_with, MicroOptions};
pub use png::{from_surface, to_png, to_surface, PngOptions};
pub use rmqr::{encode_rmqr, encode_rmqr_segments, encode_rmqr_with, RmqrOptions, RmqrSize};
pub use segment::{Mode, Segment};
pub use svg::{from_drawing, to_drawing, to_svg, ModuleShape, SvgOptions};
