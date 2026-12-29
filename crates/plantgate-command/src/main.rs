// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The `plantgate-command` program: the only one that can write to a device (D-076), and so far
//! only to the simulator on this computer (D-072). It stays a process of its own, so that a fault
//! in the collector or the web server cannot command anything.
//!
//! Exit codes: 0 done, 1 refused, 2 it could not run.

mod permit;
mod wire;

use plantgate_core::lang::{Files, compile};
use plantgate_core::model::{Command, Plant};
use plantgate_users::{Users, ask};
use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

const HELP: &str = "\
plantgate-command: switches an equipment of the simulated plant on this computer

Usage:
  plantgate-command allow <data> <name>    a user of this data folder may command
  plantgate-command deny <data> <name>     and may not any more
  plantgate-command list <data>            who may
  plantgate-command send <path> <equipment> <command> --data <folder> --user <name>
      --device <a>=<b>  the simulated device a of the plant answers at b on this computer

No role brings the permission, not even admin. The password is read from the input or from
PLANTGATE_PASSWORD. A real device is never written to: only the simulator of plantgate is.
A command with a condition is not sent yet, because nothing looks at the condition.";

/// Why it was not done, with the exit code.
struct Failed(u8, String);

impl From<io::Error> for Failed {
    fn from(e: io::Error) -> Failed {
        Failed(2, e.to_string())
    }
}

fn usage(text: &str) -> Failed {
    Failed(2, format!("{text}\nhint: plantgate-command --help"))
}

fn refused(text: impl ToString) -> Failed {
    Failed(1, text.to_string())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        [] | ["--help" | "-h", ..] => Ok(HELP.to_string()),
        ["allow", folder, name] => (permit::allow(Path::new(folder), name))
            .map(|()| format!("{name} may command now"))
            .map_err(Failed::from),
        ["deny", folder, name] => (permit::deny(Path::new(folder), name))
            .map(|()| format!("{name} may not command any more"))
            .map_err(Failed::from),
        ["list", folder] => list(Path::new(folder)),
        ["send", path, equipment, order, ref rest @ ..] => send(path, equipment, order, rest),
        _ => Err(usage("allow, deny, list or send")),
    };
    match done {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(Failed(code, text)) => {
            eprintln!("plantgate-command: {text}");
            ExitCode::from(code)
        }
    }
}

fn list(folder: &Path) -> Result<String, Failed> {
    let names: Vec<String> = permit::who(folder)?.into_iter().map(|u| u.name).collect();
    Ok(match names.len() {
        0 => "nobody may command".to_string(),
        _ => names.join("\n"),
    })
}

fn send(path: &str, equipment: &str, order: &str, rest: &[&str]) -> Result<String, Failed> {
    let (mut data, mut user, mut devices) = (None, None, Vec::new());
    for pair in rest.chunks(2) {
        match *pair {
            ["--data", folder] => data = Some(Path::new(folder)),
            ["--user", name] => user = Some(name),
            ["--device", text] => devices.push(text),
            _ => return Err(usage(&format!("'{}' is not known here", pair[0]))),
        }
    }
    let (Some(data), Some(user)) = (data, user) else {
        return Err(usage("who commands? --data <folder> --user <name>"));
    };
    let plant = plant(path)?;
    let mut all = plant.commands.iter();
    let command = all
        .find(|c| c.equipment.as_str() == equipment && c.order.word() == order)
        .ok_or_else(|| usage(&format!("the plant has no command {equipment} {order}")))?;
    let address = address(command, &devices)?;
    allowed(data, user)?;
    if let Some(condition) = plant.conditions_of(command).next() {
        return Err(refused(format!(
            "{} needs {}, and nothing looks at that yet",
            command.name(),
            condition.needs()
        )));
    }
    wire::send(address, command).map_err(refused)?;
    Ok(format!("sent: {}", command.name()))
}

fn plant(path: &str) -> Result<Plant, Failed> {
    let files = Files::load(Path::new(path)).map_err(|e| Failed(2, format!("{path}: {e}")))?;
    let outcome = compile(&files);
    outcome.plant.ok_or_else(|| {
        let text = format!("{path} has errors, see plantgate check");
        Failed(2, text)
    })
}

/// Where the device of a command answers: the plant's own address, or the one given for it.
fn address(command: &Command, devices: &[&str]) -> Result<SocketAddr, Failed> {
    let device = command.device.as_str();
    let mut given = devices.iter().rev().filter_map(|text| text.split_once('='));
    let text = given.find(|(a, _)| *a == device).map_or(device, |(_, b)| b);
    // no name is looked up: the answer could be another computer
    text.parse().map_err(|_| {
        usage(&format!(
            "'{text}' is no address of this computer: --device {device}=127.0.0.1:5020"
        ))
    })
}

/// The password first, so that somebody without it does not learn who may command.
fn allowed(data: &Path, name: &str) -> Result<(), Failed> {
    let password = match std::env::var("PLANTGATE_PASSWORD") {
        Ok(password) => password,
        Err(_) => ask(false)?,
    };
    let users = Users::open(data)?;
    users
        .sign_in(name, &password, Instant::now())
        .map_err(refused)?;
    if permit::who(data)?.iter().any(|u| u.name == name) {
        Ok(())
    } else {
        Err(refused(format!("{name} may not command")))
    }
}
