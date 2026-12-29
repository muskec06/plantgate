// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Every diagnostic code is explained, and every P1xxx code is shown by a golden test.

use stationowl_core::lang::{CODES, explain};
use std::collections::BTreeSet;
use std::path::Path;

/// Every `P` or `R` + four digits in the files of a folder, except in `skip`.
fn codes_in(folder: &Path, extension: &str, skip: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(codes_in(&path, extension, skip));
        } else if path.extension().is_some_and(|e| e == extension) && !path.ends_with(skip) {
            let text = std::fs::read_to_string(&path).unwrap();
            for (at, _) in text.match_indices(['P', 'R']) {
                if let Some(code) = text.get(at..at + 5)
                    && code[1..].bytes().all(|b| b.is_ascii_digit())
                {
                    found.insert(code.to_string());
                }
            }
        }
    }
    found
}

#[test]
fn codes_in_the_sources_and_the_explanations_are_the_same() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let used = codes_in(&root.join("src/lang"), "rs", "codes.rs");
    let explained: BTreeSet<String> = CODES.iter().map(|c| c.code.to_string()).collect();
    assert_eq!(used, explained);
    assert_eq!(explained.len(), CODES.len(), "a code is explained twice");
    assert!(explain("p1001").is_some());
}

#[test]
fn every_code_is_shown_by_a_golden_test() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let shown = codes_in(&root.join("../../tests/golden"), "txt", "none");
    for code in CODES {
        assert!(
            shown.contains(code.code),
            "no golden test for {}",
            code.code
        );
    }
}
