// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The plant at a moment of the past, as the command tells it.

use stationowl_core::json::Json;
use stationowl_core::lang::{Files, compile};
use stationowl_runtime::past::Past;
use stationowl_runtime::{Engine, History, Quality, Reading, date, now};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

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

/// Does not outlive a test that fails.
struct Running(Child, String);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Running {
    fn start(model: &str, folder: &str) -> Running {
        let mut server = Command::new(env!("CARGO_BIN_EXE_stationowl"))
            .args([
                "serve",
                "--simulate",
                "--port",
                "0",
                model,
                "--data",
                folder,
            ])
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

    /// The status and everything until the server ends the answer.
    fn get(&self, target: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(&self.1).unwrap();
        let ask = format!("GET {target} HTTP/1.1\r\nHost: {}\r\n\r\n", self.1);
        stream.write_all(ask.as_bytes()).unwrap();
        let mut all = String::new();
        stream.read_to_string(&mut all).unwrap();
        let (head, body) = all.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, body.to_string())
    }
}

fn number(json: &Json, key: &str) -> f64 {
    match json.get(key) {
        Some(Json::Number(n)) => n.parse().unwrap(),
        other => panic!("{key}: {other:?}"),
    }
}

/// Steps of ten seconds: the pressure goes up and down, and once it is too high.
fn record(data: &Path, begin: i64, steps: std::ops::Range<i64>) {
    let plant = compile(&Files::single("works.plant", PLANT)).plant.unwrap();
    let mut engine = Engine::new(&plant);
    let mut history = History::open(data, &plant, 30).unwrap();
    for step in steps {
        let time = begin + step * 10_000;
        let pressure = if (150..200).contains(&step) {
            180.0
        } else {
            (step % 7) as f64
        };
        let good = |raw| Reading {
            raw,
            time,
            quality: Quality::Good,
        };
        let mut readings = [
            good(pressure),
            good((step / 20 % 2) as f64),
            good((step / 90) as f64),
        ];
        if (200..260).contains(&step) {
            // the value stays as it was
            readings[2].quality = Quality::Offline;
        }
        let events = engine.evaluate(&readings, time);
        history.append(time, &readings, &engine, &events).unwrap();
    }
}

