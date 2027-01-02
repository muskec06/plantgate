// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What a day was like, out of the files of a server.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Plant;
use stationowl_figures::{Figures, Measure, Of, State};
use stationowl_runtime::figures::read;
use stationowl_runtime::history::restore;
use stationowl_runtime::{Engine, Event, History, Quality, Reading};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder of its own that is gone after the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("stationowl-f{}-{n}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn plant(more: &str) -> Plant {
    let text = format!(
        "unit A
  measure pressure P range 0..200 bar
  state S values stopped, running
  alarm P > 150 bar \"Pressure high\"
{more}source modbus tcp \"10.0.0.1:502\" station 1
  A/P input 0 u16
  A/S input 1 u16
"
    );
    let outcome = compile(&Files::single("t.plant", &text));
    (outcome.plant).unwrap_or_else(|| panic!("{:?}", outcome.diagnostics))
}

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
/// 2026-12-28 21:00, when a day begins three hours ahead of UTC.
const DAY: i64 = 1_798_491_600_000;
const NEXT: i64 = DAY + 24 * HOUR;

struct Server {
    history: History,
    engine: Engine,
}

impl Server {
    fn start(folder: &Path, plant: &Plant) -> Server {
        let mut engine = Engine::new(plant);
        restore(folder, plant, &mut engine).unwrap();
        Server {
            history: History::open(folder, plant, 30).unwrap(),
            engine,
        }
    }

    /// Looks every minute from one time up to another, without that one.
    fn run(&mut self, from: i64, to: i64, bar: Option<f64>, state: f64) {
        for time in (from..to).step_by(MINUTE as usize) {
            let reading = |raw: Option<f64>| Reading {
                raw: raw.unwrap_or(0.0),
                time,
                quality: match raw {
                    Some(_) => Quality::Good,
                    None => Quality::Offline,
                },
            };
            let readings = [reading(bar), reading(bar.map(|_| state))];
            let events = self.engine.evaluate(&readings, time);
            self.write(time, &readings, &events);
        }
    }

    fn write(&mut self, time: i64, readings: &[Reading], events: &[Event]) {
        let history = &mut self.history;
        history
            .append(time, readings, &self.engine, events)
            .unwrap();
    }
}

fn pressure(figures: &Figures) -> &Measure {
    match &figures.tags["A/P"] {
        Of::Measure(m) => m,
        other => panic!("{other:?}"),
    }
}

