// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Every kind of change between two models, and what it means.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

const CHANGES: &[(&str, &str)] = &[
    // renamed: the same place in the device
    ("HPU/PT1, HPU/PT2, HPU/LT1", "HPU/PT1, HPU/PT8, HPU/LT1"),
    ("measure pressure PT2", "measure pressure PT8"),
    ("allow R1004 on PT2", "allow R1004 on PT8"),
    ("range 0..90 C", "range 0..120 C"),
    ("PT1 < 100 bar", "PT1 < 90 bar"),
    (
        "  alarm RUN1..RUN3 == fault priority high \"Pump fault\" tr \"Pompa arızası\"\n",
        "",
    ),
    (
        "TUR/N1 input 4 i16 scale 0.1",
        "TUR/N1 input 5 i16 scale 0.1",
    ),
    ("tr \"Yağ tankı\"", "tr \"Yağ deposu\""),
    ("volume 800 l", "volume 900 l"),
    ("cooler C1 \"Oil cooler\"", "cooler C1 \"Cooler\""),
];

#[test]
fn a_plan_tells_the_consequences_first() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let example = root.join("examples/hydraulic-unit");
    let folder = std::env::temp_dir().join(format!("stationowl-p{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let text = fs::read_to_string(example.join("plant.plant")).unwrap();
    let plan = |new: &str, requirements: &str| {
        fs::write(folder.join("new.plant"), new).unwrap();
        fs::write(folder.join("new.req"), requirements).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_stationowl"));
        let out = command
            .args(["plan", "--all"])
            .arg(&example)
            .arg(&folder)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    assert_eq!(plan(&text, ""), "plan: no difference\n");
    let mut new = text.clone();
    for (old, changed) in CHANGES {
        assert!(new.contains(old), "{old}");
        new = new.replacen(old, changed, 1);
    }
    let required =
        "requirement X_1 \"Urgent below 100 bar\"\n  alarm HPU/PT1 < 100 bar priority urgent\n";
    let actual = plan(&new, required);
    fs::remove_dir_all(&folder).unwrap();
    let expected = root.join("tests/golden/plan.txt");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        fs::write(&expected, &actual).unwrap();
    }
    assert_eq!(fs::read_to_string(expected).unwrap(), actual);
}

#[test]
fn a_running_plant_is_asked_what_it_runs_and_what_is_active() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hydraulic-unit");
    let folder = std::env::temp_dir().join(format!("stationowl-r{}", std::process::id()));
    let place = |name: &str| folder.join(name).to_str().unwrap().to_string();
    fs::create_dir_all(place("old")).unwrap();
    fs::create_dir_all(place("new")).unwrap();
    let text = fs::read_to_string(example.join("plant.plant")).unwrap();
    // two files: they come as one text
    fs::write(place("old/a.plant"), &text).unwrap();
    fs::write(place("old/b.plant"), "unit EXTRA \"Extra\"\n  tank T9").unwrap();
    let program = || Command::new(env!("CARGO_BIN_EXE_stationowl"));
    let mut server = program()
        .args(["serve", &place("old"), "--simulate", "--port", "0"])
        .args(["--data", &place("data"), "--period", "0.1"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    let mut out = BufReader::new(server.stdout.take().unwrap());
    out.read_line(&mut line).unwrap();
    let address = line.split(' ').next().unwrap().to_string();

    // exit code and all output of a plan against the server
    let plan = |more: &[&str], password: &str| {
        let mut child = program()
            .args(["plan", &place("new"), "--all", "--server", &address])
            .args(more)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // a program that asks nothing may be gone already
        let _ = writeln!(child.stdin.take().unwrap(), "{password}");
        let out = child.wait_with_output().unwrap();
        let text = [out.stdout, out.stderr].concat();
        (out.status.code().unwrap(), String::from_utf8(text).unwrap())
    };
    let low = text.lines().find(|l| l.contains("name low_low")).unwrap();
    let new = text.replacen(&format!("{low}\n"), "", 1);
    fs::write(place("new/a.plant"), new).unwrap();
    // what runs counts, not what its files say by now
    fs::write(place("old/a.plant"), "unit OTHER").unwrap();
    let mut seen = (0, String::new());
    for _ in 0..100 {
        seen = plan(&[], "");
        if seen.1.contains("would vanish") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let (_, csv) = plan(&["--csv"], "");

    let password = "a \"quoted\" \\ password";
    let mut add = program()
        .args(["user", "add", &place("data"), "ada", "view"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    writeln!(add.stdin.take().unwrap(), "{password}").unwrap();
    assert!(add.wait().unwrap().success());
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let nobody = plan(&[], "");
    let wrong = plan(&["--user", "ada"], "something else");
    let right = plan(&["--user", "ada"], password);
    server.kill().unwrap();
    server.wait().unwrap();
    let journal = program()
        .args(["history", &place("data")])
        .output()
        .unwrap();
    let journal = String::from_utf8(journal.stdout).unwrap();
    fs::remove_dir_all(&folder).unwrap();

    let (code, out) = seen;
    assert_eq!(code, 0, "{out}");
    let mut lines = out.lines().skip(1);
    let first = lines.next().unwrap();
    assert!(first.starts_with("  HPU/PT1/low_low is "), "{out}");
    assert!(first.ends_with(" now and would vanish"), "{out}");
    assert!(out.contains("  - screen EXTRA\n"), "{out}");
    assert!(
        csv.contains("\nnote,alarm,,,,,HPU/PT1/low_low is "),
        "{csv}"
    );
    assert!(csv.contains("\nremoved,screen,EXTRA,,,,\n"), "{csv}");
    assert_eq!(nobody.0, 2);
    assert!(nobody.1.contains("--user <name>"), "{}", nobody.1);
    assert_eq!(wrong.0, 2, "{}", wrong.1);
    assert_eq!(right.0, 0, "{}", right.1);
    assert!(right.1.contains("would vanish"), "{}", right.1);
    assert!(journal.contains("signed_out"), "{journal}");
}

#[test]
fn only_this_computer_is_asked() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hydraulic-unit");
    for (address, why) in [
        ("192.0.2.1:8420", "ssh -L"),
        ("example.org:8420", "an address is like"),
        ("127.0.0.1", "an address is like"),
    ] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_stationowl"));
        let command = command
            .arg("plan")
            .arg(&example)
            .args(["--server", address]);
        let out = command.output().unwrap();
        assert_eq!(out.status.code(), Some(2));
        let told = String::from_utf8(out.stderr).unwrap();
        assert!(told.contains(why), "{told}");
    }
}
