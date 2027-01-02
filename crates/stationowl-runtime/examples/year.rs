// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Writes a year into a data folder as a server would have: the 365 days before today and the hours of today, looked
//! at every ten minutes. For `examples/factory-supply` it is the year that a test calculates by hand; every other tag
//! has a new value each six hours. Only the last days of values are kept, as a server does.
//!
//! `cargo run --example year <plant> <data folder>`

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Plant, Tag};
use stationowl_runtime::days::Days;
use stationowl_runtime::{Engine, History, Quality, Reading, now};
use std::path::Path;
use std::time::Duration;

const MINUTE: i64 = 60_000;
const DAY: i64 = 1440 * MINUTE;
pub const DAYS: i64 = 365;
/// The server was off: from the beginning of the first one to that of the second one.
pub const OFF: (i64, i64) = (120, 130);
/// At its beginning the second drive gets another counter, which begins at 0.
pub const EXCHANGED: i64 = 250;

/// The hours a machine ran that runs so many hours from six o'clock on, each day.
fn ran(minute: i64, hours: i64) -> f64 {
    let whole = minute.div_euclid(1440) * hours * 60;
    let today = (minute.rem_euclid(1440) - 360).clamp(0, hours * 60);
    (whole + today) as f64 / 60.0
}

/// What a tag is at a minute of the year.
fn value(tag: &Tag, place: usize, minute: i64) -> f64 {
    let of_day = minute % 1440;
    let runs = |hours: i64| f64::from((360..360 + hours * 60).contains(&of_day));
    match tag.id().as_str() {
        "UTIL/D2/RUN" => runs(12),
        "UTIL/D2/H" => 10_000.0 + ran(minute, 12),
        "UTIL/D3/RUN" => runs(16),
        "UTIL/D3/H" if minute < EXCHANGED * 1440 => 70_000.0 + ran(minute, 16),
        "UTIL/D3/H" => ran(minute - EXCHANGED * 1440, 16),
        "PAINT/D2/RUN" => runs(12),
        "PAINT/D2/H" => ran(minute, 12),
        // closed in the first half of each of six parts of a day
        "LV/IN1/POS" => f64::from(1 + u8::from(of_day % 240 < 120)),
        id if id.ends_with("/RUN") => 1.0 + runs(12),
        _ if matches!(tag, Tag::State(_)) => 2.0,
        _ => ((place as i64 * 7 + minute / 360) % 50) as f64 / 2.0,
    }
}

/// Until `now`. Gives the beginning of today.
pub fn write(plant: &Plant, data: &Path, now: i64) -> std::io::Result<i64> {
    let clock = plant.clock.unwrap_or_default();
    let today = clock.start(clock.local(now).0);
    let first = today - DAYS * DAY;
    let end = (now - first) / MINUTE;
    for run in [0..OFF.0 * 1440, OFF.1 * 1440..end] {
        let mut engine = Engine::new(plant);
        let mut history = History::open(data, plant, 3)?;
        let mut days = Days::open(data, plant)?;
        for minute in run.step_by(10) {
            let time = first + minute * MINUTE;
            let tags = plant.tags.iter().enumerate();
            let readings: Vec<Reading> = tags
                .map(|(place, tag)| Reading {
                    raw: value(tag, place, minute),
                    time,
                    quality: Quality::Good,
                })
                .collect();
            // as in a server, a day is closed before the files of days that are not kept are deleted
            let last = minute + 10 >= end;
            if minute % 1440 == 20 && minute > 1440 || last {
                let time = match last {
                    true => time.max(today + 20 * MINUTE),
                    false => time,
                };
                loop {
                    match days.look(time) {
                        Some(done) => break done?,
                        None if days.busy() => std::thread::sleep(Duration::from_micros(200)),
                        None => break,
                    }
                }
            }
            history.hold(days.needs());
            let events = engine.evaluate(&readings, time);
            history.append(time, &readings, &engine, &events)?;
        }
    }
    Ok(today)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let [plant, data] = &all[..] else {
        return Err("usage: year <plant> <data folder>".into());
    };
    let plant = compile(&Files::load(Path::new(plant))?)
        .plant
        .ok_or("the plant has mistakes")?;
    std::fs::create_dir_all(data)?;
    write(&plant, Path::new(data), now())?;
    Ok(())
}
