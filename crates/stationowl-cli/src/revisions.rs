// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What was applied to a plant and whether the records are those that were written:
//! `stationowl revisions` and `stationowl history --check`.

use crate::{Checked, print, usage};
use stationowl_core::lang::Files;
use stationowl_core::lists::{Table, names};
use stationowl_revisions::{Revision, commands};
use stationowl_runtime::{days, energy, history, services};
use std::io;
use std::path::Path;
use std::process::ExitCode;

/// What a chain of hashes cannot show.
const LIMIT: &str = "keep it elsewhere: whoever can write here can also write a whole new chain";

pub fn list(folder: &str, csv: bool, limit: usize) -> ExitCode {
    let data = Path::new(folder);
    if !data.is_dir() {
        return usage(&format!("there is no folder '{folder}'"));
    }
    let done = stationowl_revisions::check(data).and_then(|faults| {
        let mut all: Vec<Revision> = Vec::new();
        for number in stationowl_revisions::numbers(data)? {
            match stationowl_revisions::read(data, number) {
                Ok(revision) => all.push(revision),
                // the check has told it
                Err(e) if e.kind() == io::ErrorKind::InvalidData => {}
                Err(e) => return Err(e),
            }
        }
        Ok((faults, all))
    });
    let (faults, all) = match done {
        Ok(done) => done,
        Err(e) => return usage(&format!("{folder}: {e}")),
    };
    let row = |r: &Revision| {
        let cells = [&r.time, &r.by, &r.reason].into_iter().cloned();
        let number = std::iter::once(r.number.to_string());
        let hash = csv.then(|| r.hash.clone());
        number.chain(cells).chain(hash).collect()
    };
    let mut columns = names(&["revision", "time", "by", "reason"]);
    columns.extend(csv.then(|| "hash".to_string()));
    let table = Table {
        columns,
        rows: all.iter().map(row).collect(),
    };
    for fault in &faults {
        eprintln!("{fault}");
    }
    let mut out = if csv {
        table.to_csv()
    } else if all.is_empty() {
        "nothing was applied yet\n".to_string()
    } else {
        table.to_text(limit)
    };
    if let Some(last) = all.last().filter(|_| !csv && faults.is_empty()) {
        out = format!(
            "{}\nthe chain is whole up to revision {}: {}\n{LIMIT}\n",
            out.trim_end(),
            last.number,
            last.hash
        );
    }
    let printed = print(&out);
    if faults.is_empty() {
        printed
    } else {
        ExitCode::from(1)
    }
}

/// `stationowl history <folder> --check`
pub fn check(folder: &str) -> ExitCode {
    let data = Path::new(folder);
    if !data.is_dir() {
        return usage(&format!("there is no folder '{folder}'"));
    }
    let found = match history::check(data) {
        Ok(found) => found,
        Err(e) => return usage(&format!("{folder}: {e}")),
    };
    let energy = match energy::check(data) {
        Ok(energy) => energy,
        Err(e) => return usage(&format!("{folder}: {e}")),
    };
    let days = match days::check(data) {
        Ok(days) => days,
        Err(e) => return usage(&format!("{folder}: {e}")),
    };
    let commanded = match commands::read(data) {
        Ok(commanded) => commanded,
        Err(e) => return usage(&format!("{folder}: {e}")),
    };
    let services = match services::read(data) {
        Ok(services) => services,
        Err(e) => return usage(&format!("{folder}: {e}")),
    };
    let faults = [
        &services.faults,
        &found.faults,
        &energy.faults,
        &days.faults,
        &commanded.faults,
    ];
    for fault in faults.into_iter().flatten() {
        eprintln!("{fault}");
    }
    if faults.iter().any(|f| !f.is_empty()) {
        return ExitCode::from(1);
    }
    let files = crate::count(found.files, "file");
    let old = match found.old {
        0 => String::new(),
        n => format!(", {n} of them without a link to the others"),
    };
    let last = found.last.map_or(String::new(), |(name, hash)| {
        format!("nothing vouches for {name} yet, now {hash}\n{LIMIT}\n")
    });
    let months = [
        ("energy is as it was", energy),
        ("figures of the days are as they were", days),
    ];
    let months = months.map(|(what, found)| {
        found.last.map_or(String::new(), |(name, hash)| {
            let files = crate::count(found.files, "file");
            let open = format!("nothing vouches for {name} yet, now {hash}");
            format!("the {what} written: {files}; {open}\n")
        })
    });
    let months = months.concat();
    let lines = crate::count(commanded.entries.len(), "line");
    let commanded = commanded.last.map_or(String::new(), |hash| {
        format!("the commands are as they were written: {lines}, now {hash}\n")
    });
    let lines = crate::count(services.lines, "line");
    let services = services.last.map_or(String::new(), |hash| {
        format!("the services are as they were written: {lines}, now {hash}\n")
    });
    print(&format!(
        "the history is as it was written: {files}{old}\n{last}{months}{commanded}{services}"
    ))
}

/// A revision as a plant.
pub fn open(folder: &str, number: &str, limit: usize) -> Result<Checked, ExitCode> {
    let Ok(parsed) = number.parse() else {
        return Err(usage(&format!(
            "'{number}' is not the number of a revision"
        )));
    };
    let revision = stationowl_revisions::read(Path::new(folder), parsed)
        .map_err(|e| usage(&format!("{folder}, revision {number}: {e}")))?;
    let name = format!("revision {number}");
    Checked::read(Files::single(&name, &revision.text), limit)
}
