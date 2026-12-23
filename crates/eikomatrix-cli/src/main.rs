//! The `eikomatrix` command: validate matrix symbol files.
//!
//! `eikomatrix validate FILE... [--json]` decodes each file as a matrix
//! symbol (QR Code, Micro QR Code or rMQR) and reports whether it is valid.
//!
//! Exit codes: 0 every file is valid, 1 a file is not a valid symbol,
//! 2 a usage error or a file could not be read.

use std::path::Path;
use std::process::ExitCode;

use eikomatrix_cli::{render_json, text_line, validate_path, Verdict};

const USAGE: &str = "\
eikomatrix — validate matrix symbol files (QR Code, Micro QR Code, rMQR)

Usage:
  eikomatrix validate FILE... [--json]
  eikomatrix --version
  eikomatrix --help

Commands:
  validate    Decode each FILE as a matrix symbol (a module-grid text file
              or a PNG projection) and report whether it is valid
  version     Print the version

Options:
  --json      Emit the validate results as a JSON array
  -h, --help  Print this help
  -V, --version
              Print the version

Exit codes:
  0  every file is a valid matrix symbol
  1  a file is not a valid matrix symbol
  2  a usage error, or a file could not be read
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    ExitCode::from(run(&args))
}

fn run(args: &[String]) -> u8 {
    match args.first().map(String::as_str) {
        None => {
            eprintln!("eikomatrix: missing command");
            eprintln!("{USAGE}");
            2
        }
        Some("-h" | "--help" | "help") => {
            print!("{USAGE}");
            0
        }
        Some("-V" | "--version" | "version") => {
            println!("eikomatrix {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Some("validate") => validate(&args[1..]),
        Some(other) => {
            eprintln!("eikomatrix: unknown command: {other}");
            eprintln!("{USAGE}");
            2
        }
    }
}

fn validate(args: &[String]) -> u8 {
    let mut json = false;
    let mut files: Vec<&str> = Vec::new();
    let mut end_of_options = false;
    for arg in args {
        let arg = arg.as_str();
        if !end_of_options {
            match arg {
                "--" => {
                    end_of_options = true;
                    continue;
                }
                "--json" => {
                    json = true;
                    continue;
                }
                "-h" | "--help" => {
                    print!("{USAGE}");
                    return 0;
                }
                _ => {}
            }
            if arg.starts_with('-') && arg != "-" {
                eprintln!("eikomatrix: unknown option: {arg}");
                return 2;
            }
        }
        files.push(arg);
    }
    if files.is_empty() {
        eprintln!("eikomatrix: validate requires at least one FILE");
        return 2;
    }

    let items: Vec<(String, Verdict)> = files
        .iter()
        .map(|file| ((*file).to_string(), validate_path(Path::new(file))))
        .collect();

    if json {
        println!("{}", render_json(&items));
    } else {
        for (path, verdict) in &items {
            match verdict {
                Verdict::Valid(_) | Verdict::Invalid(_) => {
                    if let Some(line) = text_line(path, verdict) {
                        println!("{line}");
                    }
                }
                Verdict::Error(message) => {
                    eprintln!("eikomatrix: {path}: {message}");
                }
            }
        }
    }

    items
        .iter()
        .map(|(_, verdict)| verdict.exit_code())
        .max()
        .unwrap_or(0)
}
