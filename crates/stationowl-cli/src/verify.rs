// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl verify`: does the plant do what is required of it?

use crate::sim::readings;
use crate::{count, print, usage};
use stationowl_core::lang::requirement::{Present, Requirement, What, parse};
use stationowl_core::lang::scenario::Expectation;
use stationowl_core::lang::{Diagnostic, Files, Severity};
use stationowl_core::lists::{Table, names};
use stationowl_core::model::{Id, Plant};
use stationowl_runtime::{Change, Engine, Subject};
use stationowl_sim::{Run, Simulation};
use std::collections::HashSet;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};

/// More alarms than this within a minute are more than somebody can read.
const FLOOD: usize = 10;

pub fn verify(plant: &Plant, path: &str, csv: bool) -> ExitCode {
    let path = Path::new(path);
    let folder = if path.is_dir() {
        Some(path)
    } else {
        path.parent()
    };
    let files = match Files::of_kind(folder.unwrap_or(path), "req") {
        Ok(files) => files,
        Err(e) => return usage(&e.to_string()),
    };
    let all = match parse(&files, plant) {
        Ok(all) => all,
        Err(diagnostics) => {
            for diagnostic in &diagnostics {
                eprintln!("{}", diagnostic.render(&files));
            }
            eprintln!("failed: {}", count(diagnostics.len(), "error"));
            return ExitCode::from(1);
        }
    };
    let shown = shown(plant);
    let results = in_parallel(&all, |one| faults(plant, &shown, one));
    let met = results.iter().filter(|faults| holds(faults)).count();
    let printed = if csv {
        let row = |(one, faults): (&Requirement, &Vec<Diagnostic>)| {
            let result = if holds(faults) { "met" } else { "not met" };
            let first = faults.first().map_or(String::new(), |d| d.message.clone());
            vec![
                one.id.clone(),
                result.into(),
                one.text.clone(),
                one.source.clone(),
                first,
            ]
        };
        let table = Table {
            columns: names(&["id", "result", "text", "source", "why"]),
            rows: all.iter().zip(&results).map(row).collect(),
        };
        print(&table.to_csv())
    } else {
        let mut out = String::new();
        for (one, faults) in all.iter().zip(&results) {
            let sign = if holds(faults) { "met    " } else { "NOT MET" };
            out += &format!("{sign} {} {}\n", one.id, one.text);
            for fault in faults {
                out += &format!("  {}\n", fault.render(&files).replace('\n', "\n  "));
            }
        }
        print(&format!(
            "{out}verify: {met} of {} met\n",
            count(all.len(), "requirement")
        ))
    };
    if met == all.len() {
        printed
    } else {
        ExitCode::from(1)
    }
}

/// The requirements beside a plant that it does not meet; none where none are written.
pub fn unmet(plant: &Plant, path: &str) -> Result<Vec<String>, ExitCode> {
    let path = Path::new(path);
    let folder = if path.is_dir() {
        path
    } else {
        path.parent().unwrap_or(path)
    };
    let files = Files::of_kind(folder, "req").unwrap_or_default();
    let all = parse(&files, plant).map_err(|diagnostics| {
        for diagnostic in &diagnostics {
            eprintln!("{}", diagnostic.render(&files));
        }
        ExitCode::from(1)
    })?;
    let shown = shown(plant);
    let results = in_parallel(&all, |one| holds(&faults(plant, &shown, one)));
    let unmet = all.iter().zip(results).filter(|(_, met)| !met);
    Ok(unmet
        .map(|(one, _)| format!("{} {}", one.id, one.text))
        .collect())
}

/// Which tag is on which screen; a tag in a frame is on the screen around it.
fn shown(plant: &Plant) -> HashSet<(String, String)> {
    let mut out = HashSet::new();
    for screen in stationowl_layout::screens(plant) {
        for value in stationowl_layout::scene(&screen).values {
            out.insert((screen.id.clone(), value.tag.to_string()));
        }
    }
    out
}

