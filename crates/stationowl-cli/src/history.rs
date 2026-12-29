// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl history`: what a run has recorded.

use crate::{list, usage};
use stationowl_core::lists::{Table, names};
use stationowl_core::model::Id;
use stationowl_revisions::commands;
use stationowl_runtime::history::{Slot, journal, trend};
use stationowl_runtime::{Millis, date, now};
use std::path::Path;
use std::process::ExitCode;

fn setting<'a>(settings: &[(&str, &'a str)], key: &str) -> Option<&'a str> {
    settings.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// `--from` and `--to`.
fn window(folder: &str, settings: &[(&str, &str)]) -> Result<(Millis, Millis), ExitCode> {
    if !Path::new(folder).is_dir() {
        return Err(usage(&format!("there is no folder '{folder}'")));
    }
    let read = |key: &str, other: Millis| match setting(settings, key) {
        None => Ok(other),
        Some(text) => date::parse(text).ok_or_else(|| {
            usage(&format!(
                "'{key}' looks like 2026-12-28 or 2026-12-28T14:00"
            ))
        }),
    };
    let to = read("--to", now())?;
    let from = read("--from", to - date::DAY)?;
    if from > to {
        return Err(usage("'--from' is after '--to'"));
    }
    Ok((from, to))
}

fn number(value: Option<f64>) -> String {
    // the plant is not here, so no unit and no digits; f32 noise is left out
    value.map_or(String::new(), |v| ((v * 1e6).round() / 1e6).to_string())
}

pub fn values(
    folder: &str,
    tag: &str,
    settings: &[(&str, &str)],
    csv: bool,
    limit: usize,
) -> ExitCode {
    let (from, to) = match window(folder, settings) {
        Ok(window) => window,
        Err(code) => return code,
    };
    let points = match setting(settings, "--points").map(str::parse::<usize>) {
        None => crate::SHOWN,
        Some(Ok(n)) if n > 0 => n,
        Some(_) => return usage("'--points' takes a whole number above 0"),
    };
    let Ok(id) = Id::parse(tag) else {
        return usage(&format!("'{tag}' is not a tag such as HPU/PT1"));
    };
    let slots = match trend(Path::new(folder), &id, from, to, points) {
        Ok(slots) => slots,
        Err(e) => return usage(&format!("{folder}: {e}")),
    };
    let row = |slot: &Slot| {
        let (low, high) = slot.range.unzip();
        vec![
            date::iso(slot.time),
            number(slot.last),
            number(low),
            number(high),
        ]
    };
    let table = Table {
        columns: names(&["time", "value", "lowest", "highest"]),
        rows: slots.iter().map(row).collect(),
    };
    list(&table, csv, limit.max(points))
}

pub fn events(folder: &str, settings: &[(&str, &str)], csv: bool, limit: usize) -> ExitCode {
    let (from, to) = match window(folder, settings) {
        Ok(window) => window,
        Err(code) => return code,
    };
    let most = if csv { usize::MAX } else { limit };
    let entries = match journal(Path::new(folder), from, to, most, |_| true) {
        Ok(entries) => entries,
        Err(e) => return usage(&format!("{folder}: {e}")),
    };
    let rows = entries.into_iter().map(|e| {
        let by = e.by.unwrap_or_default();
        vec![
            date::iso(e.time),
            e.subject,
            e.change.word().to_string(),
            number(e.value),
            by,
        ]
    });
    let table = Table {
        columns: names(&["time", "subject", "change", "value", "by"]),
        rows: rows.collect(),
    };
    list(&table, csv, limit)
}

/// What was commanded, with what is wrong with the file on the other output.
pub fn commands(folder: &str, settings: &[(&str, &str)], csv: bool, limit: usize) -> ExitCode {
    let (from, to) = match window(folder, settings) {
        Ok(window) => window,
        Err(code) => return code,
    };
    let mut journal = match commands::read(Path::new(folder)) {
        Ok(journal) => journal,
        Err(e) => return usage(&format!("{folder}: {e}")),
    };
    // times of one form compare like texts; one that is not a time was changed by somebody
    let (from, to) = (date::iso(from), date::iso(to));
    let odd = |time: &str| date::parse(time.split('.').next().unwrap_or(time)).is_none();
    journal
        .entries
        .retain(|e| (&from..=&to).contains(&&e.time) || odd(&e.time));
    let most = if csv { usize::MAX } else { limit };
    let old = journal.entries.len().saturating_sub(most);
    let rows = journal.entries.into_iter().skip(old);
    let rows = rows.map(|e| vec![e.time, e.by, e.command, e.what, e.text]);
    let table = Table {
        columns: names(&["time", "by", "command", "what", "text"]),
        rows: rows.collect(),
    };
    for fault in &journal.faults {
        eprintln!("{fault}");
    }
    let listed = list(&table, csv, limit);
    if journal.faults.is_empty() {
        listed
    } else {
        ExitCode::from(1)
    }
}
