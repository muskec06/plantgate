// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The `plantgate-command` program: the only one that can write to a device (D-076), and so far
//! only to the simulator on this computer (D-072). It stays a process of its own, so that a fault
//! in the collector or the web server cannot command anything.
//!
//! Exit codes: 0 done, 1 refused or without effect, 2 it could not run.

mod desk;
mod permit;
mod wire;

use desk::Desk;
use plantgate_core::lang::{Files, compile};
use plantgate_core::model::{Command, Id, Plant};
use plantgate_runtime::{Addresses, scan_once};
use plantgate_users::{Users, ask};
use std::fs::{File, TryLockError};
use std::io;
use std::net::SocketAddr;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// Between two looks at the state after a command.
const PAUSE: Duration = Duration::from_millis(200);
/// What a wrong password costs.
const GUESS: Duration = Duration::from_secs(2);

const HELP: &str = "\
plantgate-command: switches an equipment of the simulated plant on this computer

Usage:
  plantgate-command allow <data> <name>    a user of this data folder may command
  plantgate-command deny <data> <name>     and may not any more
  plantgate-command list <data>            who may
  plantgate-command send [path] <equipment> <command> --data <folder> --user <name>
      --device <a>=<b>  the simulated device a of the plant answers at b on this computer

`send` shows the conditions and the state, waits 20 s for the command to be typed again, looks at
the conditions once more, sends it and tells whether the state shows it within 15 s. Once a plant
was changed with `plantgate apply`, the last revision in the data folder counts; leave <path> out.

No role brings the permission, not even admin. The password is read from the input or from
PLANTGATE_PASSWORD. A real device is never written to: only the simulator of plantgate is.";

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
        ["send", ref rest @ ..] => {
            let end = rest.iter().position(|a| a.starts_with("--"));
            let (what, rest) = rest.split_at(end.unwrap_or(rest.len()));
            match *what {
                [equipment, order] => send(None, equipment, order, rest),
                [path, equipment, order] => send(Some(path), equipment, order, rest),
                _ => Err(usage("send [path] <equipment> <command>")),
            }
        }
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

fn send(path: Option<&str>, equipment: &str, order: &str, rest: &[&str]) -> Result<String, Failed> {
    let (mut data, mut user, mut devices) = (None, None, Addresses::new());
    for pair in rest.chunks(2) {
        match *pair {
            ["--data", folder] => data = Some(Path::new(folder)),
            ["--user", name] => user = Some(name),
            ["--device", text] => {
                let (a, b) = (text.split_once('='))
                    .ok_or_else(|| usage("--device 10.0.0.5:502=127.0.0.1:5020"))?;
                devices.insert(a.to_string(), b.to_string());
            }
            _ => return Err(usage(&format!("'{}' is not known here", pair[0]))),
        }
    }
    let (Some(data), Some(user)) = (data, user) else {
        return Err(usage("who commands? --data <folder> --user <name>"));
    };
    let plan = plant(path, data)?;
    let command = find(&plan, equipment, order)?;
    let mut field = Field { devices };
    field.address(command)?;

    let password = match std::env::var("PLANTGATE_PASSWORD") {
        Ok(password) => password,
        Err(_) => ask(false)?,
    };
    let users = Users::open(data)?;
    let session = users
        .sign_in(user, &password, Instant::now())
        .map_err(|e| {
            // the next start of this program does not know of this one
            std::thread::sleep(GUESS);
            refused(e)
        })?;
    may(&users, data, &session)?;
    let _only = only(data)?;

    let mut desk = Desk::default();
    let look = desk
        .select(&session, &plan, command, &mut field, Instant::now())
        .map_err(refused)?;
    println!("{look}");
    let typed = typed(&format!(
        "type '{order}' within {} s to do it:",
        desk::CONFIRM.as_secs()
    ))?;
    if typed.as_deref() != Some(order) {
        return Err(refused(match typed {
            Some(_) => "something else was typed; nothing was sent",
            None => "too late; nothing was sent",
        }));
    }
    // everything may have changed meanwhile: the permission, the plant, the values
    may(&users, data, &session)?;
    let plan = plant(path, data)?;
    let command = find(&plan, equipment, order)?;
    desk.confirm(&session, &plan, command, &mut field, Instant::now())
        .map_err(refused)?;
    println!("sent: {}", command.name());
    loop {
        match desk.result(&command.equipment, &mut field, Instant::now()) {
            Some(outcome) if outcome.is_good() => return Ok(outcome.to_string()),
            Some(outcome) => return Err(refused(outcome)),
            None => std::thread::sleep(PAUSE),
        }
    }
}

