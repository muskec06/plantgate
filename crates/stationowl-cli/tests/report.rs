// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Reports that one can calculate by hand, as a command and from a server: two days of a small plant, and
//! a month of a factory of which the values are long deleted.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::calendar::day_number;
use stationowl_core::model::{Id, Plant};
use stationowl_runtime::days::Days;
use stationowl_runtime::history::restore;
use stationowl_runtime::{Engine, History, Ledger, Quality, Reading, days};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const PLANT: &str = "plant \"Works\" tr \"Fabrika\"
time utc +03:00
report DAILY \"Daily report\" tr \"Günlük rapor\" each day values A/P, B/T
report OIL each day of A
report MONTHLY each month
unit A \"Oil\" tr \"Yağ\"
  pump P1 \"Main pump\" tr \"Ana pompa\"
  state RUN on P1 values stopped, running
  measure pressure P \"Pressure\" tr \"Basınç\" range 0..200 bar
  alarm P > 150 bar \"Pressure high\" tr \"Basınç yüksek\"
unit B
  generic S
  meter M from S
  generic L from M
  measure power W on M range 0..100 kW
  measure temperature T \"Room\" range 0..100 C
source modbus tcp \"10.0.0.1:502\" station 1
  A/RUN input 0 u16
  A/P input 1 u16
source modbus tcp \"10.0.0.2:502\" station 7
  B/W input 0 u16
  B/T input 1 u16
";
const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// 2026-12-29 21:00 in UTC, where the 30th begins three hours later.
const FIRST: i64 = 1_798_578_000_000;

struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn place(name: &str) -> Place {
    // a month writes to the disk every quarter of an hour; where it can, it stays in memory
    let memory = PathBuf::from("/dev/shm");
    let base = if memory.is_dir() {
        memory
    } else {
        std::env::temp_dir()
    };
    let path = base.join(format!("stationowl-{name}-{}", std::process::id()));
    fs::create_dir(&path).unwrap();
    Place(path)
}

/// Two days and a quarter of an hour, looked at twice a minute.
fn live(folder: &Path, plant: &Plant) {
    let mut engine = Engine::new(plant);
    let mut history = History::open(folder, plant, 30).unwrap();
    let mut ledger = Ledger::open(folder, plant, 1, FIRST).unwrap();
    let high = Id::parse("A/P/high").unwrap();
    for time in (FIRST..FIRST + 2 * DAY + HOUR / 4).step_by(MINUTE as usize / 2) {
        let minute = (time - FIRST) / MINUTE;
        let between = |from: i64, to: i64| (from * 60..to * 60).contains(&minute);
        let running = between(1, 7) || between(8, 10);
        let bar = if (120..150).contains(&minute) || between(5, 6) {
            160.0
        } else {
            100.0
        };
        let away = (720..765).contains(&minute);
        let warm = 20.0 + (minute / 60) as f64 / 4.0;
        let reading = |raw, good| Reading {
            raw,
            time,
            quality: if good {
                Quality::Good
            } else {
                Quality::Offline
            },
        };
        let readings = [
            reading(f64::from(running), true),
            reading(bar, true),
            reading(10.0, !away),
            reading(warm, !away),
        ];
        let mut events = engine.evaluate(&readings, time);
        if time == FIRST + 310 * MINUTE {
            events.push(engine.acknowledge(&high, "ada", time).unwrap());
        }
        history.append(time, &readings, &engine, &events).unwrap();
        if let Some(result) = ledger.look(time, &readings) {
            result.unwrap();
        }
    }
    let end = FIRST + 2 * DAY + HOUR / 4;
    ledger.save(end).unwrap();
    close(&mut Days::open(folder, plant).unwrap(), end);
    assert_eq!(days::read(folder, 0, end).unwrap().days.len(), 2);
}

