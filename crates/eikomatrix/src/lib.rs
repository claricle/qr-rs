//! # eikomatrix — the Eikomatrix Matrix Symbol Model
//!
//! The format-neutral 2-D matrix-symbol super-model (eikomatrix/eikomatrix-qr#19):
//! one internal model for matrix-symbol semantics, of which symbologies are
//! encodings. QR Code is one symbology of it (the `eikomatrix-qr` format
//! model); Data Matrix, Aztec, MaxiCode and Han Xin are siblings
//! (eikomatrix/eikomatrix-qr#20). The drawing projection of a matrix symbol is
//! the Eikogram Drawing Model (`eikogram`); its raster projection is the
//! Eikogram Pixel Model (`eikopixel`).
//!
//! ## The projection contract
//!
//! Format models implement [`ToMatrix`] / [`FromMatrix`] in their own
//! `eikomatrix.rs` module, and every projection carries a [`LossReport`]
//! (faithful or loud). The hub composes `format -> matrix -> format`.
//!
//! ## What the model holds
//!
//! Format-free matrix-symbol semantics only — no QR version, error-correction
//! level, mask number, or Data Matrix size class:
//!
//! * **the module grid** — width, height, and the row-major dark/light module
//!   buffer;
//! * **the quiet zone** — the light border in modules that projections apply
//!   around the grid (it is metadata, not part of the grid).
//!
//! ## Determinism as a design property
//!
//! The parity gate compares FINAL serialized bytes, so the model carries
//! everything the projections need and nothing symbology-specific: the grid
//! is already the resolved symbol (mask applied, error correction in place),
//! and the quiet zone is a resolved module count.
//!
//! ## Boundaries
//!
//! Pure data; deterministic construction; zero symbology concepts. This crate
//! serializes nothing and performs no I/O.

pub mod matrix;
pub mod projection;

pub use matrix::Matrix;
pub use projection::{FromMatrix, LossEntry, LossReport, ToMatrix};
