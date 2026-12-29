// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl read`: every device once.

use crate::{count, usage, write};
use stationowl_core::lists::{Table, names};
use stationowl_core::model::{Plant, Tag};
use stationowl_runtime::{Addresses, Quality, scan_once};
use std::process::ExitCode;

/// The `--device A=B` options.
pub fn addresses(plant: &Plant, settings: &[(&str, &str)]) -> Result<Addresses, ExitCode> {
    let mut out = Addresses::new();
    for (_, value) in settings.iter().filter(|(key, _)| *key == "--device") {
        let Some((device, other)) = value.split_once('=') else {
            return Err(usage("'--device' looks like 10.0.0.5:502=127.0.0.1:5020"));
        };
        if !plant.sources.iter().any(|s| s.device == device) {
            return Err(usage(&format!("the plant has no device '{device}'")));
        }
        out.insert(device.to_string(), other.to_string());
    }
    Ok(out)
}

/// Prints the values. Exit code 1 when not all of them are good.
pub fn read(plant: &Plant, settings: &[(&str, &str)], csv: bool, limit: usize) -> ExitCode {
    let others = match addresses(plant, settings) {
        Ok(others) => others,
        Err(code) => return code,
    };
    let (_, readings) = scan_once(plant, &others).snapshot();
    let good = readings
        .iter()
        .filter(|r| r.quality == Quality::Good)
        .count();
    let rows = plant.tags.iter().zip(&readings).map(|(tag, reading)| {
        let unit = match tag {
            Tag::Measure(m) => m.unit.to_string(),
            Tag::State(_) => String::new(),
        };
        let value = reading.good().map_or(String::new(), |raw| tag.show(raw));
        vec![
            tag.id().to_string(),
            value,
            unit,
            reading.quality.to_string(),
        ]
    });
    let table = Table {
        columns: names(&["tag", "value", "unit", "quality"]),
        rows: rows.collect(),
    };
    let text = if csv {
        table.to_csv()
    } else {
        table.to_text(limit)
    };
    let summary = format!("{good} of {} good\n", count(readings.len(), "value"));
    let written = write(&text) && (csv || write(&summary));
    ExitCode::from(match written {
        true => u8::from(good < readings.len()),
        false => 2,
    })
}
