// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl mcp` as an agent uses it.

use stationowl_mcp::{Json, VERSION};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

fn program() -> Command {
    Command::new(env!("CARGO_BIN_EXE_stationowl"))
}

/// Does not outlive a test that fails.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Agent {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Agent {
    fn new(folder: &Path, more: &[&str], password: &str) -> Agent {
        let mut child = program()
            .arg("mcp")
            .arg(folder)
            .args(more)
            .env("STATIONOWL_PASSWORD", password)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        Agent {
            input: child.stdin.take().unwrap(),
            output: BufReader::new(child.stdout.take().unwrap()),
            child,
        }
    }

    fn ask(&mut self, method: &str, params: &str) -> Json {
        writeln!(
            self.input,
            r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{{"_meta":{{"io.modelcontextprotocol/protocolVersion":"{VERSION}","io.modelcontextprotocol/clientCapabilities":{{}}}}{params}}}}}"#
        )
        .unwrap();
        let mut line = String::new();
        self.output.read_line(&mut line).unwrap();
        let answer = Json::parse(&line).unwrap();
        answer
            .get("result")
            .unwrap_or_else(|| panic!("{line}"))
            .clone()
    }

    /// What a tool says, and whether it failed.
    fn call(&mut self, tool: &str, arguments: &str) -> (String, bool) {
        let result = self.ask(
            "tools/call",
            &format!(r#","name":"{tool}","arguments":{arguments}"#),
        );
        let content = &result.get("content").unwrap().as_list()[0];
        let text = content.get("text").unwrap().as_text().unwrap().to_string();
        (text, result.get("isError") == Some(&Json::Bool(true)))
    }

    fn tools(&mut self) -> Vec<String> {
        let result = self.ask("tools/list", "");
        let all = result.get("tools").unwrap().as_list().iter();
        all.map(|t| t.get("name").unwrap().as_text().unwrap().to_string())
            .collect()
    }

    /// The input ends and so does the server.
    fn end(mut self) {
        drop(self.input);
        assert!(self.child.wait().unwrap().success());
    }
}

/// A folder of its own with a plant, and a second one beside it that is out of reach.
fn folder(name: &str) -> PathBuf {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hydraulic-unit");
    let folder = std::env::temp_dir().join(format!("stationowl-m{name}{}", std::process::id()));
    for place in ["inside/plant", "inside/changed", "inside/bad", "outside"] {
        fs::create_dir_all(folder.join(place)).unwrap();
    }
    for file in fs::read_dir(example).unwrap() {
        let file = file.unwrap();
        let to = folder.join("inside/plant").join(file.file_name());
        fs::copy(file.path(), to).unwrap();
    }
    let text = fs::read_to_string(folder.join("inside/plant/plant.plant")).unwrap();
    let changed = text.replacen("title \"Hydraulic power unit\"", "title \"Oil\"", 1);
    fs::write(
        folder.join("inside/changed/plant.plant"),
        changed + "\nunit EXTRA\n",
    )
    .unwrap();
    fs::write(
        folder.join("inside/bad/plant.plant"),
        "unit A\n  nonsense\n",
    )
    .unwrap();
    fs::write(folder.join("outside/secret.plant"), "unit SECRET\n").unwrap();
    folder
}

