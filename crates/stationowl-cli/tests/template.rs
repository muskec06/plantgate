// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Every template is clean when it is used, answers when it is simulated, and is what its manual
//! says.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Plant, Point};

const PROGRAM: &str = env!("CARGO_BIN_EXE_stationowl");
const NAMES: [&str; 4] = [
    "energy-meter",
    "feeder-relay",
    "transformer-monitor",
    "drive",
];

/// All of them in one hall, two of each that there is more than one of.
const HALL: &str = r#"plant "Hall"
unit H "Hall" medium power
  node BB "Busbar"
  use TRANSFORMER as T1
  use ENERGY_METER as E1
  connect T1/T to E1/M
  connect E1/M to BB
  use FEEDER x 2 as F step station 1
    connect BB to Q
  use DRIVE as D1
  connect F1/Q to D1/D
  motor M1 "Fan" rated 30 kW from D1/D
  motor M2 "Pump" rated 40 kW power-factor 0.85 from F2/Q
"#;

struct Device(Child);

impl Drop for Device {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Place(PathBuf);

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(PROGRAM).args(args).output().unwrap();
    let said = [out.stdout, out.stderr].concat();
    (out.status.code(), String::from_utf8(said).unwrap())
}

fn hall(name: &str) -> Place {
    let folder = std::env::temp_dir().join(format!("stationowl-{name}{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    for name in NAMES {
        let (code, text) = run(&["template", name]);
        assert_eq!(code, Some(0));
        fs::write(folder.join(format!("{name}.plant")), text).unwrap();
    }
    fs::write(folder.join("plant.plant"), HALL).unwrap();
    Place(folder)
}

fn plant(place: &Place) -> Plant {
    let outcome = compile(&Files::load(&place.0).unwrap());
    assert!(outcome.diagnostics.is_empty(), "{:?}", outcome.diagnostics);
    outcome.plant.unwrap()
}

#[test]
fn what_is_asked_for_is_printed() {
    let (code, list) = run(&["template"]);
    assert_eq!(code, Some(0));
    for name in NAMES {
        assert!(list.contains(name), "{list}");
        let (_, manual) = run(&["template", name, "--manual"]);
        assert!(manual.starts_with("# ") && manual.contains("no product"));
    }
    for wrong in [&["template", "x"][..], &["template", "--manual"]] {
        assert_eq!(run(wrong).0, Some(2), "{wrong:?}");
    }
}

#[test]
fn a_manual_has_the_rows_of_its_template() {
    let place = hall("manual");
    let plant = plant(&place);
    for (name, unit) in NAMES.iter().zip(["H/E1/", "H/F1/", "H/T1/", "H/D1/"]) {
        let (_, manual) = run(&["template", name, "--manual"]);
        let told: Vec<Vec<&str>> = (manual.lines())
            .filter(|line| line.starts_with("| ") && !line.contains("---"))
            .skip(1)
            .map(|line| line.split('|').skip(1).take(4).map(str::trim).collect())
            .collect();
        let rows = plant.sources.iter().filter_map(|source| {
            let tag = source.tag.as_str().strip_prefix(unit)?;
            let Point::Register(register) = &source.point else {
                panic!("{tag} is no register");
            };
            assert_eq!(register.address.area, "input");
            let scale = source.scale.to_string();
            let (number, kind) = (register.address.number, register.value_type);
            Some([number.to_string(), tag.to_string(), kind.to_string(), scale])
        });
        let rows: Vec<_> = rows.collect();
        assert!(rows.len() > 2, "{name}");
        assert_eq!(told, rows, "{name}");
    }
}

#[test]
fn every_value_of_every_template_is_read() {
    let place = hall("read");
    let folder = place.0.to_str().unwrap();
    let (code, said) = run(&["check", folder]);
    assert!(code == Some(0) && said.contains("0 warnings"), "{said}");
    let (_, said) = run(&["review", folder]);
    assert_eq!(said.trim(), "review: 0 findings");

    let devices = ["10.0.0.10", "10.0.0.20", "10.0.0.30", "10.0.0.40"];
    // four free ports in a row
    let mut base = 0;
    while base == 0 {
        let first = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = first.local_addr().unwrap().port();
        let free = |n| std::net::TcpListener::bind(("127.0.0.1", port.saturating_add(n))).is_ok();
        if (1..4).all(free) {
            base = port;
        }
    }
    let mut simulated = Command::new(PROGRAM)
        .args(["sim", folder, "--serve", "--port-base", &base.to_string()])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(simulated.stdout.take().unwrap());
    let _simulated = Device(simulated);
    let mut args = vec!["read".to_string(), folder.to_string()];
    for _ in devices {
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        // modbus tcp 10.0.0.10:502 is at 127.0.0.1:15020 (…)
        let words: Vec<&str> = line.split(' ').collect();
        assert!(
            devices.iter().any(|d| words[2] == format!("{d}:502")),
            "{line}"
        );
        args.extend(["--device".to_string(), format!("{}={}", words[2], words[5])]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (code, said) = run(&args);
    let count = plant(&place).tags.len();
    assert_eq!(code, Some(0), "{said}");
    assert!(
        said.contains(&format!("{count} of {count} values good")),
        "{said}"
    );
}

/// What the simulator uses is no finding: the voltage at an intake, and a load without a name.
#[test]
fn an_intake_and_a_load_may_say_what_they_have() {
    let place = hall("intake");
    let text = HALL.replace("medium power\n", "medium power\n  breaker Q0 \"Intake\" normally open voltage 20 kV to T1/T\n  generic L \"Light\" rated 20 kW power-factor 0.9 from BB\n");
    fs::write(place.0.join("plant.plant"), text).unwrap();
    let (_, said) = run(&["review", place.0.to_str().unwrap()]);
    assert_eq!(said.trim(), "review: 0 findings");
}

/// The templates are in Turkish too. That asks nothing of a plant in English, and all of one that
/// has begun with it.
#[test]
fn a_template_does_not_ask_for_its_second_language() {
    let place = hall("language");
    let review = || run(&["review", place.0.to_str().unwrap()]).1;
    assert_eq!(review().trim(), "review: 0 findings");
    let text = HALL.replacen("plant \"Hall\"", "plant \"Works\" tr \"Fabrika\"", 1);
    assert_ne!(text, HALL);
    fs::write(place.0.join("plant.plant"), text).unwrap();
    let said = review();
    assert!(said.contains("R1005") && said.contains("'tr'"), "{said}");
}
