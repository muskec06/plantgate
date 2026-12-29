// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl render` as a user sees it.

use std::path::{Path, PathBuf};
use std::process::Command;

fn render(args: &[&str]) -> (Option<i32>, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut command = Command::new(env!("CARGO_BIN_EXE_stationowl"));
    let out = command
        .current_dir(root)
        .arg("render")
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn one_file_per_screen_with_the_values_of_a_scenario() {
    let folder: PathBuf = std::env::temp_dir().join(format!("stationowl-r{}", std::process::id()));
    let scenario = "examples/hydraulic-unit/pump-fault.scenario";
    let plant = ["examples/hydraulic-unit", "--out", folder.to_str().unwrap()];
    let (code, text) = render(&[&plant[..], &["--at", "310", "--scenario", scenario]].concat());
    assert_eq!(code, Some(0));
    assert!(text.starts_with("ok: 3 screens in "));
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    let drawn = read("HPU.svg");
    std::fs::read_to_string(folder.join("TUR.svg")).unwrap();
    assert!(read("plant-overview.svg").contains("Small hydro turbine"));
    std::fs::remove_dir_all(&folder).unwrap();
    // the main pump has tripped at 300 s
    assert!(drawn.contains(">fault</text>"));
    assert!(drawn.contains("class=\"alarm high\""));
}

#[test]
fn text_quality_and_wrong_options() {
    let (code, text) = render(&["examples/pump-station", "--quality"]);
    assert_eq!(code, Some(0));
    assert!(text.starts_with("PS: 0 faults, 0 crossings"));
    let (code, text) = render(&["examples/solar-small", "--text", "--screen", "GRID"]);
    assert_eq!(code, Some(0));
    assert!(text.starts_with("screen GRID \"Grid connection\""));
    assert_eq!(
        render(&["examples/pump-station", "--screen", "X"]).0,
        Some(2)
    );
    assert_eq!(render(&["examples/pump-station", "--at", "-1"]).0, Some(2));
    assert_eq!(
        render(&["examples/pump-station", "--scenario", "x"]).0,
        Some(2)
    );
}
