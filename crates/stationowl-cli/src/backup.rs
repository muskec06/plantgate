// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl backup` and `stationowl restore`.

use crate::{count, print, usage};
use stationowl_core::lang::{Files, compile};
use stationowl_runtime::{days, energy, history, services};
use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;

fn size(bytes: u64) -> String {
    match bytes {
        0..10_000 => format!("{bytes} bytes"),
        10_000..10_000_000 => format!("{} kB", bytes / 1000),
        _ => format!("{} MB", bytes / 1_000_000),
    }
}

fn told(files: &[(String, u64)]) -> String {
    let bytes = files.iter().map(|(_, size)| size).sum();
    format!("{}, {}", count(files.len(), "file"), size(bytes))
}

/// The photos that the plant names, as it is written and as it runs. One with mistakes names none.
fn photos(data: &str, plant: Option<&str>) -> BTreeSet<String> {
    let written = plant.and_then(|path| Files::load(Path::new(path)).ok());
    let last = stationowl_revisions::last(Path::new(data)).ok().flatten();
    let runs = last.map(|last| Files::single("revision", &last.text));
    let plants = [written, runs].into_iter().flatten();
    let plants = plants.filter_map(|files| compile(&files).plant);
    let named = plants.flat_map(|plant| plant.equipment);
    named.filter_map(|e| e.photo().map(String::from)).collect()
}

pub fn backup(data: &str, file: &str, plant: Option<&str>) -> ExitCode {
    let photos = photos(data, plant);
    let target = Path::new(file);
    let done = stationowl_backup::pack(Path::new(data), plant.map(Path::new), &photos, target);
    let packed = match done {
        Ok(packed) => packed,
        Err(e) => return usage(&format!("backup: {e}")),
    };
    let mut out = format!("ok: {} in {file}\n", told(&packed.files));
    if !packed.left_out.is_empty() {
        out += &format!(
            "left out, not of stationowl: {}\n",
            packed.left_out.join(", ")
        );
    }
    let missing: Vec<_> = photos
        .iter()
        .filter(|photo| {
            let name = format!("plant/photos/{photo}");
            !packed.files.iter().any(|(n, _)| *n == name)
        })
        .cloned()
        .collect();
    if !missing.is_empty() {
        out += &format!("not in it: the photos {}", missing.join(", "));
        out += match plant {
            Some(_) => "\n",
            None => " (--plant <path> takes them along)\n",
        };
    }
    if packed
        .files
        .iter()
        .any(|(name, _)| name == "data/users.txt")
    {
        out += "the hashes of the passwords are in it: keep it where only you can read it\n";
    }
    print(&out)
}

/// Only looks without a folder.
pub fn restore(file: &str, folder: Option<&str>) -> ExitCode {
    let Some(folder) = folder else {
        return match stationowl_backup::look(Path::new(file)) {
            Ok(files) => print(&format!("ok: {}, all as they were saved\n", told(&files))),
            Err(e) => failed(&e.to_string()),
        };
    };
    let files = match stationowl_backup::unpack(Path::new(file), Path::new(folder)) {
        Ok(files) => files,
        Err(e) => return failed(&e.to_string()),
    };
    let data = Path::new(folder).join("data");
    // a chain that was broken before the backup is told, and nothing is thrown away
    let chains = history::check(&data).and_then(|found| {
        let mut faults = found.faults;
        faults.extend(energy::check(&data)?.faults);
        faults.extend(days::check(&data)?.faults);
        faults.extend(services::read(&data)?.faults);
        faults.extend(stationowl_revisions::check(&data)?);
        Ok(faults)
    });
    let faults = chains.unwrap_or_else(|e| vec![e.to_string()]);
    let taken = files.iter().any(|(name, _)| name.starts_with("plant/"));
    let plant = if taken {
        format!("{folder}/plant")
    } else {
        "<plant>".to_string()
    };
    let mut out = format!("ok: {} in {folder}\n", told(&files));
    out += &format!("next: stationowl serve {plant} --data {folder}/data\n");
    let printed = print(&out);
    if faults.is_empty() {
        return printed;
    }
    for fault in faults {
        eprintln!("as it was saved: {fault}");
    }
    ExitCode::from(1)
}

fn failed(text: &str) -> ExitCode {
    eprintln!("restore: {text}");
    ExitCode::from(1)
}
