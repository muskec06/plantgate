// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Requirements that are met, that are not, and that are wrongly written.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Exit code and all output of `verify` in a folder.
fn verify(folder: &Path, more: &[&str]) -> (i32, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_stationowl"));
    command.args(["verify", "."]).args(more).current_dir(folder);
    let out = command.output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code().unwrap(), String::from_utf8(text).unwrap())
}

#[test]
fn the_example_does_what_is_required_of_it() {
    let folder = root().join("examples/hydraulic-unit");
    let (code, out) = verify(&folder, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.ends_with("verify: 13 of 13 requirements met\n"),
        "{out}"
    );
    let (_, csv) = verify(&folder, &["--csv"]);
    assert_eq!(csv.lines().count(), 14);
    assert!(csv.contains("HPU_01,met,"), "{csv}");
    // a plant without requirements says so
    assert_eq!(verify(&root().join("examples/solar-small"), &[]).0, 2);
}

#[test]
fn what_is_not_met_or_not_understood_is_told_with_its_place() {
    for name in ["unmet", "wrong"] {
        let folder =
            std::env::temp_dir().join(format!("stationowl-v{}-{name}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let golden = root().join("tests/golden/verify");
        let plant = root().join("examples/hydraulic-unit/plant.plant");
        fs::copy(plant, folder.join("a.plant")).unwrap();
        fs::copy(golden.join(format!("{name}.req")), folder.join("a.req")).unwrap();
        let (code, out) = verify(&folder, &[]);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(code, 1);
        let expected = golden.join(format!("{name}.txt"));
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            fs::write(&expected, &out).unwrap();
        }
        assert_eq!(fs::read_to_string(expected).unwrap(), out);
    }
}

#[test]
fn requirements_are_found_beside_a_file_that_is_named_without_its_folder() {
    let folder = std::env::temp_dir().join(format!("stationowl-bare{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let example =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hydraulic-unit");
    let text = std::fs::read_to_string(example.join("plant.plant")).unwrap();
    std::fs::write(folder.join("plant.plant"), &text).unwrap();
    // a requirement that the plant does not meet
    std::fs::write(
        folder.join("plant.req"),
        "requirement A_01 \"No pressure\"\n  from 0 s to 60 s expect HPU/PT1 < 1 bar\n",
    )
    .unwrap();
    let ask = |args: &[&str]| {
        let done = std::process::Command::new(env!("CARGO_BIN_EXE_stationowl"))
            .args(args)
            .current_dir(&folder)
            .output()
            .unwrap();
        String::from_utf8([done.stdout, done.stderr].concat()).unwrap()
    };
    for command in [&["verify"][..], &["plan", "plant.plant"]] {
        let said = |path| ask(&[command, &[path]].concat());
        assert_eq!(said("plant.plant"), said("./plant.plant"));
        assert!(
            said("plant.plant").contains("No pressure"),
            "{}",
            said("plant.plant")
        );
    }
    std::fs::remove_dir_all(folder).unwrap();
}
