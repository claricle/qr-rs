//! Dumps a QR matrix as ASCII (`#` dark, `.` light) for a simple CLI.
//!
//! Usage: qr_dump [--version N] [--ec L|M|Q|H] [--mask N] [--eci N]
//!                [--png FILE] [--svg FILE] <text>

use eikomatrix_qr::{
    encode_micro_with, encode_rmqr_with, encode_with, to_png, to_svg, EncodeOptions, MicroOptions,
    PngOptions, RmqrOptions, RmqrSize, SvgOptions,
};

fn main() {
    let mut options = EncodeOptions::default();
    let mut args = std::env::args().skip(1);
    let mut text = None;
    let mut png = None;
    let mut svg = None;
    let mut structured = None;
    let mut micro = false;
    let mut rmqr = false;
    let mut size_text: Option<String> = None;
    let mut ec_text: Option<String> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--version" => options.version = args.next().unwrap().parse().ok(),
            "--ec" => ec_text = args.next(),
            "--micro" => micro = true,
            "--rmqr" => rmqr = true,
            "--size" => size_text = args.next(),
            "--mask" => options.mask = args.next().unwrap().parse().ok(),
            "--eci" => options.eci = args.next().unwrap().parse().ok(),
            "--png" => png = args.next(),
            "--svg" => svg = args.next(),
            "--structured" => structured = args.next().and_then(|v| v.parse().ok()),
            _ => text = Some(arg),
        }
    }
    let text = text.unwrap_or_default();
    if let Some(ec) = &ec_text {
        options.ec_level = ec.parse().unwrap();
    }
    if micro {
        let micro_options = MicroOptions {
            ec_level: ec_text.as_ref().map(|_| options.ec_level),
            version: options.version,
            mask: options.mask,
        };
        let matrix = encode_micro_with(&text, &micro_options).unwrap();
        eprintln!(
            "micro version={} ec={:?} mask={} size={}",
            matrix.version(),
            matrix.ec_level(),
            matrix.mask(),
            matrix.width()
        );
        print!("{}", matrix.to_ascii());
        return;
    }
    if rmqr {
        let mut rmqr_options = RmqrOptions::default();
        if ec_text.is_some() {
            rmqr_options.ec_level = options.ec_level;
        }
        if let Some(size) = &size_text {
            let (h, w) = size.split_once('x').unwrap();
            let h: u8 = h.parse().unwrap();
            let w: u8 = w.parse().unwrap();
            rmqr_options.size = Some(RmqrSize::from_dimensions(h, w).unwrap());
        }
        let matrix = encode_rmqr_with(&text, &rmqr_options).unwrap();
        eprintln!(
            "rmqr version={} ec={:?} size={}x{}",
            matrix.version(),
            matrix.ec_level(),
            matrix.height(),
            matrix.width()
        );
        print!("{}", matrix.to_ascii());
        return;
    }
    if let Some(count) = structured {
        for symbol in eikomatrix_qr::encode_structured(&text, count, &options).unwrap() {
            eprintln!("symbol v={} mask={}", symbol.version(), symbol.mask());
            print!("{}", symbol.to_ascii());
            println!();
        }
        return;
    }
    let matrix = encode_with(&text, &options).unwrap();
    eprintln!(
        "version={} ec={:?} mask={} size={}",
        matrix.version(),
        matrix.ec_level(),
        matrix.mask(),
        matrix.width()
    );
    if let Some(path) = png {
        std::fs::write(path, to_png(&matrix, &PngOptions::default())).unwrap();
    }
    if let Some(path) = svg {
        std::fs::write(path, to_svg(&matrix, &SvgOptions::default())).unwrap();
    }
    print!("{}", matrix.to_ascii());
}
