//! The eikomatrix projection: the QR model <-> Eikomatrix Matrix Symbol Model
//! conversion (the `eikomatrix.rs` projection of `eikomatrix-qr`).
//!
//! [`ToMatrix`] drops the symbology metadata and keeps the format-free
//! matrix (the module grid plus its quiet zone). [`FromMatrix`] rebuilds the
//! full [`QrMatrix`] from the bare grid: the symbol family and version follow
//! from the grid dimensions, and the error-correction level and mask pattern
//! are read back from the grid's format information (and, for versions 7–40,
//! its version information).

use eikomatrix::{FromMatrix, LossReport, Matrix, ToMatrix};

use crate::decode::{
    read_micro_format_info, read_qr_format_info, read_qr_version_info, read_rmqr_format_info,
};
use crate::matrix::{QrMatrix, SymbolKind};
use crate::rmqr_tables::RMQR_SPECS;

impl ToMatrix for QrMatrix {
    fn to_matrix(&self) -> Result<Matrix, LossReport> {
        Matrix::new(
            self.width(),
            self.height(),
            self.modules().to_vec(),
            self.quiet_zone(),
        )
    }
}

impl FromMatrix for QrMatrix {
    fn from_matrix(matrix: &Matrix) -> Result<Self, LossReport> {
        let width = matrix.width;
        let height = matrix.height;
        let modules = matrix.modules.as_slice();

        let (kind, version, ec_level, mask, expected_quiet_zone) = if width == height
            && (21..=177).contains(&width)
            && (width - 17) % 4 == 0
        {
            let version = ((width - 17) / 4) as u8;
            if version >= 7 {
                match read_qr_version_info(modules, width) {
                    Some(stored) if stored == version => {}
                    _ => {
                        return Err(LossReport::loss(
                            "version-info",
                            format!(
                                "QR version {version} grid carries no matching version information"
                            ),
                        ))
                    }
                }
            }
            let (ec_level, mask) = read_qr_format_info(modules, width).ok_or_else(|| {
                LossReport::loss(
                    "format-info",
                    format!("QR {width}x{width} grid carries unreadable format information"),
                )
            })?;
            (SymbolKind::Qr, version, Some(ec_level), mask, 4)
        } else if width == height && matches!(width, 11 | 13 | 15 | 17) {
            let size_version = ((width - 9) / 2) as u8;
            let (version, ec_level, mask) =
                read_micro_format_info(modules, width).ok_or_else(|| {
                    LossReport::loss(
                        "format-info",
                        format!(
                            "Micro QR {width}x{width} grid carries unreadable format information"
                        ),
                    )
                })?;
            if version != size_version {
                return Err(LossReport::loss(
                    "version-info",
                    format!("Micro QR {width}x{width} grid carries version M{version} information"),
                ));
            }
            (SymbolKind::MicroQr, version, ec_level, mask, 2)
        } else if let Some(spec) = RMQR_SPECS
            .iter()
            .find(|spec| usize::from(spec.width) == width && usize::from(spec.height) == height)
        {
            let (ec_level, indicator) = read_rmqr_format_info(modules, spec).ok_or_else(|| {
                LossReport::loss(
                    "format-info",
                    format!("rMQR {width}x{height} grid carries unreadable format information"),
                )
            })?;
            if indicator != spec.indicator {
                return Err(LossReport::loss(
                    "version-info",
                    format!("rMQR {width}x{height} grid carries indicator {indicator} information"),
                ));
            }
            (SymbolKind::Rmqr, spec.indicator, Some(ec_level), 0, 2)
        } else {
            return Err(LossReport::loss(
                "invalid-matrix",
                format!("grid {width}x{height} matches no supported QR symbol family"),
            ));
        };

        if matrix.quiet_zone != expected_quiet_zone {
            return Err(LossReport::loss(
                "quiet-zone",
                format!(
                    "quiet zone {} cannot be carried by a {} symbol (expected {expected_quiet_zone})",
                    matrix.quiet_zone,
                    kind_name(kind)
                ),
            ));
        }

        Ok(QrMatrix::new(
            kind,
            version,
            ec_level,
            mask,
            width,
            height,
            modules.to_vec(),
        ))
    }
}

