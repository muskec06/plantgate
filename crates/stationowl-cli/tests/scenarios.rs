// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Every scenario of the examples passes and prints what `tests/golden/sim/` says.
//! `UPDATE_GOLDEN=1 cargo test -p stationowl-cli --test scenarios` rewrites those files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sim(args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_stationowl"));
    command.current_dir(root()).arg("sim").args(args);
    command.output().expect("stationowl runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Compares with a golden file, after writing it when asked to.
fn matches(golden: &Path, printed: &str) -> bool {
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(golden, printed).unwrap();
    }
    std::fs::read_to_string(golden).unwrap_or_default() == printed
}

#[test]
fn the_scenarios_of_the_examples_pass() {
    let mut seen = 0;
    let mut wrong = Vec::new();
    for folder in std::fs::read_dir(root().join("examples")).unwrap() {
        let example = folder.unwrap().file_name().into_string().unwrap();
        for file in std::fs::read_dir(root().join("examples").join(&example)).unwrap() {
            let name = file.unwrap().file_name().into_string().unwrap();
            let Some(stem) = name.strip_suffix(".scenario") else {
                continue;
            };
            seen += 1;
            let plant = format!("examples/{example}");
            let out = sim(&[&plant, "--scenario", &format!("{plant}/{name}"), "--alarms"]);
            let printed = text(&out.stdout);
            assert_eq!(out.status.code(), Some(0), "{example}/{name}\n{printed}");
            let golden = root().join(format!("tests/golden/sim/{example}-{stem}.txt"));
            if !matches(&golden, &printed) {
                wrong.push(format!("--- {example}/{name}\n{printed}"));
            }
        }
    }
    assert!(seen >= 3);
    assert!(wrong.is_empty(), "golden mismatch:\n{}", wrong.join("\n"));
}

#[test]
fn an_unmet_expectation_is_located_and_fails() {
    let file = "tests/golden/sim/unmet.scenario";
    let out = sim(&["examples/hydraulic-unit", "--scenario", file]);
    let printed = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        matches(&root().join("tests/golden/sim/unmet.txt"), &printed),
        "{printed}"
    );
}

#[test]
fn a_run_without_scenario_prints_the_asked_values() {
    let args = ["examples/pump-station", "--for", "20", "--every", "10"];
    let out = sim(&[&args[..], &["--tags", "PS/LT1,PS/V1P", "--csv"]].concat());
    assert_eq!(out.status.code(), Some(0));
    let expected = "time_s,PS/LT1,PS/V1P\n0,60.0,open\n10,60.0,open\n20,60.0,open\n";
    assert_eq!(text(&out.stdout), expected);
    assert_eq!(
        sim(&["examples/pump-station", "--tags", "X"]).status.code(),
        Some(2)
    );
    assert_eq!(
        sim(&["examples/pump-station", "--for", "x"]).status.code(),
        Some(2)
    );
    assert_eq!(
        sim(&["examples/pump-station", "--for"]).status.code(),
        Some(2)
    );
}
