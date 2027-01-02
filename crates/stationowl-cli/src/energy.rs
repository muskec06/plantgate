// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl energy`: who took how much, and when.

use crate::{list, print, usage, write};
use stationowl_core::model::Plant;
use stationowl_runtime::energy::{Question, Trouble, report};
use stationowl_runtime::now;
use std::path::Path;
use std::process::ExitCode;

pub fn energy(plant: &Plant, settings: &[(&str, &str)], csv: bool, limit: usize) -> ExitCode {
    let setting = |key: &str| {
        settings
            .iter()
            .rev()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| *v)
    };
    let Some(folder) = setting("--data") else {
        return usage("'energy' needs the folder of a server: --data <folder>");
    };
    if !Path::new(folder).is_dir() {
        return usage(&format!("there is no folder '{folder}'"));
    }
    let question = Question {
        from: setting("--from"),
        to: setting("--to"),
        by: setting("--by").unwrap_or_default(),
        of: setting("--of").unwrap_or_default(),
    };
    match report(Path::new(folder), plant, &question, now()) {
        Err(Trouble::Question(text)) => usage(&text),
        Err(Trouble::Disk(e)) => usage(&format!("{folder}: {e}")),
        Ok((_, report)) if report.groups.is_empty() => print("nothing was counted in this time\n"),
        Ok((tree, report)) if csv => list(&report.csv(plant, &tree), true, limit),
        Ok((tree, report)) => {
            if !write(&format!("{}\n", report.span())) {
                return ExitCode::from(2);
            }
            list(&report.table(plant, &tree), false, limit)
        }
    }
}
