// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A plant that is changed while it runs.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Id, Plant};
use stationowl_modbus::{Area, Image, Server, Stations};
use stationowl_runtime::history::{check, journal};
use stationowl_runtime::{
    Act, Addresses, AlarmState, Change, Options, Quality, Runtime, Status, now,
};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

const TEXT: &str = "
unit A
  tank T
  measure level LT, L2 on T range 0..100 %
  alarm LT < 20 % priority high \"Low\"
  alarm LT > 10 % priority low delay 1 s \"Slow\" name slow
  alarm L2 < 20 % priority high \"Low too\"
  source modbus tcp \"d:502\"
    LT input 0 u16
    L2 input 1 u16
";

fn plant(text: &str) -> Plant {
    let outcome = compile(&Files::single("t.plant", text));
    assert!(outcome.plant.is_some(), "{:?}", outcome.diagnostics);
    outcome.plant.unwrap()
}

fn device(words: &[u16]) -> Server {
    let mut image = Image::default();
    image.set(Area::Input, 0, words);
    Server::start("127.0.0.1:0", Stations::from([(1, image)])).unwrap()
}

fn id(text: &str) -> Id {
    Id::parse(text).unwrap()
}

fn status(runtime: &Runtime, alarm: &str) -> Status {
    let mut all = runtime.plant().alarms.iter();
    let place = all.position(|a| a.id.as_str() == alarm).unwrap();
    runtime.alarms().1[place]
}

