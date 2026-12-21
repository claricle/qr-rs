//! The super-model projections: the eikomatrix matrix-symbol projection
//! (`ToMatrix` / `FromMatrix`) and the eikogram Drawing / eikopixel Surface
//! routing of the QR SVG and PNG projections.

use eikogram::{FromDrawing, ToDrawing};
use eikomatrix::{FromMatrix, ToMatrix};
use eikomatrix_qr::{
    encode, encode_micro, encode_rmqr, from_drawing, from_surface, to_drawing, to_surface,
    ModuleShape, PngOptions, QrMatrix, SvgOptions,
};
use eikopixel::{FromSurface, ToSurface};

#[test]
fn qr_round_trips_through_the_matrix_super_model() {
    let qr = encode("HELLO WORLD").unwrap();
    let matrix = qr.to_matrix().unwrap();
    assert_eq!(matrix.width, qr.width());
    assert_eq!(matrix.height, qr.height());
    assert_eq!(matrix.quiet_zone, qr.quiet_zone());
    assert_eq!(QrMatrix::from_matrix(&matrix).unwrap(), qr);
}

#[test]
fn drawing_projection_round_trips_for_every_module_shape() {
    let qr = encode("HELLO WORLD").unwrap();
    for shape in [ModuleShape::Square, ModuleShape::Rounded, ModuleShape::Dot] {
        let options = SvgOptions {
            shape,
            ..SvgOptions::default()
        };
        let drawing = to_drawing(&qr, &options).unwrap();
        let back = from_drawing(&drawing).unwrap();
        assert_eq!(back, qr, "{shape:?}");
    }
    let drawing = qr.to_drawing().unwrap();
    assert_eq!(QrMatrix::from_drawing(&drawing).unwrap(), qr);
}

#[test]
fn surface_projection_round_trips() {
    let qr = encode("https://example.org").unwrap();
    let surface = to_surface(&qr, &PngOptions::default()).unwrap();
    let extent = (qr.width() + 2 * usize::from(qr.quiet_zone())) * 4;
    assert_eq!(
        (surface.width as usize, surface.height as usize),
        (extent, extent)
    );
    assert_eq!(from_surface(&surface).unwrap(), qr);
    assert_eq!(
        QrMatrix::from_surface(&qr.to_surface().unwrap()).unwrap(),
        qr
    );
}

#[test]
fn micro_and_rmqr_round_trip_through_drawing_and_surface() {
    let micro = encode_micro("12345").unwrap();
    let drawing = to_drawing(&micro, &SvgOptions::default()).unwrap();
    assert_eq!(from_drawing(&drawing).unwrap(), micro);
    let surface = to_surface(&micro, &PngOptions::default()).unwrap();
    assert_eq!(from_surface(&surface).unwrap(), micro);

    let rmqr = encode_rmqr("EIKOMATRIX").unwrap();
    let drawing = to_drawing(&rmqr, &SvgOptions::default()).unwrap();
    assert_eq!(from_drawing(&drawing).unwrap(), rmqr);
    let surface = to_surface(&rmqr, &PngOptions::default()).unwrap();
    assert_eq!(from_surface(&surface).unwrap(), rmqr);
}

#[test]
fn invalid_colour_is_a_loud_loss() {
    let qr = encode("COLOUR").unwrap();
    let error = to_drawing(
        &qr,
        &SvgOptions {
            dark: "blue".to_string(),
            ..SvgOptions::default()
        },
    )
    .expect_err("named colours are not hexadecimal");
    assert_eq!(error.entries()[0].code, "invalid-colour");
}

#[test]
fn from_surface_rejects_a_blank_surface() {
    let surface = eikopixel::Surface::from_rgba8(4, 4, vec![255; 4 * 4 * 4]).unwrap();
    let error = from_surface(&surface).expect_err("a blank surface holds no symbol");
    assert_eq!(error.entries()[0].code, "empty-surface");
}
