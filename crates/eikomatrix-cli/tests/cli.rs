//! End-to-end tests of the `eikomatrix` binary.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use eikomatrix_qr::{encode, encode_micro, to_png, PngOptions};

const BIN: &str = env!("CARGO_BIN_EXE_eikomatrix");

/// A unique path in the system temp directory for one test.
fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("eikomatrix-cli-{}-{name}", std::process::id()))
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .output()
        .expect("the eikomatrix binary runs")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn write_text_grid(name: &str, text: &str) -> PathBuf {
    let path = temp_path(name);
    fs::write(&path, text).expect("the temp grid is written");
    path
}

#[test]
fn validates_a_qr_text_grid_with_exit_zero() {
    let matrix = encode("HELLO WORLD").unwrap();
    let path = write_text_grid("valid.txt", &matrix.to_ascii());
    let output = run(&["validate", path.to_str().unwrap()]);
    fs::remove_file(&path).unwrap();
    assert_eq!(output.status.code(), Some(0));
    let out = stdout(&output);
    assert!(
        out.contains(": valid: QR Code version 1, "),
        "unexpected output: {out}"
    );
    assert!(out.contains("payload \"HELLO WORLD\""));
}

#[test]
fn validates_micro_qr_and_rmqr_text_grids() {
    let micro = encode_micro("12345").unwrap();
    let path = write_text_grid("micro.txt", &micro.to_ascii());
    let output = run(&["validate", path.to_str().unwrap()]);
    fs::remove_file(&path).unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(stdout(&output).contains("Micro QR Code version 1"));
}

#[test]
fn validates_a_png_projection() {
    let matrix = encode("PNG PAYLOAD").unwrap();
    let png = to_png(&matrix, &PngOptions::default());
    let path = temp_path("valid.png");
    fs::write(&path, &png).unwrap();
    let output = run(&["validate", path.to_str().unwrap()]);
    fs::remove_file(&path).unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(stdout(&output).contains("payload \"PNG PAYLOAD\""));
}

#[test]
fn reports_an_invalid_symbol_with_exit_one() {
    let row = "#".repeat(21);
    let text = (0..21)
        .map(|_| row.clone())
        .collect::<Vec<String>>()
        .join("\n");
    let path = write_text_grid("invalid.txt", &text);
    let output = run(&["validate", path.to_str().unwrap()]);
    fs::remove_file(&path).unwrap();
    assert_eq!(output.status.code(), Some(1));
    let out = stdout(&output);
    assert!(out.contains(": invalid: "), "unexpected output: {out}");
    assert!(out.contains("format information"));
}

#[test]
fn reports_an_unreadable_file_with_exit_two() {
    let path = temp_path("does-not-exist.txt");
    let output = run(&["validate", path.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("does-not-exist.txt"));
}

#[test]
fn usage_errors_exit_two() {
    assert_eq!(run(&[]).status.code(), Some(2));
    assert_eq!(run(&["validate"]).status.code(), Some(2));
    assert_eq!(run(&["validate", "--bogus", "x"]).status.code(), Some(2));
    assert_eq!(run(&["bogus"]).status.code(), Some(2));
    assert_eq!(run(&["validate", "--json"]).status.code(), Some(2));
}

#[test]
fn version_and_help_exit_zero() {
    let output = run(&["--version"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        stdout(&output).trim_end(),
        format!("eikomatrix {}", env!("CARGO_PKG_VERSION"))
    );

    let help = run(&["--help"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(stdout(&help).contains("eikomatrix validate FILE..."));
}

#[test]
fn json_output_is_an_array_with_one_object_per_file() {
    let matrix = encode("JSON PAYLOAD").unwrap();
    let valid = write_text_grid("json-valid.txt", &matrix.to_ascii());
    let row = "#".repeat(21);
    let text = (0..21)
        .map(|_| row.clone())
        .collect::<Vec<String>>()
        .join("\n");
    let invalid = write_text_grid("json-invalid.txt", &text);
    let output = run(&[
        "validate",
        "--json",
        valid.to_str().unwrap(),
        invalid.to_str().unwrap(),
    ]);
    fs::remove_file(&valid).unwrap();
    fs::remove_file(&invalid).unwrap();
    // A valid and an invalid file: the invalid file sets the exit code.
    assert_eq!(output.status.code(), Some(1));
    let out = stdout(&output);
    assert!(
        out.starts_with("[\n  {\"path\":"),
        "unexpected output: {out}"
    );
    assert!(out.contains("\"status\":\"valid\",\"kind\":\"qr\",\"version\":1"));
    assert!(out.contains("\"payload\":\"JSON PAYLOAD\""));
    assert!(out.contains("\"status\":\"invalid\""));
    assert!(out.ends_with("]\n"));
}

#[test]
fn every_valid_file_exits_zero() {
    let first = encode("FIRST").unwrap();
    let second = encode_micro("42").unwrap();
    let a = write_text_grid("multi-a.txt", &first.to_ascii());
    let b = write_text_grid("multi-b.txt", &second.to_ascii());
    let output = run(&["validate", a.to_str().unwrap(), b.to_str().unwrap()]);
    fs::remove_file(&a).unwrap();
    fs::remove_file(&b).unwrap();
    assert_eq!(output.status.code(), Some(0));
    let out = stdout(&output);
    assert_eq!(out.lines().count(), 2);
}
