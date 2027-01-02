// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The days of a server that is killed again and again, then saved and put elsewhere.

use stationowl_core::lang::{Files, compile};
use stationowl_runtime::{Engine, History, Quality, Reading, days, now};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

const PLANT: &str = "time utc +03:00
unit A
  measure pressure P range 0..200 bar
  alarm P > 150 bar \"Pressure high\"
source modbus tcp \"10.0.0.1:502\" station 1
  A/P input 0 u16
";
const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;

fn program(args: &[&str]) -> Command {
    let mut out = Command::new(env!("CARGO_BIN_EXE_stationowl"));
    out.args(args).stdout(Stdio::null()).stderr(Stdio::null());
    out
}

fn said(args: &[&str]) -> String {
    let out = program(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    let text = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
    assert!(out.status.success(), "{args:?}: {text}");
    text
}

#[test]
fn each_day_is_closed_once_by_servers_that_are_killed() {
    let place = std::env::temp_dir().join(format!("stationowl-days-{}", std::process::id()));
    fs::create_dir(&place).unwrap();
    let at = |name: &str| place.join(name).to_str().unwrap().to_string();
    let (model, data) = (at("t.plant"), at("data"));
    fs::write(&model, PLANT).unwrap();
    let plant = compile(&Files::single("t.plant", PLANT)).plant.unwrap();
    let engine = Engine::new(&plant);
    let mut history = History::open(Path::new(&data), &plant, 30).unwrap();
    // five days of local time that are over, and some of the next one
    let first = (now() + 3 * 60 * MINUTE).div_euclid(DAY) * DAY - 3 * 60 * MINUTE - 6 * DAY;
    for time in (first..first + 5 * DAY + 60 * MINUTE).step_by(5 * MINUTE as usize) {
        let raw = (time / MINUTE % 97) as f64;
        let quality = Quality::Good;
        let readings = [Reading { raw, time, quality }];
        history.append(time, &readings, &engine, &[]).unwrap();
    }
    drop(history);

    let args = [
        "serve",
        "--simulate",
        "--port",
        "0",
        &model,
        "--data",
        &data,
    ];
    let closed = || days::read(Path::new(&data), 0, now()).map_or(0, |kept| kept.days.len());
    for n in 0..400 {
        let mut server = program(&args).spawn().unwrap();
        // sooner or later in what it does
        std::thread::sleep(Duration::from_millis(20 + n * 7 % 60 + n / 4 * 10));
        server.kill().unwrap();
        server.wait().unwrap();
        if closed() >= 5 {
            break;
        }
    }
    let kept = days::read(Path::new(&data), 0, now()).unwrap();
    let five = &kept.days[..5];
    let times: Vec<_> = five.iter().map(|d| (d.from - first) / DAY).collect();
    assert_eq!(times, [0, 1, 2, 3, 4]);
    assert!(five.iter().all(|d| d.seen == DAY), "{five:?}");

    let whole = said(&["history", &data, "--check"]);
    let line = "the figures of the days are as they were written: ";
    assert!(whole.contains(line), "{whole}");
    let (file, back) = (at("b.tar"), at("back"));
    said(&["backup", &data, &file]);
    said(&["restore", &file, &back]);
    let again = days::read(&place.join("back/data"), 0, now()).unwrap();
    assert_eq!(again, kept);
    fs::remove_dir_all(&place).unwrap();
}
