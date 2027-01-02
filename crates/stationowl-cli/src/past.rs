// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl past`: the plant at a moment that is over.

use crate::{list, print, usage};
use stationowl_core::model::Plant;
use stationowl_runtime::energy::Trouble;
use stationowl_runtime::now;
use stationowl_runtime::past::{self, Moment};
use std::path::Path;
use std::process::ExitCode;

pub fn past(
    plant: &Plant,
    ids: Option<&str>,
    settings: &[(&str, &str)],
    (alarms, csv): (bool, bool),
    limit: usize,
) -> ExitCode {
    let setting = |key: &str| {
        let found = settings.iter().rev().find(|(k, _)| *k == key);
        found.map(|(_, value)| *value)
    };
    let Some(folder) = setting("--data") else {
        return usage("'past' needs the folder of a server: --data <folder>");
    };
    let Some(at) = setting("--at") else {
        return usage("'past' needs a time at the plant: --at 2027-01-02T06:00");
    };
    let wanted = match past::wanted(plant, ids) {
        Ok(wanted) => wanted,
        Err(Trouble::Question(text)) => return usage(&text),
        Err(Trouble::Disk(e)) => return usage(&e.to_string()),
    };
    let moment = match moment(plant, folder, at) {
        Ok(moment) => moment,
        Err(code) => return code,
    };
    match (csv, alarms) {
        (true, true) => list(&past::alarms(plant, &moment, &wanted), true, limit),
        (true, false) => list(&past::values(plant, &moment, &wanted), true, limit),
        _ => print(&past::text(plant, &moment, &wanted, alarms, limit)),
    }
}

pub fn moment(plant: &Plant, folder: &str, at: &str) -> Result<Moment, ExitCode> {
    let data = Path::new(folder);
    if !data.is_dir() {
        return Err(usage(&format!("there is no folder '{folder}'")));
    }
    let past = past::find(data, plant, at, now()).map_err(|e| match e {
        Trouble::Question(text) => usage(&text),
        Trouble::Disk(e) => usage(&format!("{folder}: {e}")),
    })?;
    Ok(past.moment())
}