/// Until a day is closed that is over.
fn close(days: &mut Days, time: i64) {
    for _ in 0..2000 {
        if let Some(result) = days.look(time) {
            return result.unwrap();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("no day is closed");
}

fn told(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_stationowl"))
        .args(args)
        .output()
        .unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code().unwrap(), String::from_utf8(text).unwrap())
}

const FIRST_DAY: &str =
    "DAILY \"Daily report\" 2026-12-30: 2026-12-30 00:00 to 2026-12-31 00:00, utc +03:00
- did not answer for longest: 10.0.0.2:502/7, 45 min
- most frequent alarm: A/P/high, 2 times
- on for longest: A/P/high, 1 h 30 min

energy
where  kWh    notes
B/M    232.5  from power; 3 % of the time not seen

alarms
alarm     text           priority  raised  on for      acknowledged after
A/P/high  Pressure high  medium    2       1 h 30 min  3 h 10 min

machines
state  label      ran for     starts
A/RUN  Main pump  8 h 00 min  2

devices that did not answer
device/station  times  away for
10.0.0.2:502/7  1      45 min

values
measure  label     lowest  at     mean   highest  at     unit
A/P      Pressure  100.0   00:00  103.8  160.0    02:00  bar
B/T      Room      20.0    00:00  22.9   25.8     23:00  C     3 % of the time not seen
";

/// Does not outlive a test that fails.
struct Running(Child, String);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn serve(model: &str, data: &str) -> Running {
    let args = ["serve", "--simulate", "--port", "0", model, "--data", data];
    let mut server = Command::new(env!("CARGO_BIN_EXE_stationowl"))
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    let mut out = BufReader::new(server.stdout.take().unwrap());
    out.read_line(&mut line).unwrap();
    let address = line.split(' ').next().unwrap();
    let address = address.trim_start_matches("http://").to_string();
    Running(server, address)
}

fn get(server: &Running, target: &str) -> (String, String) {
    let mut stream = TcpStream::connect(&server.1).unwrap();
    let host = &server.1;
    let ask = format!("GET {target} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    stream.write_all(ask.as_bytes()).unwrap();
    let mut all = String::new();
    stream.read_to_string(&mut all).unwrap();
    let (head, body) = all.split_once("\r\n\r\n").unwrap();
    (head.lines().next().unwrap().to_string(), body.to_string())
}

#[test]
fn two_days_are_reported_as_one_calculates_them_by_hand() {
    let place = place("report");
    let at = |name: &str| place.0.join(name).to_str().unwrap().to_string();
    let (model, data) = (at("t.plant"), at("data"));
    fs::write(&model, PLANT).unwrap();
    let plant = compile(&Files::single("t.plant", PLANT)).plant.unwrap();
    live(Path::new(&data), &plant);

    let ask = |more: &[&str]| told(&[&["report", &model, "--data", &data], more].concat());
    let (code, list) = ask(&[]);
    assert_eq!(code, 0, "{list}");
    assert!(
        list.contains("DAILY    Daily report  day    2026-12-30  2026-12-31"),
        "{list}"
    );
    assert_eq!(
        ask(&["DAILY", "--of", "2026-12-30"]),
        (0, FIRST_DAY.to_string())
    );
    // it came again before anybody had acknowledged it, so that took from 02:00 to 05:10
    // the last one that is over, in which nothing happened but what goes on
    let (code, second) = ask(&["DAILY"]);
    assert_eq!(code, 0, "{second}");
    assert!(second.starts_with("DAILY \"Daily report\" 2026-12-31: "));
    assert!(second.contains("B/M    240.0  from power"), "{second}");
    assert!(
        !second.contains("alarm") && !second.contains("device"),
        "{second}"
    );
    // only the unit: neither its energy nor its device
    let (_, oil) = ask(&["OIL", "--of", "2026-12-30"]);
    assert!(oil.contains("A/RUN") && !oil.contains("B/M"), "{oil}");
    assert!(
        !oil.contains("10.0.0.2") && !oil.contains("values"),
        "{oil}"
    );
    // a month has the sum of its days
    let (_, month) = ask(&["MONTHLY"]);
    assert!(month.starts_with("MONTHLY 2026-12: 2026-12-30 00:00 to 2027-01-01 00:00"));
    assert!(month.contains("472.5"), "{month}");
    let (_, csv) = ask(&["DAILY", "--of", "2026-12-30", "--csv", "--all"]);
    for row in [
        "DAILY,2026-12-30,all,,,known,1.000,,",
        "DAILY,2026-12-30,energy,B/M,,taken,232.500,kWh,",
        "DAILY,2026-12-30,alarm,A/P/high,Pressure high,on,1.500,h,",
        "DAILY,2026-12-30,machine,A/RUN,Main pump,ran,8.000,h,",
        "DAILY,2026-12-30,device,10.0.0.2:502/7,,away,0.750,h,",
        "DAILY,2026-12-30,value,A/P,Pressure,highest,160.0,bar,2026-12-30T02:00",
    ] {
        assert!(csv.lines().any(|l| l == row), "{row}\n{csv}");
    }
    for (wrong, text) in [
        (
            &["NONE"][..],
            "no report 'NONE'; it has DAILY, OIL, MONTHLY",
        ),
        (
            &["DAILY", "--of", "2026-12-29"],
            "nothing is kept of 2026-12-29",
        ),
        (&["DAILY", "--of", "yesterday"], "is no time"),
    ] {
        let (code, said) = ask(wrong);
        assert!(code == 2 && said.contains(text), "{code} {said}");
    }

    let server = serve(&model, &data);
    let day = "/api/reports?name=DAILY&at=2026-12-30";
    assert_eq!(get(&server, &format!("{day}&format=text")).1, FIRST_DAY);
    let (status, json) = get(&server, &format!("{day}&lang=tr"));
    assert!(status.ends_with("200 OK"), "{status}");
    for part in [
        r#""label":"Günlük rapor""#,
        r#""after":"2026-12-31""#,
        r#"{"what":"away","id":"10.0.0.2:502/7","time":2700000}"#,
        r#""text":"Basınç yüksek","priority":"medium","raised":2,"on":5400000"#,
        r#""label":"Ana pompa","ran":28800000,"starts":2"#,
        r#""lowest":100,"lowest_at":"2026-12-30T00:00""#,
    ] {
        assert!(json.contains(part), "{part}\n{json}");
    }
    assert!(!json.contains("\"before\""), "{json}");
    let last = get(&server, "/api/reports?name=DAILY").1;
    assert!(
        last.contains(r#""before":"2026-12-30""#) && !last.contains("\"after\":\"2027"),
        "{last}"
    );
    let (_, list) = get(&server, "/api/reports?lang=tr");
    let one = r#"{"name":"DAILY","label":"Günlük rapor","each":"day","first":"2026-12-30""#;
    assert!(list.contains(one), "{list}");
    assert!(get(&server, "/api/reports?name=X").0.contains("400"));
    assert!(get(&server, "/api/plant").1.contains(r#""reports":true"#));
}

/// December 2026 of the factory, looked at every minute. Only three days of values are kept.
fn month(folder: &Path, plant: &Plant) {
    let clock = plant.clock.unwrap();
    let first = clock.start(day_number(2026, 12, 1));
    let hours = |day: i64, hour: i64| ((day - 1) * 24 + hour) * 60;
    // the server is off for five hours of the 24th, and goes on a day into the new year
    let runs = [0..hours(24, 0), hours(24, 5)..hours(33, 0) + 15];
    for run in runs {
        let start = first + run.start * MINUTE;
        let mut engine = Engine::new(plant);
        restore(folder, plant, &mut engine).unwrap();
        let mut history = History::open(folder, plant, 3).unwrap();
        let mut ledger = Ledger::open(folder, plant, 1, start).unwrap();
        let mut closing = Days::open(folder, plant).unwrap();
        let tags: Vec<&str> = plant.tags.iter().map(|t| t.id().as_str()).collect();
        for minute in run {
            let time = first + minute * MINUTE;
            let (day, hour) = (minute / 1440 + 1, minute % 1440 / 60);
            // the 1st is a Tuesday
            let working = (day % 7 != 5 && day % 7 != 6) && (6..18).contains(&hour);
            let hot = [10, 20].contains(&day) && (780..870).contains(&(minute % 1440));
            let away = (hours(15, 10)..hours(15, 12)).contains(&minute);
            let reading = |tag: &&str| {
                let raw = match *tag {
                    "MV/E0/E" => 1e6 + minute as f64 * 200.0 / 60.0,
                    "MV/E0/P" if day == 8 && hour == 10 => 900.0,
                    "MV/E0/P" => 200.0,
                    "LV/F1/P" => 100.0,
                    "MV/T1/TW" if hot => 115.0,
                    "MV/T1/TW" => 60.0,
                    // once, but for longer
                    "MV/T2/TW" if day == 11 => 115.0,
                    "UTIL/D2/RUN" => f64::from(working),
                    "UTIL/D2/P" if working => 30.0,
                    _ => 0.0,
                };
                let quality = match away && tag.starts_with("UTIL/D2/") {
                    true => Quality::Offline,
                    false => Quality::Good,
                };
                Reading { raw, time, quality }
            };
            let readings: Vec<Reading> = tags.iter().map(reading).collect();
            let events = engine.evaluate(&readings, time);
            if minute % 1440 == 13 && minute > 1440 {
                close(&mut closing, time);
                history.hold(closing.needs());
            }
            history.append(time, &readings, &engine, &events).unwrap();
            if let Some(result) = ledger.look(time, &readings) {
                result.unwrap();
            }
        }
    }
}

#[test]
fn a_month_is_what_one_calculates_by_hand() {
    let place = place("month");
    let data = place.0.join("data");
    let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/factory-supply");
    let files = Files::load(&model).unwrap();
    let plant = compile(&files).plant.unwrap();
    month(&data, &plant);
    let left = fs::read_dir(&data).unwrap();
    let left = left.filter(|e| {
        let name = e.as_ref().unwrap().file_name();
        name.to_str().unwrap().starts_with("20")
    });
    assert!(left.count() <= 5, "values are not deleted");

    let (model, data) = (model.to_str().unwrap(), data.to_str().unwrap());
    let args = [
        "report",
        model,
        "--data",
        data,
        "MONTHLY",
        "--of",
        "2026-12-24",
        "--csv",
    ];
    let (code, csv) = told(&[&args[..], &["--all"]].concat());
    assert_eq!(code, 0, "{csv}");
    let figure = |part: &str, id: &str, figure: &str| -> (f64, String) {
        let row = csv.lines().map(|l| l.split(',').collect::<Vec<_>>());
        let mut row = row.filter(|r| (r[2], r[3], r[5]) == (part, id, figure));
        let row = row
            .next()
            .unwrap_or_else(|| panic!("no {part} {id} {figure}"));
        (row[6].parse().unwrap(), row[8].to_string())
    };
    let near = |part: &str, id: &str, what: &str, hand: f64, off: f64| {
        let (told, _) = figure(part, id, what);
        assert!(
            (told - hand).abs() <= off,
            "{id} {what}: {told}, not {hand}"
        );
    };
    let all = 31.0 * 24.0;
    near("all", "", "known", (all - 5.0) / all, 0.001);
    // the counter went on while the server was off, and what it counted is known
    near("energy", "MV/E0/M", "taken", 200.0 * all, 5.0);
    near("energy", "LV/F1/Q", "taken", 100.0 * (all - 5.0), 20.0);
    // 23 working days of twelve hours, without two hours in which the drive did not answer
    near(
        "energy",
        "UTIL/D2/D",
        "taken",
        30.0 * (23.0 * 12.0 - 2.0),
        2.0,
    );
    near("machine", "UTIL/D2/RUN", "ran", 23.0 * 12.0 - 2.0, 0.05);
    near("machine", "UTIL/D2/RUN", "starts", 23.0, 0.0);
    near("device", "10.0.5.33:502/1", "away", 2.0, 0.05);
    near("device", "10.0.5.33:502/1", "lost", 1.0, 0.0);
    near("alarm", "MV/T1/TW/high", "raised", 2.0, 0.0);
    near("alarm", "MV/T1/TW/high", "on", 3.0, 0.05);
    near(
        "value",
        "MV/E0/P",
        "mean",
        200.0 + 700.0 / (all - 5.0),
        0.05,
    );
    let (peak, at) = figure("value", "MV/E0/P", "highest");
    assert_eq!((peak, at.as_str()), (900.0, "2026-12-08T10:00"));
    near("value", "MV/T1/TW", "lowest", 60.0, 0.0);

    // for a person: the last month that is over, and what stands out
    let (_, text) = told(&["report", model, "--data", data, "MONTHLY"]);
    let stands =
        "MONTHLY \"Monthly report\" 2026-12: 2026-12-01 00:00 to 2027-01-01 00:00, utc +03:00
- 1 % of the time was not seen
- did not answer for longest: 10.0.5.33:502/1, 2 h 00 min
- most frequent alarm: MV/T1/TW/high, 2 times
- on for longest: MV/T2/TW/high, 23 h 59 min
";
    assert!(text.starts_with(stands), "{text}");
    let (_, next) = told(&[
        "report",
        model,
        "--data",
        data,
        "MONTHLY",
        "--of",
        "2027-01-20",
    ]);
    assert!(
        next.contains("2027-01-01 00:00 to 2027-01-02 00:00"),
        "{next}"
    );
    assert!(next.contains("- it is not over yet"), "{next}");

    // and the server says the same
    let server = serve(model, data);
    let day = "/api/reports?name=MONTHLY&at=2026-12-01&format=csv";
    assert_eq!(get(&server, day).1, csv);
}
