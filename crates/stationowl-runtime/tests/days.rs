// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Days are closed once, whatever happens to the server.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Plant;
use stationowl_core::model::calendar::Clock;
use stationowl_figures::{Figures, Of};
use stationowl_runtime::date::parse;
use stationowl_runtime::days::{Days, Kept, Name, check, read, span};
use stationowl_runtime::history::restore;
use stationowl_runtime::{Engine, History, Options, Quality, Reading, Runtime, figures, now};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// A folder of its own that is gone after the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("stationowl-d{}-{n}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Folder(path)
    }

    fn figures(&self) -> Vec<PathBuf> {
        let all = std::fs::read_dir(&self.0).unwrap();
        let mut all: Vec<_> = all.map(|e| e.unwrap().path()).collect();
        all.retain(|p| p.to_string_lossy().contains("figures-"));
        all.sort();
        all
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// 2026-12-28 21:00, when a day begins three hours ahead of UTC.
const FIRST: i64 = 1_798_491_600_000;
const EVER: i64 = 7_258_118_400_000;

fn plant(more: &str) -> Plant {
    let text = format!(
        "time utc +03:00
unit A
  measure pressure P \"Oil\" range 0..200 bar
  state S values stopped, running
{more}  alarm P > 150 bar \"Pressure high\"
source modbus tcp \"10.0.0.1:502\" station 1
  A/P input 0 u16
  A/S input 1 u16
"
    );
    let outcome = compile(&Files::single("t.plant", &text));
    (outcome.plant).unwrap_or_else(|| panic!("{:?}", outcome.diagnostics))
}

/// A server that looks every five minutes from one time up to another.
fn run(folder: &Path, plant: &Plant, keep: u32, times: std::ops::Range<i64>) {
    let mut engine = Engine::new(plant);
    restore(folder, plant, &mut engine).unwrap();
    let mut history = History::open(folder, plant, keep).unwrap();
    for time in times.step_by(5 * MINUTE as usize) {
        let hour = (time / HOUR % 24) as f64;
        let values = [hour * 8.0, f64::from(hour > 5.0), 7.0];
        let readings: Vec<_> = (values.iter().take(plant.tags.len()))
            .map(|raw| Reading {
                raw: *raw,
                time,
                quality: Quality::Good,
            })
            .collect();
        let events = engine.evaluate(&readings, time);
        history.append(time, &readings, &engine, &events).unwrap();
    }
}

/// Looks until there is nothing left to do.
fn close(days: &mut Days, time: i64) -> io::Result<()> {
    let mut done = Ok(());
    loop {
        match days.look(time) {
            Some(result) => done = result,
            // however slow the disk is
            None if days.busy() => std::thread::sleep(Duration::from_millis(1)),
            None => return done,
        }
    }
}

fn closed(folder: &Path, plant: &Plant, time: i64) -> Kept {
    close(&mut Days::open(folder, plant).unwrap(), time).unwrap();
    read(folder, 0, EVER).unwrap()
}

fn lengths(kept: &Kept) -> Vec<i64> {
    kept.days.iter().map(|d| (d.to - d.from) / HOUR).collect()
}

#[test]
fn a_day_is_closed_once_wherever_the_server_was_killed() {
    let folder = Folder::new();
    let plant = plant("");
    run(&folder.0, &plant, 30, FIRST - HOUR..FIRST + 3 * DAY + HOUR);
    // not before the last value of a day is surely there
    let end = FIRST + DAY;
    assert_eq!(closed(&folder.0, &plant, end + 11 * MINUTE).days.len(), 1);
    let kept = closed(&folder.0, &plant, end + 3 * DAY);
    // the first file is of the day before, which was seen for an hour
    let moments = [-1, 0, 1, 2, 3].map(|n| FIRST + n * DAY);
    let own = figures::read(&folder.0, &plant, &moments).unwrap();
    assert_eq!(kept.days[..4], own);
    assert_eq!((kept.days[0].seen, kept.days[1].seen), (HOUR, DAY));
    let name = |id: &str| kept.names[id].clone();
    let high = Name::Alarm("Pressure high".to_string(), "medium".to_string());
    assert_eq!(name("A/P"), Name::Measure("Oil".into(), "bar".into()));
    assert_eq!(name("A/P/high"), high);
    let whole = span(&folder.0).unwrap();
    assert_eq!(whole, Some((FIRST - DAY, kept.days.last().unwrap().to)));
    let two = read(&folder.0, FIRST, FIRST + 2 * DAY).unwrap();
    assert_eq!((two.days.len(), two.names), (2, kept.names.clone()));

    // cut anywhere, and a file that is already begun is never gone on with
    let files = folder.figures();
    let first = std::fs::read(&files[0]).unwrap();
    for file in &files[1..] {
        std::fs::remove_file(file).unwrap();
    }
    for cut in (0..first.len()).step_by(37) {
        std::fs::write(&files[0], &first[..cut]).unwrap();
        assert_eq!(
            closed(&folder.0, &plant, end + 3 * DAY),
            kept,
            "cut at {cut}"
        );
        assert_eq!(check(&folder.0).unwrap().faults, [""; 0], "cut at {cut}");
        for file in &folder.figures()[1..] {
            std::fs::remove_file(file).unwrap();
        }
    }
}

#[test]
fn a_closed_day_stays_as_it_was_told() {
    let folder = Folder::new();
    let old = plant("  state GONE values off, on\n");
    run(&folder.0, &old, 30, FIRST..FIRST + DAY + HOUR);
    let mut days = Days::open(&folder.0, &old).unwrap();
    close(&mut days, FIRST + DAY + 13 * MINUTE).unwrap();
    let before = read(&folder.0, 0, EVER).unwrap();
    assert!(before.days[0].tags.contains_key("A/GONE"));

    // it was there for some of the next day, which the new plant does not know
    let new = plant("");
    days.go_on(&new);
    run(
        &folder.0,
        &new,
        30,
        FIRST + DAY + HOUR..FIRST + 2 * DAY + HOUR,
    );
    close(&mut days, FIRST + 2 * DAY + 13 * MINUTE).unwrap();
    let after = read(&folder.0, 0, EVER).unwrap();
    assert_eq!(after.days[0], before.days[0]);
    let Some(Of::State(gone)) = after.days[1].tags.get("A/GONE") else {
        panic!("{:?}", after.days[1]);
    };
    assert!(
        (HOUR - 10 * MINUTE..=HOUR).contains(&gone.seen()),
        "{gone:?}"
    );

    // another zone: one day is short, and none is missing or there twice
    let mut moved = new.clone();
    moved.clock = Some(Clock::default());
    days.go_on(&moved);
    run(
        &folder.0,
        &moved,
        30,
        FIRST + 2 * DAY + HOUR..FIRST + 4 * DAY,
    );
    close(&mut days, FIRST + 4 * DAY).unwrap();
    let all = read(&folder.0, 0, EVER).unwrap();
    assert_eq!(lengths(&all), [24, 24, 3, 24]);
    let gapless = |pair: &[Figures]| pair[0].to == pair[1].from;
    assert!(all.days.windows(2).all(gapless));
}

#[test]
fn what_is_recorded_is_caught_up_before_it_is_deleted() {
    let folder = Folder::new();
    let plant = plant("");
    run(&folder.0, &plant, 30, FIRST..FIRST + 2 * DAY + HOUR);
    // off for ten days, and only one is kept
    let back = FIRST + 12 * DAY;
    let mut days = Days::open(&folder.0, &plant).unwrap();
    assert!(days.look(back).is_none());
    let needed = days.needs();
    assert_eq!(needed, Some(FIRST - DAY));
    let logs = || {
        let all = std::fs::read_dir(&folder.0).unwrap();
        let all = all.map(|e| e.unwrap().file_name().into_string().unwrap());
        all.filter(|n| n.starts_with("20")).count()
    };
    let engine = Engine::new(&plant);
    let mut history = History::open(&folder.0, &plant, 1).unwrap();
    history.hold(needed);
    let before = logs();
    history.append(back, &[], &engine, &[]).unwrap();
    assert_eq!(logs(), before + 1);
    close(&mut days, back).unwrap();
    history.hold(days.needs());
    history.append(back + DAY, &[], &engine, &[]).unwrap();
    assert_eq!(logs(), 2);
    let kept = read(&folder.0, 0, EVER).unwrap();
    let seen: Vec<i64> = kept.days.iter().map(|d| d.seen / HOUR).collect();
    // that nobody looked is told, too
    assert_eq!(seen, [24, 24, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn a_clock_that_was_far_ahead_and_a_disk_that_fails_end_nothing() {
    let folder = Folder::new();
    let plant = plant("");
    run(&folder.0, &plant, 30, FIRST..FIRST + DAY + HOUR);
    let mut days = Days::open(&folder.0, &plant).unwrap();
    close(&mut days, FIRST + 40 * DAY).unwrap();
    // it is set right again
    run(&folder.0, &plant, 30, FIRST + DAY + HOUR..FIRST + 3 * DAY);
    close(&mut days, FIRST + DAY + 20 * MINUTE).unwrap();
    let early = read(&folder.0, 0, EVER).unwrap();
    assert_eq!(early.days[1].seen, 50 * MINUTE);
    close(&mut days, FIRST + 2 * DAY + 20 * MINUTE).unwrap();
    let kept = read(&folder.0, 0, EVER).unwrap();
    // closed too early as never seen, and then as it was
    let seen: Vec<i64> = kept.days.iter().map(|d| d.seen / HOUR).collect();
    assert_eq!((seen.len(), &seen[..3]), (39, &[24, 23, 0][..]));

    // no folder, no day; nothing is held back then, and it is tried again
    let away = folder.0.with_extension("away");
    std::fs::rename(&folder.0, &away).unwrap();
    let later = FIRST + 50 * DAY;
    assert!(close(&mut days, later).is_err());
    assert_eq!(days.needs(), None);
    std::fs::rename(&away, &folder.0).unwrap();
    close(&mut days, later + 2 * MINUTE).unwrap();
    assert!(days.needs().is_some());
    let (_, to) = span(&folder.0).unwrap().unwrap();
    assert_eq!(to, later - DAY);
}

#[test]
fn a_clock_that_was_a_day_ahead_leaves_no_half_day() {
    let folder = Folder::new();
    let plant = plant("");
    run(&folder.0, &plant, 30, FIRST..FIRST + DAY + HOUR);
    let mut days = Days::open(&folder.0, &plant).unwrap();
    let second = FIRST + 2 * DAY + 20 * MINUTE;
    close(&mut days, second).unwrap();
    let seen = || read(&folder.0, 0, EVER).unwrap().days[1].seen;
    assert_eq!(seen(), 50 * MINUTE);
    run(&folder.0, &plant, 30, FIRST + DAY + HOUR..FIRST + 3 * DAY);
    // set right again in the middle of that day
    close(&mut days, FIRST + DAY + 2 * HOUR).unwrap();
    close(&mut days, second).unwrap();
    assert!(seen() > 23 * HOUR);
}

#[test]
fn a_server_closes_the_days_before_it() {
    let folder = Folder::new();
    let plant = plant("");
    let today = now() / DAY * DAY - 3 * HOUR;
    run(&folder.0, &plant, 30, today - 2 * DAY..today - DAY);
    let options = Options {
        data: Some(folder.0.clone()),
        ..Options::default()
    };
    let runtime = Runtime::start(plant, &options).unwrap();
    for _ in 0..500 {
        if read(&folder.0, 0, EVER).unwrap().days.len() > 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(runtime.trouble(), None);
    drop(runtime);
    let kept = read(&folder.0, 0, EVER).unwrap();
    // around midnight the last one is not over for so long
    assert!(kept.days.iter().any(|d| d.seen > 23 * HOUR), "{kept:?}");
}

/// 5,000 tags: what a year takes, and how long a month is read.
#[test]
fn a_year_of_a_large_plant_is_small() {
    let folder = Folder::new();
    let names: Vec<String> = (0..5000).map(|n| format!("P{n}")).collect();
    let text = format!(
        "unit A\n  measure power {} range 0..1000 kW\n",
        names.join(", ")
    );
    let plant = compile(&Files::single("t.plant", &text)).plant.unwrap();
    let engine = Engine::new(&plant);
    let mut history = History::open(&folder.0, &plant, 30).unwrap();
    let start = parse("2026-12-01").unwrap();
    for n in 0..48 * 3 {
        let time = start + n * 10 * MINUTE;
        let readings: Vec<_> = (0..5000)
            .map(|i| Reading {
                raw: ((i * 7919 + n * 104_729) % 100_000) as f64 / 100.0,
                time,
                quality: Quality::Good,
            })
            .collect();
        history.append(time, &readings, &engine, &[]).unwrap();
    }
    let kept = closed(&folder.0, &plant, start + 2 * DAY);
    assert_eq!(kept.days[0].tags.len(), 5000);
    let size = |path: &PathBuf| std::fs::metadata(path).unwrap().len();
    let all: u64 = folder.figures().iter().map(size).sum();
    // ids and names once a month, and each day what it was like
    println!("{all} bytes for one day of 5,000 measures and their names");
    assert!(all < 5000 * 100, "{all} bytes");
}