fn until(what: &str, holds: impl Fn() -> bool) {
    let begun = Instant::now();
    while !holds() {
        assert!(begun.elapsed() < Duration::from_secs(5), "never: {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("stationowl-c{}-{name}", std::process::id()))
}

fn options(server: &Server, data: Option<PathBuf>) -> Options {
    Options {
        addresses: Addresses::from([("d:502".to_string(), server.address().to_string())]),
        period: Duration::from_millis(100),
        data,
        ..Options::default()
    }
}

#[test]
fn what_stays_goes_on_and_what_goes_is_closed() {
    let folder = folder("states");
    let server = device(&[15, 5, 77]);
    let options = options(&server, Some(folder.clone()));
    let first = Runtime::start(plant(TEXT), &options).unwrap();
    until("both raised", || {
        ["A/LT/low", "A/L2/low"].map(|a| status(&first, a).state) == [AlarmState::Active; 2]
    });
    first.act(&id("A/LT/low"), Act::Acknowledge, "ada").unwrap();
    let hour = now() + 3_600_000;
    first
        .act(&id("A/LT/low"), Act::Shelve { until: hour }, "ada")
        .unwrap();
    let before = status(&first, "A/LT/low");
    let events = first.alarms().0;

    // L2 is another register now and has another alarm; L3 is new and stands before the others
    let text = TEXT
        .replace("LT, L2 on T", "L0, LT, L2 on T")
        .replace("L2 < 20 %", "L2 > 50 %")
        .replace("L2 input 1 u16", "L2 input 2 u16\n    L0 input 1 u16");
    let second = first
        .change(plant(&text), &options.addresses, "olaf", 2)
        .unwrap();
    assert!(first.is_over() && !second.is_over());
    assert_eq!(status(&second, "A/LT/low"), before);
    let level = second.store().get(&id("A/LT")).unwrap();
    assert_eq!((level.raw, level.quality), (15.0, Quality::Good));
    // nobody takes the old value of L2 for one of the new register
    assert!(second.store().get(&id("A/L2")).unwrap().raw != 5.0);
    // whoever followed the events must ask again
    assert_eq!(second.events(events), None);
    until("the new ones are read", || {
        ["A/L0", "A/L2"].map(|t| second.store().get(&id(t)).unwrap().raw) == [5.0, 77.0]
    });
    until("the new alarm", || {
        status(&second, "A/L2/high").state == AlarmState::Active
    });
    // the delay of 1 s ran on through the change
    until("the slow one", || {
        status(&second, "A/LT/slow").state == AlarmState::Active
    });
    drop(first);
    assert!(status(&second, "A/LT/low").shelved_until.is_some());
    drop(second);

    // after a restart it is the same
    let third = Runtime::start(plant(&text), &options).unwrap();
    assert_eq!(status(&third, "A/LT/low").state, AlarmState::Acknowledged);
    assert_eq!(status(&third, "A/LT/low").shelved_until, Some(hour));
    drop(third);
    let whole = check(&folder).unwrap();
    assert_eq!((whole.files, whole.old, whole.faults.len()), (2, 0, 0));
    let all = journal(&folder, 0, now(), 100, |_| true).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    let story: Vec<_> = all.iter().map(|e| (e.subject.as_str(), e.change)).collect();
    let removed = story
        .iter()
        .position(|e| *e == ("A/L2/low", Change::Removed));
    let applied = story.iter().position(|e| *e == ("olaf", Change::Applied));
    assert!(removed.is_some() && removed < applied, "{story:?}");
    assert_eq!(all[applied.unwrap()].value, Some(2.0));
}

#[test]
fn twenty_changes_lose_no_scan_of_a_tag_that_stays() {
    let server = device(&[50, 60, 70]);
    let options = Options {
        // a busy computer lets a thread wait for more than 50 ms now and then, which is no fault of a
        // change; plants are read every second
        period: Duration::from_millis(200),
        ..options(&server, None)
    };
    let mut runtime = Runtime::start(plant(TEXT), &options).unwrap();
    // every scan gives LT a time of its own
    let mut seen = BTreeSet::new();
    let mut look = |runtime: &Runtime| {
        let reading = runtime.store().get(&id("A/LT")).unwrap();
        if reading.time > 0 {
            assert_eq!((reading.raw, reading.quality), (50.0, Quality::Good));
            seen.insert(reading.time);
        }
    };
    for turn in 0..20 {
        let begun = Instant::now();
        // not in step with the scans
        while begun.elapsed() < Duration::from_millis(173) {
            look(&runtime);
            std::thread::sleep(Duration::from_millis(1));
        }
        let more = format!("L{}", turn + 10);
        let text = TEXT
            .replace("LT, L2 on", &format!("{more}, LT, L2 on"))
            .replace(
                "    LT input",
                &format!("    {more} input 2 u16\n    LT input"),
            );
        runtime = runtime
            .change(plant(&text), &options.addresses, "ada", turn)
            .unwrap();
        look(&runtime);
    }
    let scans = runtime.load().scans.load(Ordering::Relaxed);
    look(&runtime);
    assert_eq!(runtime.load().late.load(Ordering::Relaxed), 0);
    // a scan may end between counting and looking
    assert!(seen.len() as u64 + 1 >= scans, "{} of {scans}", seen.len());
    assert!(scans >= 15, "{scans}");
}

#[test]
fn a_device_that_comes_is_read_and_one_that_goes_is_left() {
    let (one, two) = (device(&[1, 2]), device(&[3, 4]));
    let mut options = options(&one, None);
    let first = Runtime::start(plant(TEXT), &options).unwrap();
    until("the first", || {
        first.load().scans.load(Ordering::Relaxed) > 1
    });
    let text = TEXT.replace("d:502", "e:502");
    options.addresses = Addresses::from([("e:502".to_string(), two.address().to_string())]);
    let second = first
        .change(plant(&text), &options.addresses, "ada", 2)
        .unwrap();
    until("the second", || {
        second.store().get(&id("A/LT")).unwrap().raw == 3.0
    });
    // the first one cannot be changed once more, and it hears nothing new
    assert!(
        first
            .change(plant(TEXT), &options.addresses, "ada", 3)
            .is_err()
    );
    assert_eq!(first.store().get(&id("A/LT")).unwrap().raw, 1.0);
}
