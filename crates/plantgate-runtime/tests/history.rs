// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! History on disk: what is written, what a restart finds, and damaged files.

use plantgate_core::lang::{Files, compile};
use plantgate_core::model::{Id, Plant};
use plantgate_runtime::date::DAY;
use plantgate_runtime::history::{Slot, journal, restore, trend};
use plantgate_runtime::{AlarmState, Engine, Event, History, Quality, Reading};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder of its own that is gone after the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("plantgate-h{}-{n}", std::process::id()));
        Folder(path)
    }

    fn names(&self) -> Vec<String> {
        let all = std::fs::read_dir(&self.0).unwrap();
        let mut names: Vec<String> = all
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn plant() -> Plant {
    let text = "
unit A
  measure pressure P range 0..200 bar
  state S values stopped, running, fault
  alarm P > 150 bar \"Pressure high\"
  alarm S == fault \"Fault\"
";
    compile(&Files::single("t.plant", text)).plant.unwrap()
}

fn id(text: &str) -> Id {
    Id::parse(text).unwrap()
}

/// Noon of 2026-12-28.
const NOON: i64 = 1_798_459_200_000;

struct Bench {
    history: History,
    engine: Engine,
}

impl Bench {
    fn new(folder: &Path) -> Bench {
        let plant = plant();
        let mut engine = Engine::new(&plant);
        restore(folder, &plant, &mut engine).unwrap();
        Bench {
            history: History::open(folder, &plant, 3).unwrap(),
            engine,
        }
    }

    fn scan(&mut self, time: i64, bar: Option<f64>, state: f64) {
        let quality = if bar.is_some() {
            Quality::Good
        } else {
            Quality::Offline
        };
        let good = |raw, quality| Reading { raw, time, quality };
        let readings = [
            good(bar.unwrap_or(0.0), quality),
            good(state, Quality::Good),
        ];
        let events = self.engine.evaluate(&readings, time);
        self.history
            .append(time, &readings, &self.engine, &events)
            .unwrap();
    }

    fn did(&mut self, event: Event) {
        self.history
            .append(event.time, &[], &self.engine, &[event])
            .unwrap();
    }
}

fn points(folder: &Path, from: i64, to: i64) -> Vec<(i64, Option<f64>)> {
    let slots = trend(folder, &id("A/P"), from, to, 1_000_000).unwrap();
    slots.iter().map(|s| (s.time - NOON, s.last)).collect()
}

#[test]
fn only_changes_are_written_and_a_peak_is_kept() {
    let folder = Folder::new();
    let mut bench = Bench::new(&folder.0);
    let steps = [
        (0, 10.0),
        (1, 10.04),
        (2, 10.1),
        (3, 10.1),
        (4, 99.0),
        (5, 10.0),
    ];
    for (i, bar) in steps {
        bench.scan(NOON + i * 1000, Some(bar), 1.0);
    }
    bench.scan(NOON + 6000, None, 1.0);
    let all = points(&folder.0, NOON, NOON + 60_000);
    let expected = [
        (0, Some(10.0)),
        (2000, Some(10.1)),
        (4000, Some(99.0)),
        (5000, Some(10.0)),
        (6000, None),
    ];
    assert_eq!(all, expected);
    // in one slot: the peak and the end
    let one = trend(&folder.0, &id("A/P"), NOON, NOON + 5000, 1).unwrap();
    let whole = Slot {
        time: NOON + 5000,
        range: Some((10.0, 99.0)),
        last: Some(10.0),
    };
    assert_eq!(one, [whole]);
    // a window that starts between two changes begins with the value at that time
    assert_eq!(
        points(&folder.0, NOON + 3000, NOON + 3500),
        [(3000, Some(10.1))]
    );
    // an unchanged value is written again after ten minutes
    bench.scan(NOON + 7000, Some(5.0), 1.0);
    bench.scan(NOON + 606_999, Some(5.0), 1.0);
    bench.scan(NOON + 607_000, Some(5.0), 1.0);
    assert_eq!(points(&folder.0, NOON + 7001, NOON + 700_000).len(), 2);
    assert!(
        trend(&folder.0, &id("A/X"), NOON, NOON + 5000, 10)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_restart_continues_alarms_and_values() {
    let folder = Folder::new();
    let mut bench = Bench::new(&folder.0);
    bench.scan(NOON, Some(160.0), 2.0);
    let seen = bench
        .engine
        .acknowledge(&id("A/P/high"), "ada", NOON + 1)
        .unwrap();
    bench.did(seen);
    let quiet = bench
        .engine
        .shelve(&id("A/S/fault"), NOON + 9_000_000, "ada", NOON + 2)
        .unwrap();
    bench.did(quiet);
    drop(bench);

    for round in 1..4 {
        let mut bench = Bench::new(&folder.0);
        let status = bench.engine.status();
        assert_eq!(
            (status[0].state, status[0].since),
            (AlarmState::Acknowledged, NOON + 1)
        );
        assert_eq!(status[1].state, AlarmState::Active);
        assert_eq!(status[1].shelved_until, Some(NOON + 9_000_000));
        // nothing is raised again
        bench.scan(NOON + round * 1000, Some(160.0), 2.0);
    }
    assert_eq!(folder.names().len(), 4);
    let events = journal(&folder.0, NOON, NOON + 10_000, 100, |_| true).unwrap();
    let lines: Vec<String> = events
        .iter()
        .map(|e| format!("{} {}", e.subject, e.change.word()))
        .collect();
    let expected = [
        "A/P/high raised",
        "A/S/fault raised",
        "A/P/high acknowledged",
        "A/S/fault shelved",
    ];
    assert_eq!(lines, expected);
    assert_eq!(events[2].by.as_deref(), Some("ada"));
    assert_eq!(
        journal(&folder.0, NOON, NOON + 10_000, 1, |_| true)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn damaged_files_lose_only_what_is_behind_the_damage() {
    let folder = Folder::new();
    let mut bench = Bench::new(&folder.0);
    for i in 0..10 {
        bench.scan(NOON + i * 1000, Some(i as f64), 1.0);
    }
    drop(bench);
    let path = folder.0.join("2026-12-28.log");
    let whole = std::fs::read(&path).unwrap();
    // cut in the middle of the last record, as after a power failure
    std::fs::write(&path, &whole[..whole.len() - 5]).unwrap();
    assert_eq!(points(&folder.0, NOON, NOON + 60_000).len(), 9);
    // the next run goes on in a new file and leaves the damaged one as it is
    Bench::new(&folder.0).scan(NOON + 20_000, Some(50.0), 1.0);
    assert_eq!(std::fs::read(&path).unwrap().len(), whole.len() - 5);
    assert_eq!(
        points(&folder.0, NOON, NOON + 60_000).last(),
        Some(&(20_000, Some(50.0)))
    );
    // a wrong byte in the middle, an empty file and somebody else's file
    let mut wrong = whole.clone();
    wrong[whole.len() / 2] ^= 1;
    std::fs::write(&path, &wrong).unwrap();
    std::fs::write(folder.0.join("2026-12-28.3.log"), b"").unwrap();
    std::fs::write(
        folder.0.join("2026-12-28.4.log"),
        b"this is a note, not a history",
    )
    .unwrap();
    std::fs::write(folder.0.join("notes.log"), b"x").unwrap();
    let left = points(&folder.0, NOON, NOON + 60_000);
    assert!((2..9).contains(&left.len()), "{left:?}");
    // and the state of the alarms comes from the last file that has one
    let mut bench = Bench::new(&folder.0);
    bench.scan(NOON + 30_000, Some(60.0), 1.0);
    assert!(folder.names().contains(&"2026-12-28.5.log".to_string()));
}

#[test]
fn days_change_old_ones_go_and_clocks_jump_back() {
    let folder = Folder::new();
    std::fs::create_dir_all(&folder.0).unwrap();
    std::fs::write(folder.0.join("keep-me.log"), b"x").unwrap();
    let mut bench = Bench::new(&folder.0);
    bench.scan(NOON, Some(160.0), 1.0);
    // raised and returned at the change of the day: written once, state right in both files
    bench.scan(NOON + DAY / 2, Some(100.0), 2.0);
    assert_eq!(
        folder.names(),
        ["2026-12-28.log", "2026-12-29.log", "keep-me.log"]
    );
    let events = journal(&folder.0, NOON, NOON + DAY, 100, |_| true).unwrap();
    let lines: Vec<String> = events
        .iter()
        .map(|e| format!("{} {}", e.subject, e.change.word()))
        .collect();
    assert_eq!(
        lines,
        ["A/P/high raised", "A/P/high returned", "A/S/fault raised"]
    );
    let fresh = Bench::new(&folder.0);
    assert_eq!(fresh.engine.status()[0].state, AlarmState::Returned);
    assert_eq!(fresh.engine.status()[1].state, AlarmState::Active);

    // three days are kept
    bench.scan(NOON + 3 * DAY, Some(100.0), 2.0);
    assert_eq!(
        folder.names(),
        ["2026-12-29.log", "2026-12-31.log", "keep-me.log"]
    );
    // the clock goes back an hour, then a day
    bench.scan(NOON + 3 * DAY - 3_600_000, Some(100.0), 2.0);
    bench.scan(NOON + 2 * DAY, Some(101.0), 2.0);
    let all = points(&folder.0, NOON + DAY, NOON + 4 * DAY);
    assert!(all.is_sorted_by_key(|p| p.0));
    assert!(all.contains(&(2 * DAY, Some(101.0))));
}
