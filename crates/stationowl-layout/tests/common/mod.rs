// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Shared by the tests of this crate.
#![allow(dead_code)]

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Plant;
use std::path::{Path, PathBuf};

pub const EXAMPLES: [&str; 5] = [
    "factory-supply",
    "hydraulic-unit",
    "pump-station",
    "solar-small",
    "well-field",
];

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn example(name: &str) -> Plant {
    let files = Files::load(&root().join("examples").join(name)).unwrap();
    compile(&files).plant.unwrap()
}

pub fn plant(text: &str) -> Plant {
    let outcome = compile(&Files::single("t.plant", text));
    outcome
        .plant
        .unwrap_or_else(|| panic!("{:?}", outcome.diagnostics))
}

/// Compares with a file under tests/golden/; `UPDATE_GOLDEN=1` writes it first.
pub fn golden(name: &str, actual: &str) {
    let path = root().join("tests/golden").join(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(expected == actual, "{name} differs; now:\n{actual}");
}