#[test]
fn a_server_replays_what_it_has_recorded() {
    let place =
        Place(std::env::temp_dir().join(format!("stationowl-replay-{}", std::process::id())));
    let (model, data) = (place.0.join("works.plant"), place.0.join("data"));
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(&model, PLANT).unwrap();
    let plant = compile(&Files::single("works.plant", PLANT)).plant.unwrap();
    let begin = now() / 10_000 * 10_000 - 3 * 3_600_000;
    // an hour, an hour in which nobody was looking, ten minutes, and nobody until now
    record(&data, begin, 0..360);
    record(&data, begin, 720..780);
    let (model, folder) = (model.to_str().unwrap(), data.to_str().unwrap());
    let server = Running::start(model, folder);

    // one moment, as the command tells it and as JSON
    let at = begin + 1_600_000;
    let local = date::iso(at + 3 * 3_600_000)[..19].to_string();
    let (code, text) = told(&["past", model, "--data", folder, "--at", &local]);
    assert!(code == 0 && text.contains("A/P/high  active"), "{text}");
    assert_eq!(
        server.get(&format!("/api/past?at={local}&format=text")),
        (200, text)
    );
    let (_, json) = server.get(&format!("/api/past?at={at}&of=A"));
    let json = Json::parse(&json).unwrap();
    assert_eq!(
        (number(&json, "at"), number(&json, "begin")),
        (at as f64, begin as f64)
    );
    assert_eq!(json.get("values").unwrap().as_list().len(), 2);
    assert_eq!(json.get("alarms").unwrap().as_list().len(), 1);
    let (_, json) = server.get(&format!("/api/past?at={at}&of=B"));
    assert!(
        json.contains(r#""alarms":[]"#) && !json.contains("A/P"),
        "{json}"
    );

    // the screen shows it, from the server and from the command
    let (_, svg) = server.get(&format!("/screens/A.svg?at={at}"));
    assert!(svg.contains("180.0 bar"), "{svg}");
    let out = place.0.join("out");
    let out_text = out.to_str().unwrap();
    let render = [
        "render", model, "--data", folder, "--at", &local, "--out", out_text,
    ];
    assert_eq!(told(&render).0, 0);
    assert_eq!(std::fs::read_to_string(out.join("A.svg")).unwrap(), svg);
    assert_eq!(told(&["render", model, "--data", folder]).0, 2);

    for (target, status, why) in [
        ("/api/past", 400, "'at' takes"),
        ("/api/past?at=never", 400, "is no time"),
        ("/api/past?at=2020-01-01", 400, "the first record is of"),
        ("/api/past?at=2120-01-01", 400, "not over yet"),
        ("/screens/A.svg?at=2120-01-01", 400, "not over yet"),
        ("/api/replay?from=2020-01-01", 400, "the first record is of"),
        ("/api/replay?from=2020-01-01&speed=0", 400, "'speed' takes"),
        (
            "/api/replay?from=2020-01-01&speed=NaN",
            400,
            "'speed' takes",
        ),
        (
            "/api/replay?from=2020-01-01&screen=X",
            404,
            "no such screen",
        ),
    ] {
        let (told, text) = server.get(target);
        assert!(
            told == status && text.contains(why),
            "{target}: {told} {text}"
        );
    }

    // the values of some tags only, or of none
    let near = now() - 1000;
    let (_, some) = server.get(&format!("/api/replay?from={near}&of=A"));
    assert!(
        some.contains(r#""tag":"A/P""#) && !some.contains(r#""tag":"B"#),
        "{some}"
    );
    let (_, none) = server.get(&format!("/api/replay?from={near}&values=0"));
    assert!(
        none.contains("event: moment") && !none.contains("event: values"),
        "{none}"
    );

    // from before the alarm to the present, without waiting for the hours in which nobody was there
    let from = begin + 1_200_000;
    let (status, stream) = server.get(&format!("/api/replay?from={from}&speed=900&screen=A"));
    assert_eq!(status, 200);
    let mut known: BTreeMap<String, String> = BTreeMap::new();
    let (mut moments, mut on, mut drawn) = (Vec::new(), Vec::new(), String::new());
    let compare = |at: i64, known: &BTreeMap<String, String>, on: &[String]| {
        let moment = Past::open(&data, &plant, at).unwrap().unwrap().moment();
        for (tag, reading) in plant.tags.iter().zip(&moment.readings) {
            let text = match reading.time > 0 {
                true => format!("{} {}", tag.show(reading.raw), reading.quality),
                false => " none".to_string(),
            };
            assert_eq!(
                known[tag.id().as_str()],
                text,
                "{} at {}",
                tag.id(),
                at - begin
            );
        }
        let then = plant
            .alarms
            .iter()
            .zip(0..)
            .filter(|(_, i)| moment.stands(*i));
        let then: Vec<String> = then.map(|(a, _)| a.id.to_string()).collect();
        assert_eq!(on, then, "at {}", at - begin);
    };
    for message in stream.trim_end().split("\n\n") {
        let (name, body) = message.split_once("\ndata: ").unwrap();
        let body = Json::parse(body).unwrap();
        let word = |one: &Json, key: &str| one.get(key).unwrap().as_text().unwrap().to_string();
        match name {
            "event: moment" => {
                // the one before is complete; near the present more may have come since
                if let Some((at, _)) = moments.last().filter(|(at, _)| *at < begin + 7_800_000) {
                    compare(*at, &known, &on);
                }
                let seen = body.get("seen") == Some(&Json::Bool(true));
                moments.push((number(&body, "at") as i64, seen));
            }
            "event: values" => {
                for one in body.get("values").unwrap().as_list() {
                    let text = format!("{} {}", word(one, "text"), word(one, "quality"));
                    known.insert(word(one, "tag"), text);
                }
            }
            "event: alarms" => {
                let all = body.get("alarms").unwrap().as_list().iter();
                on = all.map(|one| word(one, "id")).collect();
            }
            "event: draw" => drawn += message,
            "event: end" => drawn += "end",
            other => panic!("{other}"),
        }
    }
    assert!(
        drawn.ends_with("end") && drawn.contains("180.0 bar"),
        "{drawn}"
    );
    assert_eq!(moments[0], (from, true));
    assert!(
        moments.windows(2).all(|two| two[0].0 <= two[1].0),
        "{moments:?}"
    );
    // 40 minutes at 900 times the speed are 2.7 s, and then it stands for two seconds
    let hour = moments
        .iter()
        .filter(|(at, seen)| *seen && *at < begin + 3_600_000);
    assert!((8..=16).contains(&hour.count()), "{moments:?}");
    assert!(moments.contains(&(begin + 7_200_000, true)), "{moments:?}");
    let dark = moments.iter().filter(|(_, seen)| !seen).count();
    assert!((10..=24).contains(&dark), "{moments:?}");
    assert!(moments.last().unwrap().1, "{moments:?}");
}
