// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Services from the folder of a server: what is used up, writing down and taking back.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Plant;
use stationowl_runtime::days::Days;
use stationowl_runtime::{Engine, History, Quality, Reading, date, now};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const PLANT: &str = "plant \"Works\"
time utc +03:00
unit A
  pump P1 \"Main pump\"
  filter F from P1
  motor M
  measure hours H on P1 range 0..100000 h
  state RUN on P1 values stopped, running
  state FAN on M values stopped, running
  service OIL \"Change the oil\" on P1 every 60 h or 1 year
  service ELEMENT \"Change the element\" on F every 200 h of P1
  service BELT \"Look at the belt\" on M every 10 starts
source modbus tcp \"10.0.0.1:502\" station 1
  A/H input 0 u32
  A/RUN input 2 u16
  A/FAN input 3 u16
";
const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Ten days and the hours of today: the pump runs from 6 to 12, the fan from 8 to 9.
fn live(folder: &Path, plant: &Plant, today: i64, now: i64) {
    let mut engine = Engine::new(plant);
    let mut history = History::open(folder, plant, 30).unwrap();
    let begin = today - 10 * DAY;
    let times = (begin..now).step_by(5 * MINUTE as usize);
    for time in times.chain([now]) {
        let (day, hour) = ((time - begin) / DAY, (time - begin) % DAY / HOUR);
        let ran = ((time - begin) % DAY - 6 * HOUR).clamp(0, 6 * HOUR);
        let counter = 1000.0 + 6.0 * day as f64 + ran as f64 / HOUR as f64;
        let runs = (6..12).contains(&hour);
        let values = [counter, f64::from(runs), f64::from(hour == 8)];
        let mut readings = values.map(|raw| Reading {
            raw,
            time,
            quality: Quality::Good,
        });
        // it does not answer right now
        if time == now {
            readings[0].quality = Quality::Offline;
        }
        let events = engine.evaluate(&readings, time);
        history.append(time, &readings, &engine, &events).unwrap();
    }
    let mut days = Days::open(folder, plant).unwrap();
    loop {
        match days.look(today + 20 * MINUTE) {
            Some(result) => return result.unwrap(),
            None if days.busy() => std::thread::sleep(Duration::from_millis(2)),
            None => {}
        }
    }
}

fn told(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_stationowl"))
        .args(args)
        .output()
        .unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code().unwrap(), String::from_utf8(text).unwrap())
}

