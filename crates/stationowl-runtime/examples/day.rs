// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Writes yesterday into a data folder, as busy as the plant of `scripts/load-test.py`: every second about
//! half of the values are new. For `--closing` there.

use stationowl_core::lang::{Files, compile};
use stationowl_runtime::{Engine, History, Quality, Reading, now};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let [plant, data] = &all[..] else {
        return Err("usage: day <plant> <data folder>".into());
    };
    let plant = compile(&Files::load(Path::new(plant))?)
        .plant
        .ok_or("the plant has mistakes")?;
    let engine = Engine::new(&plant);
    let mut history = History::open(Path::new(data), &plant, 30)?;
    let day = 86_400_000;
    let end = now() / day * day;
    let mut readings = vec![Reading::default(); plant.tags.len()];
    for time in (end - day..end).step_by(1000) {
        let second = (time / 1000) as usize;
        for (i, reading) in readings.iter_mut().enumerate() {
            let busy = (i + second) % 2 == 0;
            *reading = Reading {
                raw: if busy {
                    ((i * 7 + second) % 50) as f64 / 2.0
                } else {
                    reading.raw
                },
                time,
                quality: Quality::Good,
            };
        }
        history.append(time, &readings, &engine, &[])?;
    }
    Ok(())
}