#[test]
fn every_tool_answers_and_none_leaves_the_folder() {
    let folder = folder("a");
    let mut agent = Agent::new(&folder.join("inside"), &[], "");
    assert_eq!(
        agent.tools().join(" "),
        "card template check review verify stats tags alarms commands screen simulate plan explain"
    );
    let mut good = |tool: &str, arguments: &str, word: &str| {
        let (text, failed) = agent.call(tool, arguments);
        assert!(!failed && text.contains(word), "{tool} {arguments}: {text}");
        assert!(!text.contains("--help"), "{text}");
    };
    good("card", "{}", "## Statements");
    good("template", "{}", "feeder-relay");
    good("template", r#"{"name":"drive"}"#, "template DRIVE");
    good("check", r#"{"path":"plant"}"#, "ok: 2 units");
    good("check", r#"{"path":"bad"}"#, "bad/plant.plant:2:3 error");
    good("review", r#"{"path":"plant"}"#, "review: 0 findings");
    good("verify", r#"{"path":"plant"}"#, "met     HPU_01");
    good("stats", r#"{"path":"plant/plant.plant"}"#, "tags");
    good("tags", r#"{"path":"plant","all":true}"#, "HPU/PT1");
    good("alarms", r#"{"path":"plant"}"#, "HPU/PT1/");
    good("commands", r#"{"path":"plant"}"#, "HPU/P1");
    good("screen", r#"{"path":"plant","id":"HPU"}"#, "HPU");
    good(
        "simulate",
        r#"{"path":"plant","seconds":5,"every":5,"tags":"HPU/PT1"}"#,
        "HPU/PT1",
    );
    good(
        "simulate",
        r#"{"path":"plant","scenario":"plant/pump-fault.scenario"}"#,
        "time_s",
    );
    good("plan", r#"{"old":"plant","new":"changed"}"#, "+ unit EXTRA");
    good("explain", r#"{"code":"P1001"}"#, "unknown name");

    #[cfg(unix)]
    {
        let link = std::os::unix::fs::symlink::<PathBuf, PathBuf>;
        link(folder.join("outside"), folder.join("inside/link")).unwrap();
        fs::create_dir_all(folder.join("inside/mixed")).unwrap();
        let secret = folder.join("outside/secret.plant");
        link(secret, folder.join("inside/mixed/a.plant")).unwrap();
        for path in ["link", "link/secret.plant", "mixed", "mixed/a.plant"] {
            let (text, failed) = agent.call("check", &format!(r#"{{"path":"{path}"}}"#));
            assert!(failed && text.contains("outside"), "{path}: {text}");
        }
    }
    let absolute = folder.join("outside");
    let absolute = absolute.to_str().unwrap();
    for path in [
        "../outside",
        "plant/../../outside",
        absolute,
        "/etc",
        "nothing",
        "--all",
    ] {
        let (text, failed) = agent.call("check", &format!(r#"{{"path":"{path}"}}"#));
        assert!(failed && !text.contains("SECRET"), "{path}: {text}");
    }
    assert!(agent.call("simulate", r#"{"path":"plant","seconds":-1}"#).1);
    assert!(agent.call("explain", r#"{"code":"--help"}"#).1);
    agent.end();
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_running_plant_is_seen_by_a_user_who_may_only_look() {
    let folder = folder("b");
    let data = folder.join("data");
    let data = data.to_str().unwrap();
    fs::create_dir_all(data).unwrap();
    for (name, role) in [("bot", "view"), ("boss", "admin")] {
        let mut child = program()
            .args(["user", "add", data, name, role])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        writeln!(input, "a long password").unwrap();
        drop(input);
        assert!(child.wait().unwrap().success());
    }
    let server = program()
        .args(["serve", "--simulate", "--port", "0", "--data", data])
        .arg(folder.join("inside/plant"))
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut server = Running(server);
    let mut line = String::new();
    let mut out = BufReader::new(server.0.stdout.take().unwrap());
    out.read_line(&mut line).unwrap();
    let address = line.split(' ').next().unwrap();
    let inside = folder.join("inside");
    let start = |user: &[&str], password: &str| {
        Agent::new(&inside, &[&["--server", address], user].concat(), password)
    };

    let mut agent = start(&["--user", "bot"], "a long password");
    assert_eq!(agent.tools().len(), 20);
    let (values, failed) = agent.call("running_values", r#"{"of":"HPU"}"#);
    assert!(
        !failed && values.contains("HPU/PT1") && values.contains("bar"),
        "{values}"
    );
    let (none, failed) = agent.call("running_values", r#"{"of":"HP"}"#);
    assert!(failed && none.contains("no tags in 'HP'"), "{none}");
    assert!(agent.call("running_values", r#"{"of":"HPU&x=1"}"#).1);
    let (alarms, failed) = agent.call("running_alarms", "{}");
    assert!(!failed && alarms.starts_with("id,state"), "{alarms}");
    let (past, failed) = agent.call("running_past", r#"{"at":"2020-01-01"}"#);
    assert!(failed && past.contains("nothing is recorded"), "{past}");
    assert!(agent.call("running_past", r#"{"at":"2020-01-01&x=1"}"#).1);
    let (energy, failed) = agent.call("running_energy", r#"{"by":"day","of":"HPU"}"#);
    // this one is asked as it should be; the plant has no meter
    assert!(failed && energy.contains("measures no energy"), "{energy}");
    assert!(agent.call("running_energy", r#"{"by":"day&x=1"}"#).1);
    assert!(agent.call("running_energy", r#"{"by":"week"}"#).1);
    let (reports, failed) = agent.call("running_report", "{}");
    assert!(!failed && reports.contains("DAILY"), "{reports}");
    let (none, failed) = agent.call("running_report", r#"{"name":"DAILY","at":"2027-01-02"}"#);
    assert!(failed && none.contains("no day is closed yet"), "{none}");
    assert!(agent.call("running_report", r#"{"name":"DAILY&x=1"}"#).1);
    let (plan, failed) = agent.call("running_plan", r#"{"path":"changed"}"#);
    assert!(!failed && plan.contains("+ unit EXTRA"), "{plan}");
    agent.end();

    for (user, password, word) in [
        (&["--user", "boss"][..], "a long password", "role admin"),
        (&["--user", "bot"][..], "wrong", ""),
        (&[][..], "", "sign in"),
    ] {
        let mut agent = start(user, password);
        for (tool, arguments) in [("running_alarms", "{}"), ("running_plan", "{}")] {
            let (text, failed) = agent.call(tool, arguments);
            assert!(failed && text.contains(word), "{user:?}: {text}");
            assert!(!text.contains("a long password"));
        }
        agent.end();
    }
    drop(server);
    fs::remove_dir_all(&folder).unwrap();
}