#[test]
fn a_service_is_due_done_and_taken_back() {
    let path = std::env::temp_dir().join(format!("stationowl-service-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    let place = Place(path);
    let (model, data) = (place.0.join("works.plant"), place.0.join("data"));
    fs::create_dir(&data).unwrap();
    fs::write(&model, PLANT).unwrap();
    let plant = compile(&Files::single("t", PLANT)).plant.unwrap();
    let clock = plant.clock.unwrap();
    let today = clock.start(clock.local(now()).0);
    let day = |n: i64| date::day(today + 3 * HOUR + n * DAY);
    live(&data, &plant, today, now());

    let (model, folder) = (model.to_str().unwrap(), data.to_str().unwrap());
    let run = |args: &[&str]| told(&[&["service", model, "--data", folder], args].concat());
    let row = |id: &str| {
        let (code, text) = run(&[]);
        assert_eq!(code, 0, "{text}");
        let line = text.lines().find(|l| l.contains(id));
        let words: Vec<&str> = line.unwrap().split_whitespace().collect();
        words.join(" ")
    };
    // 10 days of six hours, and what it ran today; a start each day
    let (code, text) = run(&[]);
    assert_eq!(code, 0, "{text}");
    let order: Vec<&str> = text
        .lines()
        .skip(1)
        .filter_map(|l| l.split(' ').next())
        .collect();
    assert_eq!(order[..3], ["due", "due", "ok"], "{text}");
    let first = format!("never written down; counted since {}", day(-10));
    let oil = row("A/P1/OIL");
    assert!(
        oil.starts_with("due A/P1/OIL Change the oil 6") && oil.ends_with(&first),
        "{oil}"
    );
    let belt = row("A/M/BELT");
    let hand = format!("due A/M/BELT Look at the belt 10 of 10 starts {first}");
    assert_eq!(belt, hand);

    // done four days ago at noon, when the counter of that day stood still
    let ago = day(-4);
    let (code, text) = run(&[
        "A/P1/OIL",
        "--done",
        "--by",
        "ada",
        "--at",
        &format!("{ago}T13:00"),
        "--note",
        "46 l\tof oil",
    ]);
    assert_eq!(
        (code, text),
        (0, format!("entry 1: A/P1/OIL was done {ago} 13:00, ada\n"))
    );
    let (_, csv) = run(&["A/P1/OIL", "--csv"]);
    let oil: Vec<&str> = csv.lines().nth(1).unwrap().split(',').collect();
    let used: f64 = oil[3].parse().unwrap();
    // three days since, and up to six hours today
    assert!((18.0..=24.1).contains(&used), "{csv}");
    assert_eq!(oil[2], "ok");
    let known: f64 = oil[8].parse().unwrap();
    assert!(known >= 0.99, "{csv}");
    assert_eq!(oil[10..], [&*format!("{ago}T13:00"), "1", "ada"]);
    // the filter has its own
    assert!(row("A/F/ELEMENT").ends_with(&first));

    // somebody has read the counter; it counts from there
    let (code, _) = run(&[
        "A/P1/OIL",
        "--done",
        "--by",
        "ben",
        "--at",
        &day(-2),
        "--hours",
        "1050.5",
    ]);
    assert_eq!(code, 0);
    assert!(row("A/P1/OIL").ends_with(&format!("{} ben", day(-2))));
    // no: it was another pump
    let (code, text) = run(&["--take-back", "2", "--by", "ada"]);
    assert_eq!(
        (code, text.as_str()),
        (0, "entry 2 of A/P1/OIL is taken back\n")
    );
    assert!(row("A/P1/OIL").ends_with(&format!("{ago} ada")));
    // one of before is found in an old book; it changes nothing
    let old = format!("{}T00:00", day(-8));
    let (code, text) = run(&["A/P1/OIL", "--done", "--by", "eve", "--at", &old]);
    let hand = format!("entry 4: A/P1/OIL was done {} 00:00, eve\n", day(-8));
    assert_eq!((code, text), (0, hand));
    assert!(row("A/P1/OIL").ends_with(&format!("{ago} ada")));
    let (_, text) = run(&["A/P1/OIL"]);
    let entries: Vec<&str> = text
        .lines()
        .skip_while(|l| !l.starts_with("entry"))
        .collect();
    assert_eq!(entries.len(), 4, "{text}");
    assert!(entries[1].starts_with("2 ") && entries[1].trim_end().ends_with("taken back by ada"));
    assert!(entries[2].contains("46 l of oil"), "{text}");
    assert!(entries[3].starts_with("4 "), "{text}");

    for (args, says) in [
        (
            &["--take-back", "2", "--by", "ada"][..],
            "ada has taken entry 2 back already",
        ),
        (&["--take-back", "9", "--by", "ada"], "there is no entry 9"),
        (&["--take-back", "1"], "who takes it back"),
        (
            &["A/P1/OIL", "--take-back", "1", "--by", "ada"],
            "stands with --by and --note only",
        ),
        (&["A/P1/OIL", "--done"], "who did it"),
        (&["--done", "--by", "ada"], "needs the service"),
        (&["A/P1", "--done", "--by", "ada"], "there is A/P1/OIL"),
        (&["A/X/OIL"], "no service 'A/X/OIL'"),
        (&["A/P1/OIL", "--by", "ada"], "say more about --done"),
        (
            &["A/P1/OIL", "--done", "--by", "ada", "--at", &day(1)],
            "still to come",
        ),
        (
            &["A/P1/OIL", "--done", "--by", "ada", "--at", "monday"],
            "monday",
        ),
        (
            &["A/P1/OIL", "--done", "--by", "ada", "--hours", "-3"],
            "no number of hours",
        ),
        (
            &["A/M/BELT", "--done", "--by", "ada", "--hours", "3"],
            "no counter of hours",
        ),
    ] {
        let (code, text) = run(args);
        assert!(code == 2 && text.contains(says), "{args:?}: {text}");
    }

    // in the check, in a backup, and a line that somebody changed shows
    let (code, text) = told(&["history", folder, "--check"]);
    let good = "the services are as they were written: 4 lines, now ";
    assert!(code == 0 && text.contains(good), "{text}");
    let (saved, back) = (place.0.join("s.tar"), place.0.join("back"));
    let (saved, back) = (saved.to_str().unwrap(), back.to_str().unwrap());
    assert_eq!(told(&["backup", folder, saved]).0, 0);
    assert_eq!(told(&["restore", saved, back]).0, 0);
    let log = fs::read_to_string(data.join("services.log")).unwrap();
    let kept = fs::read_to_string(Path::new(back).join("data/services.log")).unwrap();
    assert_eq!(kept, log);
    fs::write(data.join("services.log"), log.replace("46 l", "64 l")).unwrap();
    let (code, text) = told(&["history", folder, "--check"]);
    assert!(
        code == 1 && text.contains("services.log:1: this line"),
        "{text}"
    );
}
