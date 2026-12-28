// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The command line as a user meets it.

use std::process::Command;

fn plantgate(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_plantgate"))
        .args(args)
        .output()
        .expect("plantgate runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn version_names_the_program() {
    let (code, out, _) = plantgate(&["--version"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("plantgate "));
}

#[test]
fn unknown_command_fails_with_a_hint() {
    let (code, _, err) = plantgate(&["nonsense"]);
    assert_eq!(code, 2);
    assert!(err.contains("hint:"));
}
