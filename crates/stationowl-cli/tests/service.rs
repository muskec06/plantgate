// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Services from the folder of a server: what is used up, writing down and taking back.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Plant;
use stationowl_runtime::days::Days;
use stationowl_runtime::services::Shelf;
use stationowl_runtime::{Engine, History, Quality, Reading, date, now};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

const PLANT: &str = "plant \"Works\"
time utc +03:00
report DAILY each day
report MONTHLY each month
report FAN each day of B
unit B
  generic X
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

    /// The status and the text.
    fn ask(&self, head: &str, more: &str, body: &str) -> (u16, String) {
        let mut stream = TcpStream::connect(&self.1).unwrap();
        let (host, length) = (&self.1, body.len());
        let ask = format!(
            "{head} HTTP/1.1\r\nHost: {host}\r\n{more}Content-Length: {length}\r\nConnection: close\r\n\r\n{body}"
        );
        stream.write_all(ask.as_bytes()).unwrap();
        let mut all = String::new();
        stream.read_to_string(&mut all).unwrap();
        let (head, body) = all.split_once("\r\n\r\n").unwrap();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, body.to_string())
    }

    fn get(&self, target: &str) -> String {
        let (status, text) = self.ask(&format!("GET {target}"), "", "");
        assert_eq!(status, 200, "{target}: {text}");
        text
    }

    fn post(&self, target: &str, body: &str) -> (u16, String) {
        let more = format!(
            "Origin: http://{}\r\nContent-Type: application/json\r\n",
            self.1
        );
        self.ask(&format!("POST {target}"), &more, body)
    }
}

