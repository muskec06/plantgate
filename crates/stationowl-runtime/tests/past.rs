// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The plant at a moment of the past against what was there when it was recorded.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Plant;
use stationowl_runtime::past::{Moment, Past};
use stationowl_runtime::{AlarmState, Engine, History, Quality, Reading, Status, history};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("stationowl-past{}-{n}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const MINUTE: i64 = 60_000;
const DAY: i64 = 1440 * MINUTE;
/// 2026-12-28, 23:00 in UTC: a day ends soon.
const BEGIN: i64 = 1_798_498_800_000;

fn plant(more: &str) -> Plant {
    let text = format!(
        "
unit A
  measure pressure P range 0..1000 bar
  measure level L range 0..1000 %
  state S values stopped, running, fault
  {more}
  alarm P > 800 bar \"Pressure high\"
  alarm L < 200 % \"Level low\"
  alarm S == fault \"Fault\"
"
    );
    compile(&Files::single("t.plant", &text)).plant.unwrap()
}

/// Always the same numbers, without a library.
struct Noise(u64);

impl Noise {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// What was there at one scan.
struct Was {
    time: i64,
    /// By the id of the tag.
    values: Vec<(String, f64, Quality)>,
    alarms: Vec<(String, Status)>,
}

/// Scans every 20 seconds from one minute to another. Values stay as they are for long.
fn run(folder: &Path, plant: &Plant, minutes: std::ops::Range<i64>, noise: &mut Noise) -> Vec<Was> {
    let mut engine = Engine::new(plant);
    history::restore(folder, plant, &mut engine).unwrap();
    let mut history = History::open(folder, plant, 30).unwrap();
    let mut readings = vec![Reading::default(); plant.tags.len()];
    let mut out = Vec::new();
    for step in minutes.start * 3..minutes.end * 3 {
        let time = BEGIN + step * 20_000;
        for reading in &mut readings {
            reading.time = time;
            match noise.below(90) {
                0 => reading.quality = Quality::Offline,
                1 => reading.quality = Quality::Bad,
                2..5 => {
                    reading.raw = noise.below(1000) as f64;
                    reading.quality = Quality::Good;
                }
                _ => {}
            }
        }
        // the state has three values only
        readings[2].raw %= 3.0;
        let mut events = engine.evaluate(&readings, time);
        let alarm = &plant.alarms[noise.below(3) as usize].id;
        match noise.below(40) {
            0 => events.extend(engine.acknowledge(alarm, "ada", time)),
            1 => events.extend(engine.shelve(alarm, 30 * MINUTE, "ada", time)),
            _ => {}
        }
        history.append(time, &readings, &engine, &events).unwrap();
        let tags = plant.tags.iter().zip(&readings);
        let alarms = plant.alarms.iter().zip(engine.status());
        out.push(Was {
            time,
            values: tags
                .map(|(t, r)| (t.id().to_string(), r.raw, r.quality))
                .collect(),
            alarms: alarms.map(|(a, s)| (a.id.to_string(), *s)).collect(),
        });
    }
    out
}

fn same(now: &Plant, moment: &Moment, was: &Was) {
    assert!(moment.seen, "{}", was.time - BEGIN);
    for (tag, reading) in now.tags.iter().zip(&moment.readings) {
        let Some((_, raw, quality)) = was.values.iter().find(|(id, ..)| id == tag.id().as_str())
        else {
            assert_eq!(*reading, Reading::default());
            continue;
        };
        assert_eq!(
            reading.quality,
            *quality,
            "{} at {}",
            tag.id(),
            was.time - BEGIN
        );
        if reading.good().is_some() {
            assert_eq!(reading.raw, *raw, "{} at {}", tag.id(), was.time - BEGIN);
        }
    }
    for (alarm, status) in now.alarms.iter().zip(&moment.alarms) {
        let (_, old) = was
            .alarms
            .iter()
            .find(|(id, _)| id == alarm.id.as_str())
            .unwrap();
        let since = |s: &Status| {
            if s.state == AlarmState::Normal {
                0
            } else {
                s.since
            }
        };
        let of = |s: &Status| (s.state, since(s), s.shelved_until, s.known);
        assert_eq!(status.since, since(status));
        assert_eq!(of(status), of(old), "{} at {}", alarm.id, was.time - BEGIN);
    }
}

#[test]
fn every_moment_is_what_was_there() {
    let folder = Folder::new();
    let (old, now) = (
        plant("measure flow OLD range 0..1000 m3/h"),
        plant("measure flow NEW range 0..1000 m3/h"),
    );
    let mut noise = Noise(42);
    // an outage of two hours over midnight, a restart after a minute, another plant, and the end
    // of a day without one
    let runs = [
        (&old, 0..30),
        (&old, 150..400),
        (&old, 401..700),
        (&now, 701..1700),
    ];
    let mut all: Vec<Vec<Was>> = Vec::new();
    for (plant, minutes) in runs {
        all.push(run(&folder.0, plant, minutes, &mut noise));
    }
    let open = |time: i64| Past::open(&folder.0, &now, time).unwrap();
    assert!(open(BEGIN - 1).is_none());

    // going on from the beginning, and asked for anew here and there
    let mut past = open(BEGIN).unwrap();
    let (mut on, mut silent) = (0, 0);
    for (n, was) in all.iter().flatten().enumerate() {
        past.until(was.time).unwrap();
        let moment = past.moment();
        if !moment.seen {
            // nothing changed any more before a run ended, so nobody can know how long it went on
            let ends =
                |run: &Vec<Was>| (0..5 * MINUTE).contains(&(run.last().unwrap().time - was.time));
            assert!(moment.last < was.time && all.iter().any(ends));
            silent += 1;
            continue;
        }
        same(&now, &moment, was);
        on += (0..3).filter(|i| moment.stands(*i)).count();
        let changed = usize::from(was.time < BEGIN + 701 * MINUTE);
        assert_eq!((moment.missing, moment.others), (changed, changed));
        if n % 37 == 0 {
            assert_eq!(open(was.time).unwrap().moment(), moment);
            // between two scans it is the one before
            let after = open(was.time + 19_999).unwrap().moment();
            let between = Moment {
                time: was.time + 19_999,
                ..moment
            };
            let last = all.iter().any(|run| run.last().unwrap().time == was.time);
            assert!(last || after == between, "{}", was.time - BEGIN);
        }
    }
    assert!(on > 1000 && silent < 20, "{on} {silent}");
    assert_eq!(past.next(), None);

    // nobody was looking after the last record of a run
    for (run, next) in all.iter().zip(&all[1..]) {
        let (last, next) = (run.last().unwrap(), next[0].time);
        for time in [last.time + 15 * MINUTE, next - 1]
            .into_iter()
            .filter(|t| *t < next)
        {
            let mut past = open(last.time).unwrap();
            past.until(time).unwrap();
            for moment in [past.moment(), open(time).unwrap().moment()] {
                assert!(!moment.seen && moment.last <= last.time, "{}", time - BEGIN);
                assert!(moment.readings.iter().all(|r| r.good().is_none()));
                assert!(moment.alarms.iter().all(|a| !a.known));
                // what was good is still told, as what was known before
                let was = last.values.iter().zip(&moment.readings).take(3);
                for ((_, raw, quality), reading) in was {
                    match quality {
                        Quality::Good => {
                            assert_eq!((reading.raw, reading.quality), (*raw, Quality::None));
                            assert!(reading.time > 0);
                        }
                        other => assert_eq!(reading.quality, *other),
                    }
                }
            }
        }
    }
    // after the end of everything too, but not at once: the next value may be on its way
    let end = all[3].last().unwrap().time;
    assert!(open(end + MINUTE).unwrap().moment().seen);
    let later = open(end + 3 * DAY).unwrap().moment();
    assert!(!later.seen && later.last <= end);
}

#[test]
fn quiet_hours_are_seen_and_a_cut_file_ends_where_it_was_cut() {
    let folder = Folder::new();
    let plant = plant("");
    let mut engine = Engine::new(&plant);
    let mut history = History::open(&folder.0, &plant, 30).unwrap();
    let mut scan = |minute: i64, raw: f64| {
        let time = BEGIN + minute * MINUTE;
        let readings = vec![
            Reading {
                raw,
                time,
                quality: Quality::Good
            };
            3
        ];
        let events = engine.evaluate(&readings, time);
        history.append(time, &readings, &engine, &events).unwrap();
    };
    (0..50).for_each(|minute| scan(minute, 1.0));
    let open = |minute: i64| {
        let past = Past::open(&folder.0, &plant, BEGIN + minute * MINUTE).unwrap();
        past.unwrap().moment()
    };
    // written again every ten minutes only
    let moment = open(39);
    assert!(
        moment.seen && moment.last == BEGIN + 30 * MINUTE,
        "{moment:?}"
    );
    assert!(moment.readings.iter().all(|r| r.good() == Some(1.0)));

    let file = folder.0.join("2026-12-28.log");
    let bytes = std::fs::read(&file).unwrap();
    std::fs::write(&file, &bytes[..bytes.len() - 3]).unwrap();
    for (minute, seen) in [(41, true), (42, false), (49, false)] {
        let moment = open(minute);
        assert_eq!((moment.seen, moment.last), (seen, BEGIN + 30 * MINUTE));
    }
    std::fs::write(&file, &bytes[..40]).unwrap();
    assert!(
        Past::open(&folder.0, &plant, BEGIN + DAY)
            .unwrap()
            .is_none()
    );
}

#[test]
fn every_file_says_everything_anew() {
    let folder = Folder::new();
    let (with, without) = (plant("measure flow F range 0..1000 m3/h"), plant(""));
    // nothing is taken over from the run before: its last events may be lost with the computer
    let scan = |plant: &Plant, minutes: &[i64], raw: f64| {
        let mut engine = Engine::new(plant);
        let mut history = History::open(&folder.0, plant, 30).unwrap();
        for minute in minutes {
            let time = BEGIN + minute * MINUTE;
            let good = |raw| Reading {
                raw,
                time,
                quality: Quality::Good,
            };
            let mut readings = vec![good(raw); plant.tags.len()];
            readings[2].raw = 0.0;
            let events = engine.evaluate(&readings, time);
            history.append(time, &readings, &engine, &events).unwrap();
        }
    };
    scan(&with, &[0, 1, 2], 900.0);
    scan(&without, &[3, 4], 500.0);
    // the computer slept in between
    scan(&with, &[5, 6, 36, 37], 500.0);

    let mut past = Past::open(&folder.0, &with, BEGIN).unwrap().unwrap();
    let mut at = |minute: i64| {
        past.until(BEGIN + minute * MINUTE).unwrap();
        past.moment()
    };
    let flow = with
        .tags
        .iter()
        .position(|t| t.id().as_str() == "A/F")
        .unwrap();
    let first = at(0);
    assert!(first.stands(0) && first.readings[flow].good() == Some(900.0));
    let second = at(3);
    assert!(!second.stands(0) && second.readings[flow] == Reading::default());
    assert_eq!((second.missing, second.others), (1, 0));
    assert_eq!(at(5).readings[flow].good(), Some(500.0));
    assert!(!at(20).seen && at(36).seen);
}