fn kind_name(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Qr => "QR Code",
        SymbolKind::MicroQr => "Micro QR Code",
        SymbolKind::Rmqr => "rMQR",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ec::EcLevel;
    use crate::encoder::{encode, encode_with, EncodeOptions};
    use crate::micro::encode_micro;
    use crate::rmqr::{encode_rmqr, encode_rmqr_with, RmqrOptions, RmqrSize};

    #[test]
    fn qr_projects_to_a_faithful_matrix_and_back() {
        let qr = encode("https://example.org/eikomatrix").unwrap();
        let matrix = qr.to_matrix().unwrap();
        assert_eq!(matrix.width, qr.width());
        assert_eq!(matrix.height, qr.height());
        assert_eq!(matrix.modules, qr.modules());
        assert_eq!(matrix.quiet_zone, qr.quiet_zone());

        let rebuilt = QrMatrix::from_matrix(&matrix).unwrap();
        assert_eq!(rebuilt, qr);
        assert_eq!(rebuilt.kind(), SymbolKind::Qr);
    }

    #[test]
    fn qr_projects_its_error_correction_and_mask_metadata() {
        let options = EncodeOptions {
            ec_level: EcLevel::H,
            mask: Some(3),
            ..EncodeOptions::default()
        };
        let qr = encode_with("MASK 3, LEVEL H", &options).unwrap();
        let rebuilt = QrMatrix::from_matrix(&qr.to_matrix().unwrap()).unwrap();
        assert_eq!(rebuilt.ec_level(), Some(EcLevel::H));
        assert_eq!(rebuilt.mask(), 3);
        assert_eq!(rebuilt, qr);
    }

    #[test]
    fn qr_version_seven_and_above_round_trips_through_the_matrix() {
        let payload = "A".repeat(400);
        let qr = encode(&payload).unwrap();
        assert!(
            qr.version() >= 7,
            "payload forces a version with version info"
        );
        let matrix = qr.to_matrix().unwrap();
        let rebuilt = QrMatrix::from_matrix(&matrix).unwrap();
        assert_eq!(rebuilt.version(), qr.version());
        assert_eq!(rebuilt, qr);
    }

    #[test]
    fn micro_qr_projects_to_a_faithful_matrix_and_back() {
        let micro = encode_micro("12345").unwrap();
        let matrix = micro.to_matrix().unwrap();
        assert_eq!(matrix.quiet_zone, 2);

        let rebuilt = QrMatrix::from_matrix(&matrix).unwrap();
        assert_eq!(rebuilt, micro);
        assert_eq!(rebuilt.kind(), SymbolKind::MicroQr);
    }

    #[test]
    fn rmqr_projects_to_a_faithful_matrix_and_back() {
        let rmqr = encode_rmqr("EIKOMATRIX").unwrap();
        let matrix = rmqr.to_matrix().unwrap();
        let rebuilt = QrMatrix::from_matrix(&matrix).unwrap();
        assert_eq!(rebuilt, rmqr);
        assert_eq!(rebuilt.kind(), SymbolKind::Rmqr);

        let sized = encode_rmqr_with(
            "R7x43",
            &RmqrOptions {
                size: RmqrSize::from_dimensions(7, 43),
                ..RmqrOptions::default()
            },
        )
        .unwrap();
        let rebuilt = QrMatrix::from_matrix(&sized.to_matrix().unwrap()).unwrap();
        assert_eq!(rebuilt, sized);
    }

    #[test]
    fn from_matrix_rejects_an_unknown_grid_and_a_foreign_quiet_zone() {
        let error = QrMatrix::from_matrix(&Matrix::new(5, 5, vec![false; 25], 4).unwrap())
            .expect_err("no QR family has a 5x5 symbol");
        assert_eq!(error.entries()[0].code, "invalid-matrix");

        let qr = encode("QUIET").unwrap();
        let mut matrix = qr.to_matrix().unwrap();
        matrix.quiet_zone = 9;
        let error = QrMatrix::from_matrix(&matrix).expect_err("quiet zone mismatch is loud");
        assert_eq!(error.entries()[0].code, "quiet-zone");
    }
}