fn pump(figures: &Figures) -> &State {
    match &figures.tags["A/S"] {
        Of::State(s) => s,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_day_of_the_plant_lies_in_two_files() {
    let folder = Folder::new();
    let plant = plant("");
    let mut server = Server::start(&folder.0, &plant);
    server.run(DAY - 2 * HOUR, DAY + HOUR, Some(160.0), 1.0);
    // over midnight in UTC, which is no beginning of anything
    server.run(DAY + HOUR, DAY + 5 * HOUR, Some(20.0), 0.0);
    server.run(DAY + 5 * HOUR, NEXT + HOUR, Some(50.0), 1.0);
    drop(server);

    let all = read(&folder.0, &plant, &[DAY, NEXT]).unwrap();
    let [day] = &all[..] else {
        panic!("{all:?}");
    };
    let p = pressure(day);
    assert_eq!((day.from, day.to), (DAY, NEXT));
    assert_eq!((day.seen, p.seen), (24 * HOUR, 24 * HOUR));
    assert_eq!(p.sum, (160.0 + 4.0 * 20.0 + 19.0 * 50.0) * HOUR as f64);
    let (low, high) = (p.lowest.unwrap(), p.highest.unwrap());
    assert_eq!((low.value, low.time), (20.0, DAY + HOUR));
    // it was there before, so it is there from the first moment
    assert_eq!((high.value, high.time), (160.0, DAY));
    let s = pump(day);
    assert_eq!(
        (s.values[&0], s.values[&1]),
        ((4 * HOUR, 1), (20 * HOUR, 1))
    );
    // raised on the day before
    let alarm = &day.alarms["A/P/high"];
    assert_eq!((alarm.raised, alarm.on, alarm.open), (0, HOUR, false));
}

#[test]
fn a_time_without_a_server_is_not_seen() {
    let folder = Folder::new();
    let plant = plant("");
    let mut server = Server::start(&folder.0, &plant);
    server.run(DAY, DAY + 2 * HOUR, Some(160.0), 1.0);
    // it ends, and comes back on the next day of UTC, as its first file
    drop(server);
    let mut server = Server::start(&folder.0, &plant);
    server.run(DAY + 6 * HOUR, DAY + 8 * HOUR, Some(160.0), 1.0);
    // and for less time than its silence can be
    drop(server);
    let mut server = Server::start(&folder.0, &plant);
    server.run(DAY + 8 * HOUR + 5 * MINUTE, DAY + 9 * HOUR, Some(10.0), 1.0);
    // the device goes, then the computer sleeps for an hour with the server in it
    server.run(DAY + 9 * HOUR, DAY + 10 * HOUR, None, 1.0);
    server.run(DAY + 11 * HOUR, NEXT, Some(10.0), 1.0);
    drop(server);

    let day = &read(&folder.0, &plant, &[DAY, NEXT]).unwrap()[0];
    let near = |got: i64, wanted: i64| {
        // a value that stays is written every ten minutes: the end is only known so well
        assert!(
            (wanted - 11 * MINUTE..=wanted).contains(&got),
            "{got} {wanted}"
        );
    };
    near(
        day.seen,
        2 * HOUR + 2 * HOUR + 2 * HOUR - 5 * MINUTE + 13 * HOUR - 30 * MINUTE,
    );
    near(pressure(day).seen, 18 * HOUR - 30 * MINUTE);
    let alarm = &day.alarms["A/P/high"];
    assert_eq!((alarm.raised, alarm.open), (1, false));
    near(alarm.on, 4 * HOUR - 10 * MINUTE);
    let device = &day.devices["10.0.0.1:502/1"];
    assert_eq!((device.lost, device.open), (1, false));
    near(device.away, HOUR);
    // it ran whenever somebody looked
    assert_eq!(pump(day).values[&1].1, 0);
}

#[test]
fn somebody_comes_late_and_a_device_while_nobody_looks() {
    let folder = Folder::new();
    let plant = plant("");
    let mut server = Server::start(&folder.0, &plant);
    server.run(DAY, DAY + 4 * HOUR, Some(160.0), 1.0);
    // the second file tells only since when
    let time = DAY + 4 * HOUR;
    let id = &plant.alarms[0].id;
    let event = server.engine.acknowledge(id, "ada", time).unwrap();
    server.write(time, &[], &[event]);
    server.run(time, time + HOUR, None, 1.0);
    drop(server);
    // the device answers again when the next server comes
    let mut server = Server::start(&folder.0, &plant);
    server.run(time + 2 * HOUR, NEXT + HOUR, Some(1.0), 1.0);
    drop(server);
    let day = &read(&folder.0, &plant, &[DAY, NEXT]).unwrap()[0];
    let alarm = &day.alarms["A/P/high"];
    assert_eq!((alarm.acknowledged, alarm.longest), (1, 4 * HOUR));
    let away = day.devices["10.0.0.1:502/1"].away;
    assert!((49 * MINUTE..=HOUR).contains(&away), "{away}");
}

#[test]
fn days_are_one_after_the_other_and_what_is_not_there_is_empty() {
    let folder = Folder::new();
    let plant = plant("  measure temperature T range 0..100 C\n");
    let mut server = Server::start(&folder.0, &plant);
    server.run(DAY + HOUR, NEXT + HOUR, Some(10.0), 0.0);
    drop(server);
    let moments = [
        DAY - 24 * HOUR,
        DAY,
        NEXT,
        NEXT + 24 * HOUR,
        NEXT + 48 * HOUR,
    ];
    let days = read(&folder.0, &plant, &moments).unwrap();
    let seen: Vec<i64> = days.iter().map(|d| d.seen / HOUR).collect();
    assert_eq!(seen, [0, 23, 0, 0]);
    // up to the last thing that was written
    assert_eq!(days[2].seen, 50 * MINUTE);
    let times: Vec<i64> = days.iter().flat_map(|d| [d.from, d.to]).collect();
    assert_eq!(times[0], moments[0]);
    assert!(times[1..7].chunks(2).all(|t| t[0] == t[1]));
    let whole = &read(&folder.0, &plant, &[moments[0], moments[4]]).unwrap()[0];
    let mut sum = days[0].clone();
    days[1..].iter().for_each(|d| sum.add(d));
    assert_eq!(&sum, whole);

    assert!(read(&folder.0, &plant, &[]).unwrap().is_empty());
    assert!(read(&folder.0, &plant, &[DAY]).unwrap().is_empty());
    // a plant that does not know the pump any more cannot say what it was
    let text = "unit A\n  measure pressure P range 0..200 bar\n";
    let other = compile(&Files::single("t.plant", text)).plant.unwrap();
    let days = read(&folder.0, &other, &[DAY, NEXT]).unwrap();
    assert!(days[0].tags.keys().eq(["A/P"]));
}
