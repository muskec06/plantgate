// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The program as a person starts it, and that nothing else of stationowl can write.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Order;
use stationowl_modbus::{Server, Stations};
use stationowl_revisions::door::{self, Lost};
use stationowl_sim::{Device, Orders, Simulation};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

const PASSWORD: &str = "a long password";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Starts the program and types a line into it.
fn typing(args: &[&str], password: &str, line: &str) -> (Option<i32>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_stationowl-command"));
    command.current_dir(root()).args(args);
    command.env("STATIONOWL_PASSWORD", password);
    let pipes = command.stdin(Stdio::piped()).stdout(Stdio::piped());
    let mut child = pipes.stderr(Stdio::piped()).spawn().unwrap();
    // one that ends early does not read it
    let _ = writeln!(child.stdin.take().unwrap(), "{line}");
    let out = child.wait_with_output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.code(), String::from_utf8(text).unwrap())
}

fn run(args: &[&str]) -> (Option<i32>, String) {
    typing(args, "", "")
}

#[track_caller]
fn is((code, text): (Option<i32>, String), wanted: i32, parts: &[&str]) {
    assert_eq!(code, Some(wanted), "{text}");
    for part in parts {
        assert!(text.contains(part), "no '{part}' in: {text}");
    }
}

/// A simulated plant that goes on until it is dropped.
struct Lab {
    address: String,
    /// What was carried out.
    done: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Lab {
    fn new(path: &str) -> Lab {
        let plant = compile(&Files::load(&root().join(path)).unwrap()).plant;
        let plant = plant.unwrap();
        let device = Device::all(&plant).remove(0);
        let mut simulation = Simulation::new(&plant);
        // in hand, so that automatic control does not switch it during a test
        let pump = &plant.commands[0].equipment;
        assert!(simulation.order(pump, Order::Start));
        simulation.run(60.0);
        let orders = Arc::new(Orders::new(&device));
        let mut stations = Stations::new();
        device.fill(&simulation, &mut stations);
        let answers = orders.clone().answers();
        let server = Server::start_with("127.0.0.1:0", stations, answers).unwrap();
        let (done, stop) = (
            Arc::<Mutex<Vec<String>>>::default(),
            Arc::<AtomicBool>::default(),
        );
        let address = server.address().to_string();
        let (log, end) = (done.clone(), stop.clone());
        let thread = std::thread::spawn(move || {
            while !end.load(Ordering::Relaxed) {
                for (id, order) in orders.take() {
                    simulation.order(&id, order);
                    log.lock().unwrap().push(format!("{id} {order}"));
                }
                simulation.step();
                server.update(|stations| device.fill(&simulation, stations));
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        Lab {
            address,
            done,
            stop,
            thread: Some(thread),
        }
    }

    /// After a few more steps, so that nothing is still on its way.
    fn done(&self) -> Vec<String> {
        std::thread::sleep(Duration::from_millis(300));
        self.done.lock().unwrap().clone()
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.thread.take().unwrap().join();
    }
}

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("stationowl-command-{name}-{}", std::process::id()))
}

fn add(folder: &Path, name: &str) {
    stationowl_users::add(folder, name, stationowl_users::Role::Admin, PASSWORD).unwrap();
}

const PLANT: &str = "examples/hydraulic-unit";

#[test]
fn only_who_was_given_the_permission_commands() {
    let folder = folder("who");
    let data = folder.to_str().unwrap();
    add(&folder, "ada");
    let lab = Lab::new(PLANT);
    let here = format!("10.0.0.5:502={}", lab.address);
    let send = |device: &str, password: &str| {
        let args = ["send", PLANT, "HPU/P1", "stop", "--data", data];
        let more = ["--user", "ada", "--device", device];
        typing(&[&args[..], &more].concat(), password, "stop")
    };
    // an admin may not by the role alone
    is(send(&here, PASSWORD), 1, &["ada may not command"]);
    is(run(&["allow", data, "bob"]), 2, &["there is no user bob"]);
    is(run(&["allow", data, "ada"]), 0, &["ada may command now"]);
    is(run(&["list", data]), 0, &["ada"]);
    is(send(&here, "a wrong password"), 1, &["password is wrong"]);
    // the plant's own address, another one, and a name
    let elsewhere = "is not this computer";
    is(
        send("x=y", PASSWORD),
        1,
        &["10.0.0.5:502 is not this", elsewhere],
    );
    is(
        send("10.0.0.5:502=192.0.2.1:502", PASSWORD),
        1,
        &[elsewhere],
    );
    let name = send("10.0.0.5:502=localhost:502", PASSWORD);
    is(name, 2, &["no address of this"]);
    assert!(lab.done().is_empty());

    let done = "done: HPU/RUN1 is stopped";
    is(
        send(&here, PASSWORD),
        0,
        &["now: HPU/RUN1 is running", "sent: HPU/P1 stop", done],
    );
    is(
        send(&here, PASSWORD),
        0,
        &["HPU/RUN1 is stopped, which is not new"],
    );
    assert_eq!(lab.done(), ["HPU/P1 stop"; 2]);

    // another person of that name does not get it with the name
    stationowl_users::remove(&folder, "ada").unwrap();
    add(&folder, "ada");
    is(run(&["list", data]), 0, &["nobody may command"]);
    is(send(&here, PASSWORD), 1, &["ada may not command"]);
    is(run(&["allow", data, "ada"]), 0, &["may command now"]);
    is(run(&["deny", data, "ada"]), 0, &["not command any more"]);
    is(send(&here, PASSWORD), 1, &["ada may not command"]);
    fs::write(folder.join("commanders.txt"), "ada\n").unwrap();
    is(send(&here, PASSWORD), 2, &["commanders.txt:1"]);
    assert_eq!(lab.done().len(), 2);

    // the refusals are written down as well as the rest
    let journal = stationowl_revisions::commands::read(&folder).unwrap();
    assert!(journal.faults.is_empty(), "{:?}", journal.faults);
    let told = journal.entries.iter();
    let told: Vec<String> = told
        .map(|e| [&*e.by, &e.command, &e.what].join("|"))
        .collect();
    let ada = |what: &str| format!("ada|HPU/P1 stop|{what}");
    let wanted = [
        ada("refused"),
        "||allowed".to_string(),
        ada("refused"),
        // confirmed, but for an address that is not this computer: twice
        ada("selected"),
        ada("confirmed"),
        ada("refused"),
        ada("selected"),
        ada("confirmed"),
        ada("refused"),
        ada("selected"),
        ada("confirmed"),
        ada("done"),
        ada("selected"),
        ada("confirmed"),
        ada("same"),
        ada("refused"),
        "||allowed".to_string(),
        "||denied".to_string(),
        ada("refused"),
    ];
    assert_eq!(told, wanted);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_command_is_typed_again_for_the_plant_that_runs() {
    let folder = folder("what");
    let data = folder.to_str().unwrap();
    add(&folder, "ada");
    is(run(&["allow", data, "ada"]), 0, &[]);
    let lab = Lab::new(PLANT);
    let here = format!("10.0.0.5:502={}", lab.address);
    let send = |what: &[&str], line: &str| {
        let more = ["--data", data, "--user", "ada", "--device", &here];
        typing(&[&["send"], what, &more].concat(), PASSWORD, line)
    };
    let nothing = &["nothing was sent"];
    is(send(&[PLANT, "HPU/P1", "stop"], "yes"), 1, nothing);
    is(send(&[PLANT, "HPU/P1", "stop"], ""), 1, nothing);
    is(
        send(&[PLANT, "HPU/P9", "stop"], "stop"),
        2,
        &["no command HPU/P9"],
    );
    is(send(&["HPU/P1", "stop"], "stop"), 2, &["name the files"]);
    assert!(lab.done().is_empty());
    is(send(&[PLANT, "HPU/P1", "stop"], "stop"), 0, &["done:"]);
    let looked = "needs HPU/LT1 > 15 %, now ";
    is(
        send(&[PLANT, "HPU/P1", "start"], "start"),
        0,
        &[looked, "done: HPU/RUN1 is running"],
    );

    // nothing goes out that cannot be written down
    let (log, kept) = (folder.join("commands.log"), folder.join("kept"));
    fs::rename(&log, &kept).unwrap();
    fs::create_dir(&log).unwrap();
    is(
        send(&[PLANT, "HPU/P1", "stop"], "stop"),
        2,
        &["commands.log"],
    );
    assert_eq!(lab.done().len(), 2);
    fs::remove_dir(&log).unwrap();
    fs::rename(&kept, &log).unwrap();

    // somebody else is at it
    let held = fs::File::create(folder.join("command.lock")).unwrap();
    held.lock().unwrap();
    is(
        send(&[PLANT, "HPU/P1", "stop"], "stop"),
        1,
        &["somebody else"],
    );
    drop(held);

    // a changed plant counts from the moment it was applied, with its conditions
    let text = Files::load(&root().join(PLANT)).unwrap().joined();
    let text = text.replace("LT1 > 15 %", "LT1 > 99 %");
    stationowl_revisions::add(&folder, &text, "2026-12-29T10:00", "ada", "a test").unwrap();
    let other = send(&[PLANT, "HPU/P1", "stop"], "stop");
    is(other, 1, &["revision 1 runs", "leave the path out"]);
    let held = send(&["HPU/P1", "start"], "start");
    is(
        held,
        1,
        &["held back: Too little oil in the tank (needs HPU/LT1 > 99 %, now "],
    );
    is(send(&["HPU/P1", "stop"], "stop"), 0, &["done:"]);
    assert_eq!(lab.done(), ["HPU/P1 stop", "HPU/P1 start", "HPU/P1 stop"]);
    let journal = stationowl_revisions::commands::read(&folder).unwrap();
    assert!(journal.faults.is_empty(), "{:?}", journal.faults);
    let text = |what: &str| {
        let mut all = journal.entries.iter().rev();
        all.find(|e| e.what == what).unwrap().text.clone()
    };
    assert_eq!(
        text("dropped"),
        "something else was typed; nothing was sent"
    );
    assert!(text("held").contains("Too little oil in the tank"));
    assert!(text("selected").starts_with("revision 1: HPU/RUN1 is running"));
    let place = format!("modbus tcp 10.0.0.5:502/1 coil 2 = 1 at {}: ", lab.address);
    assert!(
        text("confirmed").starts_with(&place),
        "{}",
        text("confirmed")
    );
    fs::remove_dir_all(&folder).unwrap();
}

/// `stationowl-command serve`, until it is dropped.
struct Commander(std::process::Child);

impl Commander {
    fn new(args: &[&str]) -> Commander {
        let mut command = Command::new(env!("CARGO_BIN_EXE_stationowl-command"));
        command.current_dir(root()).arg("serve").args(args);
        let mut child = command.stdout(Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        let out = child.stdout.as_mut().unwrap();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(out), &mut line).unwrap();
        assert!(
            line.starts_with("commands from the page are taken"),
            "{line}"
        );
        Commander(child)
    }
}

impl Drop for Commander {
    fn drop(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}

#[test]
fn the_page_commands_with_a_password_and_nothing_less() {
    let folder = folder("page");
    let data = folder.to_str().unwrap();
    add(&folder, "ada");
    add(&folder, "bob");
    is(run(&["allow", data, "ada"]), 0, &[]);
    let lab = Lab::new(PLANT);
    let device = "10.0.0.5:502".to_string();
    let simulator = std::iter::once((&device, &lab.address));
    door::simulate(&folder, Some(simulator)).unwrap();
    let model = |text: &str| stationowl_revisions::id(text);
    let text = Files::load(&root().join(PLANT)).unwrap().joined();
    let first = model(&text);
    let ask = |act: &str, model: &str, user: &str, secret: &str, order: &str| {
        let question = [act, model, "", user, secret, "HPU/P1", order];
        door::ask(&folder, &question)
    };
    assert_eq!(ask("may", "", "ada", "", ""), Err(Lost::Absent));
    let commander = Commander::new(&[PLANT, "--data", data]);
    // one that commands beside it has to wait
    let more = ["--data", data, "--user", "ada"];
    let beside = typing(
        &[&["send", PLANT, "HPU/P1", "stop"], &more[..]].concat(),
        PASSWORD,
        "stop",
    );
    is(beside, 1, &["somebody else"]);
    let word = |act: &str, model: &str, user: &str, secret: &str, order: &str| {
        ask(act, model, user, secret, order).unwrap().remove(0)
    };
    assert_eq!(word("may", "", "ada", "", ""), "yes");
    assert_eq!(word("may", "", "bob", "", ""), "no");
    assert_eq!(word("enter", "", "bob", PASSWORD, ""), "refused");
    assert_eq!(word("enter", "", "ada", "a wrong password", ""), "wrong");
    let entered = ask("enter", "", "ada", PASSWORD, "").unwrap();
    let [answer, secret] = &entered[..] else {
        panic!("{entered:?}")
    };
    assert_eq!(answer, "entered");

    // neither without the secret nor under another name
    for (user, secret) in [("ada", ""), ("ada", "x"), ("bob", secret)] {
        for act in ["look", "select", "confirm", "result"] {
            assert_eq!(word(act, &first, user, secret, "stop"), "over", "{act}");
        }
    }
    let ada = |act: &str, order: &str| word(act, &first, "ada", secret, order);
    let look = ask("look", &first, "ada", secret, "").unwrap();
    let wanted = [
        "commands",
        "command\tstart",
        "condition\tToo little oil in the tank\tHPU/LT1 > 15 %\t",
        "condition\tThe oil is too cold\tHPU/TT1 > 10 C\t",
        "command\tstop",
    ];
    for (line, start) in look.iter().zip(wanted) {
        assert!(line.starts_with(start), "{look:?}");
    }
    assert!(look[2].ends_with("\tyes"), "{look:?}");
    // the page shows another plant
    assert_eq!(word("select", "x", "ada", secret, "stop"), "other");
    assert_eq!(ada("select", "open"), "other");
    assert_eq!(ada("confirm", "stop"), "unselected");
    assert_eq!(ada("select", "stop"), "selected");
    assert_eq!(ada("drop", "stop"), "dropped");
    assert_eq!(ada("confirm", "stop"), "unselected");
    // a selection is bound to one session, even of the same person
    let second = ask("enter", "", "ada", PASSWORD, "").unwrap().remove(1);
    assert_eq!(ada("select", "stop"), "selected");
    assert_eq!(word("select", &first, "ada", &second, "stop"), "taken");
    assert_eq!(
        word("confirm", &first, "ada", &second, "stop"),
        "unselected"
    );
    assert!(lab.done().is_empty());

    let result = |secret: &str| {
        for _ in 0..100 {
            let word = word("result", &first, "ada", secret, "");
            if word != "waiting" {
                return word;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("no result")
    };
    assert_eq!(ada("confirm", "stop"), "sent");
    assert_eq!(result(secret), "done");
    assert_eq!(result(&second), "unselected");
    assert_eq!(lab.done(), ["HPU/P1 stop"]);

    // a changed plant counts at once, with its conditions, and the page must know it
    let text = text.replace("LT1 > 15 %", "LT1 > 99 %");
    stationowl_revisions::add(&folder, &text, "2026-12-29T10:00", "ada", "a test").unwrap();
    assert_eq!(ada("select", "start"), "other");
    let held = ask("select", &model(&text), "ada", secret, "start").unwrap();
    assert_eq!(held[0], "held");
    assert!(held[1].ends_with("\tno"), "{held:?}");

    // the permission ends in the middle of a command
    let ada = |act: &str| word(act, &model(&text), "ada", secret, "stop");
    assert_eq!(ada("select"), "selected");
    is(run(&["deny", data, "ada"]), 0, &[]);
    assert_eq!(ada("confirm"), "refused");
    assert_eq!(ada("look"), "refused");
    is(run(&["allow", data, "ada"]), 0, &[]);
    assert_eq!(ada("leave"), "left");
    assert_eq!(ada("select"), "over");
    assert_eq!(lab.done().len(), 1);

    // what stands in the file is known to who reads it, the listener wants it at once
    let door = fs::read_to_string(folder.join(door::FILE)).unwrap();
    let port: u16 = door.split_once(' ').unwrap().0.parse().unwrap();
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let question = format!("x\nwrong\nenter\n\n\nada\n{PASSWORD}\n");
    stream.write_all(question.as_bytes()).unwrap();
    stream.shutdown(std::net::Shutdown::Write).unwrap();
    let mut answer = String::new();
    std::io::Read::read_to_string(&mut stream, &mut answer).unwrap();
    assert_eq!(answer.lines().count(), 1, "{answer}");

    drop(commander);
    assert_eq!(
        ask("may", "", "ada", "", ""),
        Err(Lost::Absent),
        "it has ended"
    );
    let journal = stationowl_revisions::commands::read(&folder).unwrap();
    assert!(journal.faults.is_empty(), "{:?}", journal.faults);
    let of = |what: &str| journal.entries.iter().filter(|e| e.what == what).count();
    assert_eq!((of("started"), of("confirmed"), of("done")), (1, 1, 1));
    assert_eq!((of("selected"), of("dropped")), (3, 1));
    fs::remove_dir_all(&folder).unwrap();
}

/// The code of a crate without its tests, by path from `crates/`.
fn sources(folder: &Path, out: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&path).unwrap();
            let module = path.file_stem().unwrap().to_str().unwrap();
            let above = fs::read_to_string(path.with_file_name("lib.rs")).unwrap_or_default();
            if above.contains(&format!("#[cfg(test)]\nmod {module};")) {
                continue;
            }
            let code = text.split("#[cfg(test)]").next().unwrap().to_string();
            let crates = root().join("crates");
            let name = path.strip_prefix(crates).unwrap().to_str().unwrap();
            out.push((name.replace('\\', "/"), code));
        }
    }
}

#[test]
fn no_other_program_can_write() {
    let mut cargo = Command::new(env!("CARGO"));
    cargo.args([
        "metadata",
        "--no-deps",
        "--offline",
        "--format-version",
        "1",
    ]);
    let out = cargo.current_dir(root()).output().unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    // it is a member, and no crate names it among what it needs
    let named = |more: &str| {
        text.matches(&format!("\"name\":\"stationowl-command\",{more}"))
            .count()
    };
    assert_eq!(named("\"version\":"), 1);
    assert_eq!(named("\"source\":"), 0, "a crate depends on it");
    // others are seen by the same words, so that a new format of cargo does not pass unnoticed
    assert!(text.contains("\"name\":\"stationowl-modbus\",\"source\":"));

    // who opens a connection at all: the readers, the one that asks a server over HTTP, the one
    // that asks this program, and this program
    let mut all = Vec::new();
    for entry in fs::read_dir(root().join("crates")).unwrap() {
        sources(&entry.unwrap().path().join("src"), &mut all);
    }
    let open = all
        .iter()
        .filter(|(_, code)| code.contains("TcpStream::connect"));
    let mut open: Vec<&str> = open.map(|(name, _)| name.as_str()).collect();
    open.sort_unstable();
    assert_eq!(
        open,
        [
            "stationowl-cli/src/remote.rs",
            "stationowl-command/src/wire.rs",
            "stationowl-modbus/src/client.rs",
            "stationowl-mqtt/src/client.rs",
            "stationowl-revisions/src/door.rs"
        ]
    );

    // the listener for MQTT writes in one place, and only what stands in a list without values;
    // from there it goes to the network as it is or through TLS, which adds nothing of its own
    let code = |file: &str| &all.iter().find(|(name, _)| name == file).unwrap().1;
    let listener = code("stationowl-mqtt/src/client.rs");
    let secure = code("stationowl-mqtt/src/secure.rs");
    let words = [
        (listener, "self.line.write(&said.encode())", 1),
        (
            listener,
            "Line::Plain(stream) => stream.write_all(bytes)",
            1,
        ),
        (listener, "Line::Secure(secure) => secure.write(bytes)", 1),
        (listener, ".write(", 2),
        (listener, "write_all", 1),
        (listener, "Write", 1),
        (secure, "self.tls.writer().write_all(bytes)", 1),
        (secure, "self.write(&[])", 1),
        (secure, ".write(", 1),
        (secure, "write_all", 1),
        (secure, ".writer()", 1),
        (secure, "Write", 1),
    ];
    for (code, word, count) in words {
        assert_eq!(code.matches(word).count(), count, "{word}");
    }
    let users = all.iter().filter(|(_, code)| code.contains("Secure::"));
    let users: Vec<&str> = users.map(|(name, _)| name.as_str()).collect();
    assert_eq!(users, ["stationowl-mqtt/src/client.rs"]);
    let said = listener.split("enum Said {").nth(1).unwrap();
    let said: String = said
        .split("\n}")
        .next()
        .unwrap()
        .split_whitespace()
        .collect();
    let four = "Hello(Connect),Listen{id:u16,topics:Vec<String>,},Ping,Goodbye,";
    assert_eq!(said.replace("Vec<String>}", "Vec<String>,}"), four);
}
