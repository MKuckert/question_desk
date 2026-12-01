//! Command-line flags that answer without opening the window.

use std::process::Command;

#[test]
fn version_flag_prints_name_and_version_without_opening_the_window() {
    let output = Command::new(env!("CARGO_BIN_EXE_question-desk"))
        .arg("--version")
        .output()
        .expect("run question-desk --version");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("question-desk {}\n", env!("CARGO_PKG_VERSION"))
    );
}