/// As many at a time as there are processors, results in the order of the requirements.
fn in_parallel<T: Send>(all: &[Requirement], work: impl Fn(&Requirement) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let take = || {
            let mut mine = Vec::new();
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(one) = all.get(i) else { break mine };
                mine.push((i, work(one)));
            }
        };
        let workers: Vec<_> = (0..threads.min(all.len()))
            .map(|_| scope.spawn(take))
            .collect();
        let results = workers.into_iter().flat_map(|w| match w.join() {
            Ok(mine) => mine,
            Err(panic) => std::panic::resume_unwind(panic),
        });
        results.collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, result)| result).collect()
}

/// Whether nothing worse than a warning was found.
fn holds(faults: &[Diagnostic]) -> bool {
    faults.iter().all(|f| f.severity != Severity::Error)
}

/// What speaks against a requirement.
fn faults(plant: &Plant, shown: &HashSet<(String, String)>, one: &Requirement) -> Vec<Diagnostic> {
    let mut out: Vec<Diagnostic> = Vec::new();
    for Present { span, what } in &one.present {
        let missing = match what {
            What::Alarm {
                tag,
                op,
                limit,
                priority,
                ..
            } => (!what.alarmed(plant)).then(|| {
                format!("no alarm of priority {priority} or higher at {tag} {op} {limit} or before")
            }),
            What::Condition {
                equipment,
                order,
                tag,
                op,
                limit,
                ..
            } => (!what.held(plant)).then(|| {
                format!("nothing holds {equipment} {order} back until {tag} {op} {limit}")
            }),
            What::Shown { screen, tag } => {
                let there = shown.contains(&(screen.to_string(), tag.to_string()));
                (!there).then(|| format!("{tag} is not on the screen of {screen}"))
            }
        };
        out.extend(missing.map(|m| Diagnostic::error(*span, "P2005", m)));
    }
    if one.scenario.duration > 0.0 {
        run(plant, one, &mut out);
    }
    out
}

fn run(plant: &Plant, one: &Requirement, out: &mut Vec<Diagnostic>) {
    let scenario = &one.scenario;
    let mut simulation = Simulation::new(plant);
    let mut engine = Engine::new(plant);
    let mut run = Run::new(scenario, &[], scenario.duration);
    let mut raised: Vec<(f64, &Id)> = Vec::new();
    loop {
        let time = simulation.time();
        let events = engine.evaluate(
            &readings(plant, &simulation),
            (time * 1000.0).round() as i64,
        );
        for event in events {
            if let (Subject::Alarm(i), Change::Raised) = (&event.subject, event.change) {
                raised.push((time, &plant.alarms[*i].id));
            }
        }
        if !run.moment(&mut simulation) {
            break;
        }
    }
    for failure in &run.report.failures {
        let expectation = &scenario.expectations[failure.expectation];
        out.push(expectation.unmet(plant, failure.time, failure.value));
    }
    for wanted in &scenario.raised {
        let window = wanted.from..=wanted.to;
        if !raised
            .iter()
            .any(|(time, id)| **id == wanted.alarm && window.contains(time))
        {
            let first = raised.iter().find(|(_, id)| **id == wanted.alarm);
            let first = first.map_or("never".to_string(), |(time, _)| {
                format!("first at {time} s")
            });
            let message = format!(
                "{} is not raised from {} s to {} s ({first})",
                wanted.alarm, wanted.from, wanted.to
            );
            out.push(Diagnostic::error(wanted.span, "P2005", message));
        }
    }
    for (i, (time, _)) in raised.iter().enumerate() {
        let within = raised[i..]
            .iter()
            .take_while(|(t, _)| *t < time + 60.0)
            .count();
        if within > FLOOD {
            let message = format!("{within} alarms within a minute from {time} s");
            out.push(Diagnostic::error(one.span, "P2005", message));
            break;
        }
    }
    let trips = &run.report.trips;
    if let [(time, id, _), ..] = trips.as_slice()
        && trips.iter().all(|(_, _, ran)| !ran)
    {
        out.push(Expectation::idle(one.span, id, *time));
    }
}
