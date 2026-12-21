//! Projection tests: SVG structure and PNG chunk/geometry correctness.

use eikomatrix_qr::{encode, to_png, to_svg, ModuleShape, PngOptions, SvgOptions};

#[test]
fn svg_has_the_expected_geometry_and_quiet_zone() {
    let matrix = encode("HELLO WORLD").unwrap();
    assert_eq!(matrix.width(), 21);
    let svg = to_svg(&matrix, &SvgOptions::default());
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.contains("viewBox=\"0 0 29 29\""));
    assert!(svg.contains("width=\"32mm\" height=\"32mm\""));
    assert!(svg.contains("fill=\"#000000\""));
    assert!(svg.contains("fill=\"#ffffff\""));

    let borderless = to_svg(
        &matrix,
        &SvgOptions {
            border: Some(0),
            ..SvgOptions::default()
        },
    );
    assert!(borderless.contains("viewBox=\"0 0 21 21\""));
}

#[test]
fn svg_module_shapes_switch_primitive() {
    let matrix = encode("HELLO WORLD").unwrap();
    let rounded = to_svg(
        &matrix,
        &SvgOptions {
            shape: ModuleShape::Rounded,
            ..SvgOptions::default()
        },
    );
    assert!(rounded.contains("<rect x="));
    let dot = to_svg(
        &matrix,
        &SvgOptions {
            shape: ModuleShape::Dot,
            ..SvgOptions::default()
        },
    );
    assert!(dot.contains("<circle cx="));
}

#[test]
fn png_has_a_valid_signature_and_geometry() {
    let matrix = encode("HELLO WORLD").unwrap();
    let png = to_png(&matrix, &PngOptions::default());
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    // IHDR chunk: length(4) type(4) width(4) height(4).
    assert_eq!(&png[12..16], b"IHDR");
    let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
    // (21 modules + 2 * 4 quiet zone) * 4 px per module.
    assert_eq!((width, height), (29 * 4, 29 * 4));
    assert_eq!(png[24], 8); // bit depth
    assert_eq!(png[25], 6); // colour type RGBA
    assert!(png.ends_with(&[b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82]));
}

#[test]
fn png_options_change_scale_and_border() {
    let matrix = encode("HELLO WORLD").unwrap();
    let png = to_png(
        &matrix,
        &PngOptions {
            scale: 2,
            border: Some(1),
            ..PngOptions::default()
        },
    );
    let width = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(png[20..24].try_into().unwrap());
    assert_eq!((width, height), (23 * 2, 23 * 2));
}