fn find<'a>(plant: &'a Plant, equipment: &str, order: &str) -> Result<&'a Command, Failed> {
    let mut all = plant.commands.iter();
    all.find(|c| c.equipment.as_str() == equipment && c.order.word() == order)
        .ok_or_else(|| usage(&format!("the plant has no command {equipment} {order}")))
}

/// The plant that runs with this data folder (D-053): its last revision, or else the files.
fn plant(path: Option<&str>, data: &Path) -> Result<Plant, Failed> {
    let files = path.map(|path| {
        let files = Files::load(Path::new(path));
        files.map_err(|e| Failed(2, format!("{path}: {e}")))
    });
    let files = match (files.transpose()?, plantgate_revisions::last(data)?) {
        (Some(files), Some(last)) if files.joined() != last.text => {
            let text = format!("revision {} runs, not these files", last.number);
            return Err(refused(format!("{text}\nhint: leave the path out")));
        }
        (_, Some(last)) => Files::single(&format!("revision {}", last.number), &last.text),
        (Some(files), None) => files,
        (None, None) => {
            let text = "nothing was applied in this data folder: name the files of the plant";
            return Err(usage(text));
        }
    };
    let outcome = compile(&files);
    outcome.plant.ok_or_else(|| {
        let text = "the plant has errors, see plantgate check";
        Failed(2, text.to_string())
    })
}

/// Whether the person of a session may command at this moment.
fn may(users: &Users, data: &Path, session: &str) -> Result<(), Failed> {
    let user = users.who(session, Instant::now());
    let user = user.ok_or_else(|| refused("the user is not there any more"))?;
    if permit::who(data)?.contains(&user) {
        Ok(())
    } else {
        Err(refused(format!("{} may not command", user.name)))
    }
}

/// One process commands with a data folder at a time.
fn only(data: &Path) -> Result<File, Failed> {
    let file = File::create(data.join("command.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(refused("somebody else is commanding now")),
        Err(TryLockError::Error(e)) => Err(e.into()),
    }
}

/// The next line of the input, if it comes in time.
fn typed(prompt: &str) -> io::Result<Option<String>> {
    println!("{prompt}");
    let (tell, hear) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        // an input that ends says nothing, which is not the command
        let _ = io::stdin().read_line(&mut line);
        let _ = tell.send(line.trim().to_string());
    });
    Ok(hear.recv_timeout(desk::CONFIRM).ok())
}

/// The devices of the plant, or where they answer instead.
struct Field {
    devices: Addresses,
}

impl Field {
    fn address(&self, command: &Command) -> Result<SocketAddr, Failed> {
        let device = &command.device;
        let text = self.devices.get(device).unwrap_or(device);
        // no name is looked up: the answer could be another computer
        text.parse().map_err(|_| {
            usage(&format!(
                "'{text}' is no address of this computer: --device {device}=127.0.0.1:5020"
            ))
        })
    }
}

impl desk::Field for Field {
    fn read(&mut self, plant: &Plant, tags: &[Id]) -> Vec<Option<f64>> {
        // only what is asked for, so that a large plant does not make it slow
        let mut few = plant.clone();
        few.tags.retain(|t| tags.contains(t.id()));
        few.sources.retain(|s| tags.contains(&s.tag));
        few.alarms.clear();
        let store = scan_once(&few, &self.devices);
        let good = |id| store.get(id).and_then(|reading| reading.good());
        tags.iter().map(good).collect()
    }

    fn write(&mut self, command: &Command) -> Result<(), wire::Refused> {
        let address = self
            .address(command)
            .map_err(|_| wire::Refused::Impossible)?;
        wire::send(address, command)
    }
}
