// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Golden tests: every `tests/golden/<area>/*.plant` against the `.txt` next to it.
//! `UPDATE_GOLDEN=1 cargo test -p stationowl-core --test golden` rewrites the expected files;
//! read the difference before committing it.

mod common;

use stationowl_core::lang::{Files, compile, requirement, review, scenario};
use std::path::{Path, PathBuf};

fn golden(area: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    root.join("../../tests/golden").join(area)
}

/// The printed model, if there is one, and the diagnostics.
fn report(files: &Files) -> String {
    let outcome = compile(files);
    let mut out = String::new();
    for diagnostic in &outcome.diagnostics {
        out.push_str(&diagnostic.render(files));
        out.push('\n');
    }
    if let Some(plant) = &outcome.plant {
        out.push_str(&plant.to_string());
    }
    out
}

fn run(area: &str, accepted: bool) {
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let mut paths: Vec<PathBuf> = std::fs::read_dir(golden(area))
        .expect("golden folder")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "plant"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty());
    let mut wrong = Vec::new();
    for path in paths {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).unwrap();
        let files = Files::single(&name, &text);
        let actual = report(&files);
        assert_eq!(
            actual.contains("\nplant") || actual.starts_with("plant"),
            accepted,
            "{name}"
        );
        let expected = path.with_extension("txt");
        if update {
            std::fs::write(&expected, &actual).unwrap();
        } else if std::fs::read_to_string(&expected).unwrap_or_default() != actual {
            wrong.push(format!("--- {name}\n{actual}"));
        }
    }
    assert!(wrong.is_empty(), "golden mismatch:\n{}", wrong.join("\n"));
}

#[test]
fn accepted_texts_give_the_expected_model() {
    run("lang/ok", true);
}

#[test]
fn rejected_texts_give_the_expected_diagnostics() {
    run("lang/bad", false);
}

#[test]
fn templates_and_checks_give_the_expected_model() {
    run("resolve/ok", true);
}

#[test]
fn every_check_reports_its_mistake() {
    run("resolve/bad", false);
}

#[test]
fn a_review_finds_what_is_unwise_and_not_what_is_allowed() {
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    for name in ["findings", "allowed", "power", "photos"] {
        let path = golden("review").join(name).with_extension("plant");
        let files = Files::single("t.plant", &std::fs::read_to_string(&path).unwrap());
        let outcome = compile(&files);
        let plant = outcome.plant.unwrap();
        let screens = [("A".to_string(), if name == "findings" { 41 } else { 40 })];
        // who opens the files says what is wrong with them
        let photos = plant.equipment.iter().filter(|e| e.photo().is_some());
        let photos: Vec<_> = photos
            .map(|e| (e.id.clone(), "is larger than 2 MB".to_string()))
            .collect();
        let found = review(&plant, &outcome.origins, &screens, &photos);
        let actual: String = found.iter().map(|d| d.render(&files) + "\n").collect();
        let expected = path.with_extension("txt");
        if update {
            std::fs::write(&expected, &actual).unwrap();
        }
        assert_eq!(std::fs::read_to_string(&expected).unwrap(), actual);
    }
}

#[test]
fn the_text_and_the_builder_make_the_same_plant() {
    let files = Files::load(&golden("lang/ok/hydraulic-unit.plant")).unwrap();
    let outcome = compile(&files);
    assert_eq!(outcome.diagnostics, []);
    assert_eq!(outcome.plant, Some(common::hydraulic_unit()));
}

#[test]
fn the_examples_in_the_language_page_have_no_errors() {
    let page = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/LANGUAGE.md");
    let page = std::fs::read_to_string(page).unwrap();
    let blocks: Vec<&str> = page.split("```").skip(1).step_by(2).collect();
    let (requirements, blocks): (Vec<&str>, Vec<&str>) =
        blocks.iter().partition(|b| b.starts_with("requirement\n"));
    assert!(!requirements.is_empty());
    for block in requirements {
        let text = block.strip_prefix("requirement\n").unwrap();
        let folder = golden("../../examples/hydraulic-unit");
        let plant = compile(&Files::load(&folder).unwrap()).plant.unwrap();
        let read = requirement::parse(&Files::single("LANGUAGE.md", text), &plant);
        assert!(read.is_ok(), "{read:?}");
    }
    let (scenarios, plants): (Vec<&str>, Vec<&str>) =
        blocks.iter().partition(|b| b.starts_with("scenario\n"));
    assert!(plants.len() >= 2 && !scenarios.is_empty());
    for block in scenarios {
        let files = Files::single("LANGUAGE.md", block.strip_prefix("scenario\n").unwrap());
        let folder = golden("../../examples/hydraulic-unit");
        let plant = compile(&Files::load(&folder).unwrap()).plant.unwrap();
        assert_eq!(scenario::parse(&files, &plant).err(), None);
    }
    for block in plants {
        let files = Files::single("LANGUAGE.md", block);
        assert!(compile(&files).plant.is_some(), "{}", report(&files));
    }
}

#[test]
fn wrong_scenarios_give_the_expected_diagnostics() {
    let plant = Files::load(&golden("scenario/plant.plant")).unwrap();
    let plant = compile(&plant).plant.unwrap();
    let path = golden("scenario/bad.scenario");
    let text = std::fs::read_to_string(&path).unwrap();
    let files = Files::single("bad.scenario", &text);
    let diagnostics = scenario::parse(&files, &plant).unwrap_err();
    let actual: String = diagnostics
        .iter()
        .map(|d| d.render(&files) + "\n")
        .collect();
    let expected = path.with_extension("txt");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&expected, &actual).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&expected).unwrap_or_default(),
        actual
    );
}
