// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The services of a factory over a year, done in time, late and never, against a calculation by hand: by the
//! command, in reports and from a server.

// what writes the year is a program too, for measuring
#[allow(dead_code)]
#[path = "../../stationowl-runtime/examples/year.rs"]
mod year;

use stationowl_core::lang::{Files, compile};
use stationowl_runtime::{date, now};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;

struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Does not outlive a test that fails.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn told(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_stationowl"))
        .args(args)
        .output()
        .unwrap();
    let text = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
    assert!(out.status.success(), "{args:?}: {text}");
    text
}

#[test]
fn a_year_of_services_is_what_one_calculates_by_hand() {
    let memory = Path::new("/dev/shm");
    let base = match memory.is_dir() {
        true => memory.to_path_buf(),
        false => std::env::temp_dir(),
    };
    let place = Place(base.join(format!("stationowl-year-{}", std::process::id())));
    let data = place.0.join("data");
    fs::create_dir_all(&data).unwrap();
    let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/factory-supply");
    let plant = compile(&Files::load(&model).unwrap()).plant.unwrap();
    let today = year::write(&plant, &data, now()).unwrap();
    let (model, data) = (model.to_str().unwrap(), data.to_str().unwrap());
    // the date of a day of the year, 0 for the first one; the plant is three hours ahead of UTC
    let day = |n: i64| date::day(today + (n - year::DAYS) * DAY + 3 * HOUR);

    let run = |more: &[&str]| told(&[&["service", model, "--data", data], more].concat());
    let done = |id: &str, n: i64, time: &str, more: &[&str]| {
        let at = format!("{}T{time}", day(n));
        run(&[&[id, "--done", "--by", "ada", "--at", &at], more].concat());
    };
    // in time, with what the counter showed: 301 days of twelve hours after 10000
    done("UTIL/D2/D/CLEAN", 300, "18:30", &["--hours", "13612"]);
    // after 250 days of 16 hours it was due; done a month later
    done("UTIL/D3/D/CLEAN", 280, "12:00", &[]);
    // a year over already when this one began
    done("MV/T1/T/OIL", -400, "12:00", &[]);
    done("MV/T1/T/OIL", 50, "12:00", &[]);
    // the wrong transformer, and the right day
    done("MV/T2/T/OIL", 100, "12:00", &[]);
    done("MV/T2/T/OIL", 90, "12:00", &[]);
    run(&["--take-back", "5", "--by", "ada"]);

    let csv = run(&["--csv"]);
    let row = |id: &str, unit: &str| -> Vec<String> {
        let all = csv
            .lines()
            .map(|l| l.split(',').map(str::to_string).collect());
        let mut all = all.filter(|r: &Vec<String>| r[0] == id && r[5] == unit);
        all.next()
            .unwrap_or_else(|| panic!("no {id} {unit}\n{csv}"))
    };
    // state, what is used up before today and how much today can add, what was seen, jumps
    let days = year::DAYS as f64;
    let closings = (5 + 119 * 6) + (5 + 234 * 6);
    let hand = [
        ("UTIL/D2/D/CLEAN", "h", "ok", 64.0 * 12.0, 12.0, 1.0, "0"),
        // from the morning of that day on
        ("UTIL/D3/D/CLEAN", "h", "ok", 85.0 * 16.0, 16.0, 1.0, "0"),
        ("PAINT/D2/D/CLEAN", "h", "due", days * 12.0, 12.0, 1.0, "0"),
        // the server was off for ten days, and nothing in the breaker counts
        (
            "LV/IN1/Q/INSPECT",
            "closings",
            "due",
            f64::from(closings),
            0.0,
            355.0 / 365.0,
            "0",
        ),
        (
            "LV/IN2/Q/INSPECT",
            "closings",
            "ok",
            0.0,
            0.0,
            355.0 / 365.0,
            "0",
        ),
        ("MV/T1/T/OIL", "days", "ok", days - 50.0, 0.0, 1.0, "0"),
        ("MV/T2/T/OIL", "days", "ok", days - 90.0, 0.0, 1.0, "0"),
    ];
    for (id, unit, state, used, more, known, jumps) in hand {
        let row = row(id, unit);
        let (told, seen): (f64, f64) = (row[3].parse().unwrap(), row[8].parse().unwrap());
        assert_eq!(
            (row[2].as_str(), row[9].as_str()),
            (state, jumps),
            "{row:?}"
        );
        assert!((used..=used + more).contains(&told), "{row:?}: not {used}");
        assert!((seen - known).abs() < 0.002, "{row:?}: not {known}");
    }
    // the most overdue first
    let table = run(&[]);
    let first: Vec<&str> = table.lines().skip(1).take(2).collect();
    assert!(
        first[0].contains("PAINT/D2/D") && first[1].contains("LV/IN1/Q"),
        "{table}"
    );
    assert!(table.contains("at least 2128 of 2000 closings"), "{table}");

    // the day on which each of them became due, and the days around it
    let report = |n: i64| {
        let text = told(&[
            "report",
            model,
            "--data",
            data,
            "DAILY",
            "--of",
            &day(n),
            "--all",
        ]);
        let part = text.split("\nmaintenance\n").nth(1).unwrap_or_default();
        part.lines().skip(1).map(str::to_string).collect::<Vec<_>>()
    };
    for (n, id) in [
        // 250 times 16 hours
        (249, "UTIL/D3/D/CLEAN"),
        // 334 times 12 hours are 4008
        (333, "PAINT/D2/D/CLEAN"),
        // 719 until the server was off, then 5, and six times 213
        (343, "LV/IN1/Q/INSPECT"),
    ] {
        let rows = report(n);
        assert_eq!(rows.len(), 1, "{n}: {rows:?}");
        let still = rows[0].contains("became due, still due at the end");
        assert!(rows[0].starts_with(id) && still, "{rows:?}");
        for near in [n - 1, n + 1] {
            assert!(report(near).is_empty(), "{near}: {:?}", report(near));
        }
    }
    for (n, id) in [
        (50, "MV/T1/T/OIL"),
        (90, "MV/T2/T/OIL"),
        (280, "UTIL/D3/D/CLEAN"),
        (300, "UTIL/D2/D/CLEAN"),
    ] {
        let rows = report(n);
        assert!(
            rows.len() == 1 && rows[0].starts_with(id) && rows[0].contains("by ada"),
            "{rows:?}"
        );
    }
    assert!(report(100).is_empty());

    // a server with these files says the same; the counters it has from its devices
    let mut server = Command::new(env!("CARGO_BIN_EXE_stationowl"))
        .args(["serve", "--simulate", "--port", "0", model, "--data", data])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut line = String::new();
    let mut out = BufReader::new(server.stdout.take().unwrap());
    let _server = Running(server);
    out.read_line(&mut line).unwrap();
    let address = line
        .split(' ')
        .next()
        .unwrap()
        .trim_start_matches("http://");
    let get = |target: &str| {
        let mut stream = TcpStream::connect(address).unwrap();
        let ask = format!("GET {target} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
        stream.write_all(ask.as_bytes()).unwrap();
        let mut all = String::new();
        stream.read_to_string(&mut all).unwrap();
        all.split_once("\r\n\r\n").unwrap().1.to_string()
    };
    let others = |csv: &str| {
        let mut rows: Vec<String> = csv.lines().map(str::to_string).collect();
        rows.retain(|l| !l.contains("/CLEAN,"));
        rows
    };
    assert_eq!(others(&get("/api/services?format=csv")), others(&csv));
    let month = format!("&at={}", day(343));
    assert_eq!(
        get(&format!("/api/reports?name=MONTHLY&format=csv{month}")),
        told(&[
            "report",
            model,
            "--data",
            data,
            "MONTHLY",
            "--of",
            &day(343),
            "--csv",
            "--all"
        ])
    );
}
