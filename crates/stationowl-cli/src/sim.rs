// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl sim`: a plant over simulated time, as a table and a verdict.

use crate::serve::Served;
use crate::{count, load, usage, write};
use stationowl_core::lang::Files;
use stationowl_core::lang::scenario::{self, Scenario};
use stationowl_core::lists::Table;
use stationowl_core::model::{Id, Plant, Tag};
use stationowl_runtime::{Engine, Quality, Reading};
use stationowl_sim::{Run, Simulation};
use std::process::ExitCode;

/// Values shown when nothing says which.
const TAGS: usize = 8;
/// Rows of a table when nothing says how many.
const ROWS: f64 = 12.0;
/// Longest run, a simulated week.
const LONGEST: f64 = 7.0 * 86_400.0;

pub fn sim(
    plant: &Plant,
    settings: &[(&str, &str)],
    csv: bool,
    serve: bool,
    alarms: bool,
) -> ExitCode {
    let setting = |key: &str| {
        settings
            .iter()
            .rev()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| *v)
    };
    let mut seconds = [None, None];
    for (slot, key) in seconds.iter_mut().zip(["--for", "--every"]) {
        if let Some(text) = setting(key) {
            match text.parse::<f64>() {
                Ok(n) if (0.1..=LONGEST).contains(&n) => *slot = Some(n),
                _ => return usage(&format!("'{key}' takes seconds from 0.1 to {LONGEST}")),
            }
        }
    }
    let [duration, every] = seconds;
    let whole = |key: &str, default: u32, most: u32| match setting(key).map(str::parse::<u32>) {
        None => Ok(default),
        Some(Ok(n)) if serve && (1..=most).contains(&n) => Ok(n),
        Some(_) if !serve => Err(usage(&format!("'{key}' needs --serve"))),
        Some(_) => Err(usage(&format!(
            "'{key}' takes a whole number from 1 to {most}"
        ))),
    };
    let (port, speed) = match (
        whole("--port-base", 5020, 65_535),
        whole("--speed", 1, 1000),
    ) {
        (Ok(port), Ok(speed)) => (port as u16, speed),
        (Err(code), _) | (_, Err(code)) => return code,
    };

    if serve && alarms {
        return usage("'--alarms' and '--serve' do not go together");
    }
    if serve && every.is_some() && duration.is_none() && setting("--scenario").is_none() {
        return usage("'--every' needs an end when serving: add --for or --scenario");
    }

    let mut scenario = Scenario {
        // served without an end, unless one is asked for
        duration: duration.unwrap_or(if serve { f64::INFINITY } else { 60.0 }),
        ..Scenario::default()
    };
    let mut files = None;
    if let Some(path) = setting("--scenario") {
        if duration.is_some() {
            return usage("a scenario says itself how long it runs; leave --for out");
        }
        let loaded;
        (loaded, scenario) = match read_scenario(plant, path) {
            Ok(read) => read,
            Err(code) => return code,
        };
        files = Some(loaded);
    }
    let tags = match chosen(plant, &scenario, setting("--tags")) {
        Ok(tags) => tags,
        Err(code) => return code,
    };

    let ids: Vec<Id> = tags.iter().map(|t| t.id().clone()).collect();
    let every = every.unwrap_or((scenario.duration / ROWS).ceil().max(1.0));
    let mut simulation = Simulation::new(plant);
    let mut events = String::new();
    let report = if serve {
        let run = Run::new(&scenario, &ids, every);
        let mut served = match Served::open(plant, &simulation, Some(port)) {
            Ok(served) => served,
            Err(code) => return code,
        };
        write(&served.describe());
        served.drive(&mut simulation, run, speed)
    } else {
        let mut run = Run::new(&scenario, &ids, every);
        let mut engine = Engine::new(plant);
        loop {
            if alarms {
                let time = (simulation.time() * 1000.0).round() as i64;
                for event in engine.evaluate(&readings(plant, &simulation), time) {
                    events.push_str(&format!(
                        "{} s {}\n",
                        simulation.time(),
                        engine.describe(&event)
                    ));
                }
            }
            if !run.moment(&mut simulation) {
                break run.report;
            }
        }
    };

    let mut columns = vec!["time_s".to_string()];
    columns.extend(ids.iter().map(Id::to_string));
    let row = |(time, values): &(f64, Vec<f64>)| {
        let shown = tags.iter().zip(values).map(|(tag, value)| tag.show(*value));
        std::iter::once(time.to_string()).chain(shown).collect()
    };
    let table = Table {
        columns,
        rows: report.rows.iter().map(row).collect(),
    };
    let mut written = write(&if csv {
        table.to_csv()
    } else {
        table.to_text(usize::MAX)
            + "
"
    });

    let mut out = events;
    if !out.is_empty() {
        out.push('\n');
    }
    for failure in &report.failures {
        let expectation = &scenario.expectations[failure.expectation];
        let diagnostic = expectation.unmet(plant, failure.time, failure.value);
        if let Some(files) = &files {
            out.push_str(&diagnostic.render(files));
            out.push('\n');
        }
    }
    let (failed, all) = (report.failures.len(), scenario.expectations.len());
    let done = format!(
        "{} s simulated, {}",
        scenario.duration,
        count(scenario.events.len(), "event")
    );
    out.push_str(&match (failed, all) {
        (0, _) => format!("ok: {done}, {} met\n", count(all, "expectation")),
        _ => format!(
            "failed: {done}, {failed} of {} not met\n",
            count(all, "expectation")
        ),
    });
    // a CSV on stdout stays a CSV
    if csv {
        eprint!("{out}");
    } else {
        written &= write(&out);
    }
    ExitCode::from(match written {
        true => u8::from(failed > 0),
        false => 2,
    })
}

/// The tags of `--tags`, or those the scenario talks about, or the first few.
fn chosen<'a>(
    plant: &'a Plant,
    scenario: &Scenario,
    asked: Option<&str>,
) -> Result<Vec<&'a Tag>, ExitCode> {
    let Some(asked) = asked else {
        let mut tags: Vec<&Tag> = Vec::new();
        for expectation in &scenario.expectations {
            if let Some(tag) = plant.tag(&expectation.tag)
                && !tags.contains(&tag)
            {
                tags.push(tag);
            }
        }
        if tags.is_empty() {
            tags = plant.tags.iter().collect();
        }
        tags.truncate(TAGS);
        return Ok(tags);
    };
    let find = |name: &str| {
        let found = plant.tags.iter().find(|t| t.id().as_str() == name);
        found.ok_or_else(|| usage(&format!("no measure or state '{name}' in the plant")))
    };
    asked.split(',').map(str::trim).map(find).collect()
}

/// The simulated values as a collector would report them.
pub fn readings(plant: &Plant, simulation: &Simulation) -> Vec<Reading> {
    let time = (simulation.time() * 1000.0).round() as i64;
    let read = |tag: &Tag| match simulation.value(tag.id()) {
        Some(raw) => Reading {
            raw,
            time,
            quality: Quality::Good,
        },
        None => Reading::default(),
    };
    plant.tags.iter().map(read).collect()
}

pub fn read_scenario(plant: &Plant, path: &str) -> Result<(Files, Scenario), ExitCode> {
    let files = load(path)?;
    match scenario::parse(&files, plant) {
        Ok(scenario) => Ok((files, scenario)),
        Err(diagnostics) => {
            for diagnostic in &diagnostics {
                eprintln!("{}", diagnostic.render(&files));
            }
            eprintln!("failed: {}", count(diagnostics.len(), "error"));
            Err(ExitCode::from(1))
        }
    }
}
