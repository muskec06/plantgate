// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Energy on disk: nothing is counted twice, whenever the program ends.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Plant;
use stationowl_energy::report::Group;
use stationowl_energy::{SLOT, Total, sum};
use stationowl_runtime::energy::{Question, check, read, report};
use stationowl_runtime::{Ledger, Quality, Reading};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// A folder of its own that is gone after the test.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("stationowl-e{}-{n}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        Folder(path)
    }

    fn files(&self) -> Vec<(String, Vec<u8>)> {
        let all = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap());
        let mut all: Vec<_> = all
            .map(|e| {
                let name = e.file_name().into_string().unwrap();
                (name, std::fs::read(e.path()).unwrap())
            })
            .collect();
        all.sort();
        all
    }

    fn with(files: &[(String, Vec<u8>)]) -> Folder {
        let out = Folder::new();
        for (name, content) in files {
            std::fs::write(out.0.join(name), content).unwrap();
        }
        out
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const HEAD: &str = "unit A medium power
  meter M to N
  meter O to N
  node N
  measure energy E on M range 0..100000 kWh
  measure power P on M range 0..1000 kW
  measure power Q on O range -1000..1000 kW
source modbus tcp \"10.0.0.1:502\"
  A/E input 0 u32
  A/P input 2 u16
";

fn plant(text: &str) -> Plant {
    let outcome = compile(&Files::single("t.plant", text));
    (outcome.plant).unwrap_or_else(|| panic!("{:?}", outcome.diagnostics))
}

fn usual() -> Plant {
    plant(&format!("{HEAD}  A/Q input 3 i16\n"))
}

/// 2026-12-31 22:00, so that the month ends on the way.
const BEGIN: i64 = 1_798_754_400_000;
/// Between two looks of this test.
const STEP: i64 = 20_000;
const MINUTE: i64 = 60_000;

/// The counter goes with 360 kW, 2 kWh a step; the other one gives 180 kW.
fn readings(time: i64) -> [Reading; 3] {
    let steps = ((time - BEGIN) / STEP) as f64;
    [1000.0 + 2.0 * steps, 360.0, -180.0].map(|raw| Reading {
        raw,
        time,
        quality: Quality::Good,
    })
}

fn start(folder: &Path, plant: &Plant, time: i64) -> Ledger {
    Ledger::open(folder, plant, 1, time).unwrap()
}

fn run(ledger: &mut Ledger, from: i64, to: i64) {
    for time in (from..=to).step_by(STEP as usize) {
        if let Some(done) = ledger.look(time, &readings(time)) {
            done.unwrap();
        }
    }
}

fn total(folder: &Path, tag: &str) -> Total {
    let kept = read(folder, BEGIN, i64::MAX / 2).unwrap();
    sum(&kept.tags[tag], BEGIN, BEGIN + 240 * MINUTE)
}

#[track_caller]
fn near(got: f64, wanted: f64) {
    assert!((got - wanted).abs() < 1e-3, "{got} instead of {wanted}");
}

#[test]
fn quarters_are_kept_over_the_end_of_a_month() {
    let folder = Folder::new();
    let mut ledger = start(&folder.0, &usual(), BEGIN);
    run(&mut ledger, BEGIN, BEGIN + 170 * MINUTE);
    // the quarter that is not over comes from the state, a minute late at most
    near(total(&folder.0, "A/E").forward, 1020.0);
    near(total(&folder.0, "A/Q").back, 510.0);
    let names: Vec<String> = folder.files().into_iter().map(|(name, _)| name).collect();
    let wanted = ["energy-2026-12.log", "energy-2027-01.log", "energy.state"];
    assert_eq!(names, wanted);
    let found = check(&folder.0).unwrap();
    assert_eq!((found.files, found.faults.len()), (2, 0));
    // the power beside a counter is not added up as well
    let kept = read(&folder.0, BEGIN, BEGIN + 60 * MINUTE).unwrap();
    assert_eq!(kept.tags.keys().collect::<Vec<_>>(), ["A/E", "A/Q"]);
    assert_eq!(kept.tags["A/E"].len(), 4);
    assert_eq!(kept.until, BEGIN + 170 * MINUTE);
    for (time, amount) in &kept.tags["A/E"] {
        assert_eq!((time % SLOT, amount.seen), (0, SLOT));
        near(amount.forward, 90.0);
    }
    // the last quarter of the old month stands in the file of the new one
    let new_year = BEGIN + 120 * MINUTE;
    let last = read(&folder.0, new_year - SLOT, new_year - 1).unwrap();
    assert_eq!(last.tags["A/E"].len(), 1);
    // what was written twice, because a disk told an error too late, counts once
    let content = std::fs::read(folder.0.join("energy-2026-12.log")).unwrap();
    let again = folder.0.join("energy-2026-12.2.log");
    std::fs::write(&again, content).unwrap();
    near(total(&folder.0, "A/E").forward, 1020.0);
    std::fs::remove_file(again).unwrap();
    // a changed file shows
    let path = folder.0.join("energy-2026-12.log");
    let mut bytes = std::fs::read(&path).unwrap();
    let at = bytes.len() - 3;
    bytes[at] ^= 1;
    std::fs::write(&path, bytes).unwrap();
    assert_eq!(check(&folder.0).unwrap().faults.len(), 1);
}

/// What a disk can look like when the program is killed while it goes from one state of the folder
/// to the next: the order of writing is state, then file.
fn crashes(before: &[(String, Vec<u8>)], after: &[(String, Vec<u8>)]) -> Vec<Folder> {
    let old = |name: &str| before.iter().find(|(n, _)| n == name).map(|(_, c)| c);
    let state = after.iter().find(|(name, _)| name == "energy.state");
    let mut out = vec![Folder::with(before), Folder::with(after)];
    let mut between = before.to_vec();
    between.retain(|(name, _)| name != "energy.state");
    between.extend(state.cloned());
    for (name, content) in after.iter().filter(|(name, _)| name.ends_with(".log")) {
        let from = old(name).map_or(0, Vec::len);
        if from == content.len() {
            continue;
        }
        between.retain(|(n, _)| n != name);
        for cut in [
            from,
            from + 1,
            (from + content.len()) / 2,
            content.len() - 1,
        ] {
            let mut files = between.clone();
            if cut > 0 {
                files.push((name.clone(), content[..cut].to_vec()));
            }
            out.push(Folder::with(&files));
        }
        between.push((name.clone(), content.clone()));
    }
    // the draft of a state that never was one
    let mut files = before.to_vec();
    files.push(("energy.new".to_string(), vec![1, 2, 3]));
    out.push(Folder::with(&files));
    out
}

#[test]
fn whenever_it_is_killed_nothing_is_counted_twice() {
    let plant = usual();
    let end = BEGIN + 160 * MINUTE;
    let folder = Folder::new();
    let mut ledger = start(&folder.0, &plant, BEGIN);
    // the first look is written at once
    run(&mut ledger, BEGIN, BEGIN);
    let mut before = folder.files();
    let mut tried = 0;
    // over the end of the month
    for time in (BEGIN + STEP..BEGIN + 125 * MINUTE).step_by(STEP as usize) {
        run(&mut ledger, time, time);
        let after = folder.files();
        if after == before {
            continue;
        }
        // the interesting moments: every end of a quarter, and some others
        if (time - BEGIN) % SLOT == 0 || (time - BEGIN) % (7 * MINUTE) == 0 {
            for (i, crashed) in crashes(&before, &after).iter().enumerate() {
                let back = time + [20, 80, 1200][i % 3] * 1000;
                let mut next = start(&crashed.0, &plant, back);
                run(&mut next, back, end);
                // and once more
                let mut last = start(&crashed.0, &plant, end);
                run(&mut last, end, end);
                last.save(end).unwrap();
                let counted = total(&crashed.0, "A/E");
                near(counted.forward + counted.unsure, 960.0);
                assert_eq!(counted.restarts, 0);
                // a power is not known while nobody looks, and never more than it was
                let (power, away) = (total(&crashed.0, "A/Q"), back - time);
                near(power.back, power.seen as f64 * 180.0 / 3_600_000.0);
                let most = end - BEGIN - away;
                assert!(power.seen <= most && power.seen >= most - MINUTE);
                // what was cut is the only fault
                assert!(check(&crashed.0).unwrap().faults.is_empty(), "{i}");
                tried += 1;
            }
        }
        before = after;
    }
    assert!(tried > 80, "{tried}");
}

#[test]
fn a_state_that_is_older_than_the_files_is_not_believed() {
    let folder = Folder::new();
    let mut ledger = start(&folder.0, &usual(), BEGIN);
    run(&mut ledger, BEGIN, BEGIN + 40 * MINUTE);
    let old = std::fs::read(folder.0.join("energy.state")).unwrap();
    run(&mut ledger, BEGIN + 40 * MINUTE, BEGIN + 70 * MINUTE);
    std::fs::write(folder.0.join("energy.state"), old).unwrap();
    near(total(&folder.0, "A/E").forward, 360.0);
    let mut next = start(&folder.0, &usual(), BEGIN + 70 * MINUTE);
    run(&mut next, BEGIN + 70 * MINUTE, BEGIN + 100 * MINUTE);
    // the ten minutes after the last whole quarter are gone, and told
    let total = total(&folder.0, "A/E");
    near(total.forward + total.unsure, 540.0);
    assert_eq!(total.seen, 90 * MINUTE);
}

#[test]
fn a_changed_plant_goes_on_with_what_stays() {
    let folder = Folder::new();
    let mut ledger = start(&folder.0, &usual(), BEGIN);
    run(&mut ledger, BEGIN, BEGIN + 20 * MINUTE);
    // the second meter is another device now
    let text = format!("{HEAD}source modbus tcp \"10.0.0.2:502\"\n  A/Q input 3 i16\n");
    let (mut next, done) = ledger.go_on(&plant(&text), BEGIN + 20 * MINUTE);
    done.unwrap();
    run(&mut next, BEGIN + 20 * MINUTE + STEP, BEGIN + 60 * MINUTE);
    near(total(&folder.0, "A/E").forward, 360.0);
    let other = total(&folder.0, "A/Q");
    assert_eq!(other.seen, 60 * MINUTE - STEP);
    assert_eq!(check(&folder.0).unwrap().files, 2);
    // while it does not run the counter goes; then the plant has no such tag any more
    drop(next);
    let less = plant(
        &text
            .replace("  measure energy E on M range 0..100000 kWh\n", "")
            .replace("  A/E input 0 u32\n", ""),
    );
    let mut last = start(&folder.0, &less, BEGIN + 90 * MINUTE);
    let of = |time| {
        let [_, p, q] = readings(time);
        [p, q]
    };
    for time in (BEGIN + 90 * MINUTE..=BEGIN + 120 * MINUTE).step_by(STEP as usize) {
        last.look(time, &of(time));
    }
    near(total(&folder.0, "A/E").forward, 360.0);
    // now the power of the first meter is all there is
    near(total(&folder.0, "A/P").forward, 180.0);
    assert!(check(&folder.0).unwrap().faults.is_empty());
}

#[test]
fn fast_devices_are_no_broken_counters() {
    let folder = Folder::new();
    let plant = usual();
    let mut ledger = Ledger::open(&folder.0, &plant, 20, BEGIN).unwrap();
    for time in (BEGIN..=BEGIN + 30 * MINUTE).step_by(STEP as usize) {
        let mut all = readings(time);
        all[0].raw *= 20.0;
        ledger.look(time, &all);
    }
    let total = |tag| total(&folder.0, tag);
    near(total("A/E").forward, 3600.0);
    assert_eq!(total("A/E").restarts, 0);
    near(total("A/Q").back, 1800.0);
}

#[test]
fn a_plant_without_energy_writes_nothing() {
    let folder = Folder::new();
    let text = "unit A\n  measure pressure P range 0..9 bar\nsource modbus tcp \"10.0.0.1:502\"\n  A/P input 0 u16\n";
    let mut ledger = start(&folder.0, &plant(text), BEGIN);
    assert!(ledger.look(BEGIN + SLOT, &readings(BEGIN)).is_none());
    ledger.save(BEGIN + SLOT).unwrap();
    assert!(folder.files().is_empty());
    assert!(read(&folder.0, 0, BEGIN).unwrap().tags.is_empty());
}

/// 50 meters of which each has a counter, in the twelfth part of a year.
#[test]
#[ignore = "a measurement: cargo test --release -p stationowl-runtime --test energy -- --ignored --nocapture"]
fn size_of_a_year() {
    let mut text = String::new();
    for i in 1..=50 {
        text += &format!(
            "unit U{i} medium power
  meter M to N
  node N
  measure energy E on M range 0..100000000 kWh
  measure power P on M range 0..1000 kW
  source modbus tcp \"10.0.0.1:502\" station {i}
    E input 0 u64 scale 0.001
    P input 4 u16
"
        );
    }
    let (folder, plant) = (Folder::new(), plant(&text));
    let mut ledger = start(&folder.0, &plant, BEGIN);
    let mut counters = [0.0; 50];
    let quarters = 365 * 96 / 12;
    for look in 0..quarters * 16 {
        let time = BEGIN + look * SLOT / 16;
        let mut all = Vec::new();
        for (i, counter) in counters.iter_mut().enumerate() {
            let load = ((look / 16 * 31 + i as i64 * 17) % 97) as f64;
            *counter += load / 64.0;
            all.extend([*counter, load].map(|raw| Reading {
                raw,
                time,
                quality: Quality::Good,
            }));
        }
        if let Some(done) = ledger.look(time, &all) {
            done.unwrap();
        }
    }
    drop(ledger);
    let files = folder.files();
    let bytes: usize = files.iter().map(|(_, content)| content.len()).sum();
    println!("a year of 50 meters: {:.1} MB", bytes as f64 * 12.0 / 1e6);
    #[expect(clippy::disallowed_methods, reason = "this measures")]
    let started = std::time::Instant::now();
    let kept = read(&folder.0, BEGIN, BEGIN + quarters * SLOT).unwrap();
    #[expect(clippy::disallowed_methods, reason = "this measures")]
    let taken = started.elapsed() * 12;
    println!("read in {taken:.0?}");
    assert_eq!(kept.tags.len(), 50);
}

/// 2027-01-04, a Monday, 00:00 an hour ahead of UTC.
const MONDAY: i64 = 1_799_020_800_000 - 60 * MINUTE;

/// What a shop takes: 100 kW in the early shift, 50 kW in the late one, 20 kW else.
fn shop(time: i64) -> f64 {
    let hours = (time - MONDAY).div_euclid(60 * MINUTE);
    match (hours.div_euclid(24), hours.rem_euclid(24)) {
        (0..=4, 6..=13) => 100.0,
        (0..=3, 22..) | (1..=4, 0..=5) => 50.0,
        // the night of Friday goes on into Saturday
        (4, 22..) | (5, 0..=5) => 50.0,
        _ => 20.0,
    }
}

#[test]
fn a_week_is_what_one_calculates_by_hand() {
    let text = "time utc +01:00
shift EARLY \"Early\" 06:00..14:00 mon..fri
shift NIGHT \"Night\" 22:00..06:00 mon..fri
unit A medium power
  meter M to N
  meter F1 from N
  meter F2 from N
  node N
  measure energy E on M range 0..100000 kWh
  measure power P1 on F1 range 0..1000 kW
  measure power P2 on F2 range 0..1000 kW
source modbus tcp \"10.0.0.1:502\"
  A/E input 0 u32
  A/P1 input 2 u16
  A/P2 input 3 u16
";
    let plant = plant(text);
    let folder = Folder::new();
    let end = MONDAY + 7 * 24 * 60 * MINUTE;
    let mut ledger = start(&folder.0, &plant, MONDAY);
    // the intake counts the shop, 30 kW of offices and 5 kW that nobody measures
    let mut counter = 500.0;
    for time in (MONDAY..=end).step_by(STEP as usize) {
        let of = |raw: f64| Reading {
            raw,
            time,
            quality: Quality::Good,
        };
        let all = [of(counter), of(shop(time)), of(30.0)];
        if let Some(done) = ledger.look(time, &all) {
            done.unwrap();
        }
        counter += (shop(time) + 35.0) * STEP as f64 / 3_600_000.0;
        // the server is started anew on Wednesday at noon
        if time == MONDAY + 60 * 60 * MINUTE {
            ledger.save(time).unwrap();
            drop(ledger);
            ledger = start(&folder.0, &plant, time + 1000);
        }
    }
    ledger.save(end).unwrap();
    let ask = |by: &str| {
        let question = Question {
            from: Some("2027-01-04"),
            to: Some("2027-01-11"),
            by,
            of: "",
        };
        report(&folder.0, &plant, &question, end).unwrap().1
    };
    // five shifts of eight hours each, and what is left of 168 hours
    let shops = [5.0 * 8.0 * 100.0, 5.0 * 8.0 * 50.0, 88.0 * 20.0];
    let hours = [40.0, 40.0, 88.0];
    let week = ask("shift");
    let names: Vec<&str> = week.groups.iter().map(|g| g.period.as_str()).collect();
    assert_eq!(names, ["EARLY", "NIGHT", ""]);
    for ((sums, shop), hours) in week.sums.iter().zip(shops).zip(hours) {
        let wanted = [shop + 35.0 * hours, shop, 30.0 * hours, 5.0 * hours];
        for (sum, wanted) in sums.iter().zip(wanted) {
            assert!((sum.taken - wanted).abs() < 1.0, "{sum:?}, not {wanted}");
            assert!(sum.known > 0.999, "{sum:?}");
        }
    }
    // the night of Friday belongs to Friday
    let days = ask("day,shift");
    let friday = |g: &&Group| g.time == "2027-01-08" && g.period == "NIGHT";
    let at = days.groups.iter().position(|g| friday(&g)).unwrap();
    assert!((days.sums[at][1].taken - 400.0).abs() < 1.0);
    assert!(!(days.groups.iter()).any(|g| g.time == "2027-01-09" && g.period == "NIGHT"));
}
