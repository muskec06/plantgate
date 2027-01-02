// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Writes half an hour that ended two hours ago into a data folder: after ten minutes one tag goes to a value, and
//! after fifteen it is back. For `scripts/browser-test.js`; prints when it began.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Limit, Op, Plant, Tag};
use stationowl_runtime::{Engine, History, Quality, Reading, now};
use std::path::Path;

/// Between the limits of its alarms, or the first of its states.
fn usual(plant: &Plant, tag: &Tag) -> f64 {
    let (mut low, mut high) = (f64::MIN, f64::MAX);
    for alarm in plant.alarms.iter().filter(|a| a.tag == *tag.id()) {
        match (&alarm.limit, alarm.op) {
            (Limit::Number(limit, _), Op::Lt | Op::Le) => low = low.max(*limit),
            (Limit::Number(limit, _), Op::Gt | Op::Ge) => high = high.min(*limit),
            _ => {}
        }
    }
    match (low > f64::MIN, high < f64::MAX) {
        (true, true) => (low + high) / 2.0,
        (true, false) => low * 1.5,
        (false, true) => high / 2.0,
        (false, false) => 0.0,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let [plant, data, tag, value] = &all[..] else {
        return Err("usage: incident <plant> <data folder> <tag> <value>".into());
    };
    let value: f64 = value.parse()?;
    let plant = compile(&Files::load(Path::new(plant))?)
        .plant
        .ok_or("the plant has mistakes")?;
    let mut engine = Engine::new(&plant);
    let mut history = History::open(Path::new(data), &plant, 30)?;
    let begin = now() / 10_000 * 10_000 - 9_000_000;
    for step in 0..180 {
        let time = begin + step * 10_000;
        let readings: Vec<Reading> = (plant.tags.iter())
            .map(|one| Reading {
                raw: match (one.id().as_str() == tag, step) {
                    (true, 60..90) => value,
                    (true, _) => 60.0 + (step % 6) as f64,
                    _ => usual(&plant, one),
                },
                time,
                quality: Quality::Good,
            })
            .collect();
        let events = engine.evaluate(&readings, time);
        history.append(time, &readings, &engine, &events)?;
    }
    println!("{begin}");
    Ok(())
}