#[test]
fn a_server_tells_enters_and_reports() {
    let path = std::env::temp_dir().join(format!("stationowl-services-{}", std::process::id()));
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
    let server = Running::start(model, folder);

    assert_eq!(server.get("/api/services?count=1"), r#"{"due":2,"soon":0}"#);
    assert!(server.get("/api/plant").contains(r#""services":true"#));
    let text = server.get("/api/services?format=text");
    assert!(
        text.starts_with("state") && text.contains("10 of 10 starts"),
        "{text}"
    );
    let all = server.get("/api/services");
    let (due, ok) = (
        all.find("A/M/BELT").unwrap(),
        all.find("A/F/ELEMENT").unwrap(),
    );
    assert!(due < ok && !all.contains("entries"), "{all}");

    // what the days and months say: the pump had its 60 hours and the fan its tenth start yesterday
    let report = |query: &str| server.get(&format!("/api/reports?format=text&all=1&{query}"));
    let yesterday = report("name=DAILY");
    let has = |text: &str, service: &str, what: &str| {
        let words = |l: &str| l.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut lines = text.lines().map(words);
        lines.any(|l| l.starts_with(service) && l.contains(what))
    };
    for service in ["A/P1/OIL", "A/M/BELT"] {
        let what = "became due, still due at the end";
        assert!(has(&yesterday, service, what), "{yesterday}");
    }
    assert!(
        yesterday.contains("2 services were due at the end"),
        "{yesterday}"
    );
    let before = report(&format!("name=DAILY&at={}", day(-2)));
    assert!(
        !before.contains("maintenance") && !before.contains("due"),
        "{before}"
    );
    assert!(!report("name=FAN").contains("maintenance"));

    // one that was due long ago did not become so yesterday, whether it was done then or not
    let old = format!(
        r#"{{"service":"A/P1/OIL","by":"eve","at":"{}"}}"#,
        day(-400)
    );
    assert_eq!(server.post("/api/services/done", &old).0, 200);
    let yesterday = report("name=DAILY");
    assert!(!has(&yesterday, "A/P1/OIL", "due"), "{yesterday}");
    assert!(yesterday.contains("2 services were due at the end"));
    let late = format!(r#"{{"service":"A/P1/OIL","by":"eve","at":"{}"}}"#, day(-1));
    assert_eq!(server.post("/api/services/done", &late).0, 200);
    let yesterday = report("name=DAILY");
    assert!(!has(&yesterday, "A/P1/OIL", "due") && has(&yesterday, "A/P1/OIL", "by eve"));
    for entry in [1, 2] {
        let text = format!(r#"{{"entry":{entry},"by":"eve"}}"#);
        assert_eq!(server.post("/api/services/take-back", &text).0, 200);
    }
    // the page shows what the counter says now, as soon as it was read
    let read = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(50));
        let all = server.get("/api/services?of=A/P1");
        all.contains(r#""counter":"#) && !all.contains(r#""counter":null"#)
    });
    assert!(read);

    // it is written down for yesterday
    let post = |text: String| server.post("/api/services/done", &text);
    let body = format!(
        r#"{{"service":"A/M/BELT","by":"ada","at":"{}T09:30","note":"new belt"}}"#,
        day(-1)
    );
    assert_eq!(post(body), (200, r#"{"entry":5}"#.to_string()));
    assert_eq!(server.get("/api/services?count=1"), r#"{"due":1,"soon":0}"#);
    let one = server.get("/api/services?of=A/M");
    let entry = format!(
        r#""entries":[{{"entry":5,"service":"A/M/BELT","at":"{}T09:30","by":"ada","note":"new belt"}}]"#,
        day(-1)
    );
    assert!(one.contains(&entry) && !one.contains("A/P1"), "{one}");
    let yesterday = report("name=DAILY");
    assert!(
        has(&yesterday, "A/M/BELT", "belt became due"),
        "{yesterday}"
    );
    assert!(!has(&yesterday, "A/M/BELT", "still due"), "{yesterday}");
    let done = format!("done {} 09:30 by ada new belt", day(-1));
    assert!(has(&yesterday, "A/M/BELT", &done), "{yesterday}");
    assert!(
        yesterday.contains("1 service was due at the end"),
        "{yesterday}"
    );
    let csv = server.get("/api/reports?format=csv&name=DAILY");
    let row = format!(
        "service,A/M/BELT,Look at the belt,done-by,ada,,{}T09:30",
        day(-1)
    );
    assert!(
        csv.contains(&row) && csv.contains("A/P1/OIL,Change the oil,open,1,,"),
        "{csv}"
    );
    let json = server.get("/api/reports?name=DAILY");
    assert!(json.contains(r#"{"what":"due","times":1}"#), "{json}");
    let journal = server.get("/api/journal?format=csv");
    assert!(
        journal.contains("A/M/BELT,served,") && journal.contains(",ada"),
        "{journal}"
    );

    // taken back: due again, for the page, the report and the journal
    let back = |text: &str| server.post("/api/services/take-back", text);
    assert_eq!(back(r#"{"entry":5,"by":"ben"}"#).0, 200);
    assert_eq!(server.get("/api/services?count=1"), r#"{"due":2,"soon":0}"#);
    assert!(
        server
            .get("/api/services?of=A/M/BELT")
            .contains(r#""back":"ben""#)
    );
    assert!(!report("name=DAILY").contains("09:30"));
    assert!(
        server
            .get("/api/journal?format=csv")
            .contains("A/M/BELT,taken_back,")
    );
    assert_eq!(back(r#"{"entry":5,"by":"ben"}"#).0, 400);

    for (text, says) in [
        (r#"{"service":"A/M/BELT"}"#.to_string(), "'by'"),
        (r#"{"by":"ada"}"#.to_string(), "'service'"),
        (
            r#"{"service":"A/X","by":"ada"}"#.to_string(),
            "no service 'A/X'",
        ),
        (
            r#"{"service":"A/P1/OIL","by":"ada","hours":"1"}"#.to_string(),
            "'hours'",
        ),
        (
            format!(r#"{{"service":"A/P1/OIL","by":"ada","at":"{}"}}"#, day(2)),
            "still to come",
        ),
    ] {
        let (status, answer) = post(text.clone());
        assert!(status == 400 && answer.contains(says), "{text}: {answer}");
    }
    // from a page of somebody else, and only looking
    let body = r#"{"service":"A/M/BELT","by":"eve"}"#;
    let other = "Origin: http://example.com\r\nContent-Type: application/json\r\n";
    assert_eq!(server.ask("POST /api/services/done", other, body).0, 403);
    assert_eq!(server.ask("GET /api/services/done", "", "").0, 404);
    assert_eq!(
        server.ask("GET /api/services?of=A/X&format=text", "", "").0,
        404
    );
    // the command line writes into the same file while the server runs
    let args = [
        "service", model, "--data", folder, "A/M/BELT", "--done", "--by", "cem",
    ];
    assert_eq!(told(&args).0, 0);
    assert_eq!(server.get("/api/services?count=1"), r#"{"due":1,"soon":0}"#);
}

#[test]
fn closed_days_are_read_again_when_there_is_one_more() {
    let path = std::env::temp_dir().join(format!("stationowl-shelf-{}", std::process::id()));
    let place = Place(path);
    let (full, other) = (place.0.join("full"), place.0.join("other"));
    fs::create_dir_all(&full).unwrap();
    fs::create_dir_all(&other).unwrap();
    let plant = compile(&Files::single("t", PLANT)).plant.unwrap();
    let clock = plant.clock.unwrap();
    live(&full, &plant, clock.start(clock.local(now()).0), now());
    let shelf = Shelf::default();
    assert_eq!(shelf.days(&other, &plant).unwrap().len(), 0);
    for file in fs::read_dir(&full).unwrap() {
        let file = file.unwrap();
        if file.file_name().to_str().unwrap().starts_with("figures-") {
            fs::copy(file.path(), other.join(file.file_name())).unwrap();
        }
    }
    let days = shelf.days(&other, &plant).unwrap();
    assert_eq!(days.len(), 10);
    // and not for nothing
    assert!(Arc::ptr_eq(&days, &shelf.days(&other, &plant).unwrap()));
}
