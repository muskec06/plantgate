// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The command line as a user meets it.

use std::process::Command;

fn stationowl(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_stationowl"))
        .args(args)
        .output()
        .expect("stationowl runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn version_names_the_program() {
    let (code, out, _) = stationowl(&["--version"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("stationowl "));
}

#[test]
fn unknown_command_fails_with_a_hint() {
    let (code, _, err) = stationowl(&["nonsense"]);
    assert_eq!(code, 2);
    assert!(err.contains("hint:"));
}

fn golden(name: &str) -> String {
    format!("{}/../../tests/golden/{name}", env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn check_ends_with_one_summary_line() {
    let (code, out, _) = stationowl(&["check", &golden("lang/ok/hydraulic-unit.plant")]);
    assert_eq!(code, 0);
    let last = out.lines().last().unwrap();
    assert!(last.starts_with("ok: 1 unit, 9 equipment, 3 tags, 2 alarms"));
}

#[test]
fn check_fails_on_errors() {
    let (code, out, _) = stationowl(&["check", &golden("resolve/bad/p1005-self.plant")]);
    assert_eq!(code, 1);
    assert!(out.contains("p1005-self.plant:2:16 error P1005"));
    assert!(out.ends_with("failed: 2 errors, 0 warnings\n"));
}

#[test]
fn lists_print_as_table_and_csv() {
    let plant = golden("lang/ok/hydraulic-unit.plant");
    let (code, out, _) = stationowl(&["tags", &plant, "--csv"]);
    assert_eq!(code, 0);
    assert_eq!(out.lines().count(), 4);
    assert!(
        out.starts_with("tag,type,unit,range,owner,label,source\nHPU/PT1,pressure,bar,0..200,")
    );
    let (_, out, _) = stationowl(&["alarms", &plant]);
    assert!(out.contains("HPU/PT1/low  high      < 120 bar  Header pressure low"));
}

#[test]
fn stats_count_per_kind_and_unit() {
    let (code, out, _) = stationowl(&["stats", &golden("resolve/ok/templates.plant")]);
    assert_eq!(code, 0);
    assert!(out.contains("equipment: 11 (inverter 11)"));
    assert!(out.contains("tags: 44 (measure 44, state 0)"));
}

#[test]
fn a_plant_with_errors_gives_no_list() {
    let (code, out, err) = stationowl(&["tags", &golden("resolve/bad/p1005-self.plant")]);
    assert_eq!((code, out.as_str()), (1, ""));
    assert!(err.contains("P1005"));
}

#[test]
fn explain_knows_the_codes() {
    let (code, out, _) = stationowl(&["explain", "P1011"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("P1011 two things on one address\n"));
    assert_eq!(stationowl(&["explain", "P9999"]).0, 2);
}

#[test]
fn a_missing_file_or_a_wrong_option_is_a_usage_error() {
    let (code, _, err) = stationowl(&["check", "/nowhere.plant"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("stationowl: /nowhere.plant: "));
    assert_eq!(stationowl(&["check", "--csv", "x"]).0, 2);
    assert_eq!(stationowl(&["check"]).0, 2);
}

#[test]
fn history_asks_for_a_folder_that_exists_and_a_readable_time() {
    let run = |args: &[&str]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_stationowl"))
            .args(args)
            .output()
            .unwrap();
        (out.status.code(), String::from_utf8(out.stderr).unwrap())
    };
    let (code, text) = run(&["history", "no-such-folder"]);
    assert_eq!(code, Some(2));
    assert!(
        text.contains("there is no folder 'no-such-folder'"),
        "{text}"
    );
    let folder = env!("CARGO_MANIFEST_DIR");
    let (code, text) = run(&["history", folder, "A/P", "--from", "yesterday"]);
    assert_eq!(code, Some(2));
    assert!(text.contains("2026-12-28T14:00"), "{text}");
    // a folder without history: an empty table
    assert_eq!(run(&["history", folder]).0, Some(0));
}
