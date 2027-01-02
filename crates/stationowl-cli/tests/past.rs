// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The plant at a moment of the past, as the command tells it.

use stationowl_core::lang::{Files, compile};
use stationowl_runtime::{Engine, History, Quality, Reading};
use std::path::PathBuf;
use std::process::Command;

const PLANT: &str = "plant \"Works\"
time utc +03:00
unit A
  pump P1 \"Main pump\"
  measure pressure P on P1 range 0..200 bar \"Outlet\"
  state RUN on P1 values stopped, running
  alarm P > 150 bar priority high \"Pressure high\"
unit B
  measure level L range 0..100 %
source modbus tcp \"10.0.0.1:502\" station 1
  A/P input 0 u16
  A/RUN input 1 u16
  B/L input 2 u16
";

struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The code, and what came on either output.
fn told(args: &[&str]) -> (i32, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_stationowl"));
    let out = command.args(args).output().unwrap();
    let text = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
    (out.status.code().unwrap(), text)
}

#[test]
fn a_moment_is_told() {
    let place =
        Place(std::env::temp_dir().join(format!("stationowl-moment-{}", std::process::id())));
    let (model, data) = (place.0.join("works.plant"), place.0.join("data"));
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(&model, PLANT).unwrap();
    let plant = compile(&Files::single("works.plant", PLANT)).plant.unwrap();
    // 06:00 at the plant on 2026-12-28
    let begin = 1_798_426_800_000;
    let mut engine = Engine::new(&plant);
    let mut history = History::open(&data, &plant, 30).unwrap();
    for minute in 0..60 {
        let time = begin + minute * 60_000;
        let raws = [if minute < 30 { 100.0 } else { 160.0 }, 1.0, 40.0];
        let quality = |tag| match (tag, minute) {
            (2, 40..) => Quality::Offline,
            _ => Quality::Good,
        };
        let all = raws.into_iter().enumerate();
        let readings: Vec<Reading> = all
            .map(|(i, raw)| Reading {
                raw,
                time,
                quality: quality(i),
            })
            .collect();
        let events = engine.evaluate(&readings, time);
        history.append(time, &readings, &engine, &events).unwrap();
    }
    let (model, data) = (model.to_str().unwrap(), data.to_str().unwrap());
    let past = |at: &str, more: &[&str]| {
        told(&[&["past", model, "--data", data, "--at", at], more].concat())
    };
    let (code, text) = past("2026-12-28T06:10", &[]);
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text,
        "2026-12-28 06:10:00 at the plant
no alarm was on

tag    value    unit  quality  label
A/P    100.0    bar   good     Outlet
A/RUN  running        good
B/L    40.0     %     good
"
    );
    // UTC is understood too, and a device that did not answer has no value
    let (_, text) = past("2026-12-28T03:45Z", &[]);
    let alarm = "A/P/high  active  2026-12-28 06:30:00  high      Pressure high";
    assert!(
        text.starts_with("2026-12-28 06:45:00 at the plant\n\nalarm "),
        "{text}"
    );
    assert!(
        text.contains(alarm) && text.contains("B/L             %     offline\n"),
        "{text}"
    );

    // one unit, one equipment; an id is not the beginning of a word
    let (_, text) = past("2026-12-28T06:45", &["B"]);
    assert!(
        text.contains("no alarm was on\n") && !text.contains("A/"),
        "{text}"
    );
    let (_, text) = past("2026-12-28T06:45", &["A/P1", "--csv"]);
    assert_eq!(
        text,
        "tag,value,unit,quality,label\nA/P,160.0,bar,good,Outlet\nA/RUN,running,,good,\n"
    );
    let (_, text) = past("2026-12-28T06:45", &["--alarms", "--csv"]);
    assert_eq!(text.lines().count(), 2, "{text}");

    // nobody was looking
    let (code, text) = past("2026-12-28T12:00", &["A"]);
    let unseen = "nobody was looking: what follows is what was known before, at 2026-12-28 06:5";
    assert!(code == 0 && text.contains(unseen), "{text}");
    assert!(text.contains("A/P    160.0    bar   unseen "), "{text}");

    for (at, more, why) in [
        (
            "2026-12-28T05:59",
            &[][..],
            "the first record is of 2026-12-28 06:00:00",
        ),
        ("2126-01-01", &[], "is not over yet"),
        ("yesterday", &[], "is no time"),
        ("2026-12-28T06:45", &["A/P2"], "'A/P2' has no values"),
    ] {
        let (code, text) = past(at, more);
        assert!(code == 2 && text.contains(why), "{text}");
    }
    assert!(
        told(&["past", model, "--data", data])
            .1
            .contains("needs a time")
    );
    assert!(
        told(&["past", model, "--at", "2026-12-28"])
            .1
            .contains("needs the folder")
    );

    // what was recorded belongs to another plant
    let changed = PLANT
        .replace("measure level L", "measure level LEVEL")
        .replace("B/L ", "B/LEVEL ");
    std::fs::write(model, changed).unwrap();
    let (_, text) = past("2026-12-28T06:45", &[]);
    assert!(
        text.contains("1 value of today not recorded") && text.contains("1 value recorded that"),
        "{text}"
    );
}
