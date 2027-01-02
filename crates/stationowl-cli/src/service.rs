// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl service`: what has to be done on the machines, and that it was done.

use crate::{list, print, usage};
use stationowl_core::model::Plant;
use stationowl_runtime::energy::Trouble;
use stationowl_runtime::services::{self, Said};
use stationowl_runtime::{date, now};
use std::path::Path;
use std::process::ExitCode;

pub fn service(
    plant: &Plant,
    id: Option<&str>,
    settings: &[(&str, &str)],
    (done, csv): (bool, bool),
    limit: usize,
) -> ExitCode {
    let setting = |key: &str| {
        let found = settings.iter().rev().find(|(k, _)| *k == key);
        found.map(|(_, value)| *value)
    };
    let Some(folder) = setting("--data") else {
        return usage("'service' needs the folder of a server: --data <folder>");
    };
    let data = Path::new(folder);
    if !data.is_dir() {
        return usage(&format!("there is no folder '{folder}'"));
    }
    let (back, by) = (setting("--take-back"), setting("--by").unwrap_or_default());
    let said = ["--at", "--hours"].iter().any(|key| setting(key).is_some());
    let note = setting("--note").unwrap_or_default();
    let result = match (id, back) {
        (Some(_), Some(_)) | (None, Some(_)) if done || said || id.is_some() => {
            return usage("--take-back <entry> stands with --by and --note only");
        }
        (_, Some(number)) => services::take_back(data, number, by, note, now())
            .map(|service| print(&format!("entry {number} of {service} is taken back\n"))),
        (None, None) if done => return usage("--done needs the service: P1/GREASE"),
        (Some(id), None) if done => {
            let said = Said {
                by,
                at: setting("--at"),
                hours: setting("--hours"),
                note,
            };
            services::enter(data, plant, id, said, now()).map(|(number, at)| {
                let (day, minute) = plant.clock.unwrap_or_default().local(at);
                let local = date::iso(day * 86_400_000 + i64::from(minute) * 60_000);
                let when = local[..16].replace('T', " ");
                print(&format!("entry {number}: {id} was done {when}, {by}\n"))
            })
        }
        _ if said || !by.is_empty() || !note.is_empty() => {
            return usage("--by, --at, --hours and --note say more about --done");
        }
        (id, None) => show(data, plant, id, csv, limit),
    };
    result.unwrap_or_else(|e| match e {
        Trouble::Question(text) => usage(&text),
        Trouble::Disk(e) => usage(&format!("{folder}: {e}")),
    })
}

fn show(
    data: &Path,
    plant: &Plant,
    id: Option<&str>,
    csv: bool,
    limit: usize,
) -> Result<ExitCode, Trouble> {
    if plant.services.is_empty() {
        return Ok(print(
            "the plant has no services; for one: service OIL \"Change the oil\" on P1 every 2000 h\n",
        ));
    }
    let only = id.map(|id| services::find(plant, id)).transpose()?;
    let time = now();
    let counters = services::counters(data, plant, time).map_err(Trouble::Disk)?;
    let mut all = services::all(data, plant, &counters, time).map_err(Trouble::Disk)?;
    all.retain(|(service, _)| only.is_none_or(|only| only.id == service.id));
    if csv {
        return Ok(list(&services::csv(plant, &all), true, limit));
    }
    let mut out = services::table(plant, &all).to_text(limit);
    if let Some(only) = only {
        let book = services::read(data).map_err(Trouble::Disk)?;
        let entries = services::entries(plant, &book, only.id.as_str());
        if !entries.rows.is_empty() {
            out = format!("{}\n\n{}", out.trim_end(), entries.to_text(limit));
        }
    }
    Ok(print(&out))
}
