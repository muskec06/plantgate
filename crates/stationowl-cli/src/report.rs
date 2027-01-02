// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl report`: what a day or a month of the plant was like.

use crate::{list, print, usage};
use stationowl_core::model::Plant;
use stationowl_runtime::energy::Trouble;
use stationowl_runtime::now;
use stationowl_runtime::report::{self, sheet};
use std::path::Path;
use std::process::ExitCode;

pub fn report(
    plant: &Plant,
    name: Option<&str>,
    settings: &[(&str, &str)],
    csv: bool,
    limit: usize,
) -> ExitCode {
    let setting = |key: &str| settings.iter().rev().find(|(k, _)| *k == key);
    let Some((_, folder)) = setting("--data") else {
        return usage("'report' needs the folder of a server: --data <folder>");
    };
    let data = Path::new(folder);
    if !data.is_dir() {
        return usage(&format!("there is no folder '{folder}'"));
    }
    let Some(name) = name else {
        if plant.reports.is_empty() {
            return print(
                "the plant has no reports; for one: report DAILY \"Daily report\" each day\n",
            );
        }
        return match report::list(data, plant) {
            Ok(table) => list(&table, csv, limit),
            Err(e) => usage(&format!("{folder}: {e}")),
        };
    };
    let of = setting("--of").map(|(_, of)| *of);
    match sheet(data, plant, "", name, of, now()) {
        Err(Trouble::Question(text)) => usage(&text),
        Err(Trouble::Disk(e)) => usage(&format!("{folder}: {e}")),
        Ok(sheet) if csv => list(&sheet.csv(plant), true, limit),
        Ok(sheet) => print(&sheet.text(plant, limit)),
    }
}
