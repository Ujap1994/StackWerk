//! Runs the real `stackwerk` binary.

use std::process::Command;

#[test]
fn binary_prints_its_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_stackwerk"))
        .arg("--version")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("stackwerk {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn binary_reports_usage_errors() {
    let output = Command::new(env!("CARGO_BIN_EXE_stackwerk"))
        .arg("bogus")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}
