// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The `stationowl-command` program: the only one that can write to a device (D-076), and so far
//! only to the simulator on this computer (D-072). It stays a process of its own, so that a fault
//! in the collector or the web server cannot command anything.
//!
//! Exit codes: 0 done, 1 refused or without effect, 2 it could not run.

mod desk;
mod permit;
mod serve;
mod wire;

use desk::{Desk, Look};
use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Command, Id, Plant};
use stationowl_revisions::commands::{self, Entry};
use stationowl_revisions::{door, format};
use stationowl_runtime::{Addresses, date, now, scan_once};
use stationowl_users::{Users, ask};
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
stationowl-command: switches an equipment of the simulated plant on this computer

Usage:
  stationowl-command allow <data> <name>    a user of this data folder may command
  stationowl-command deny <data> <name>     and may not any more
  stationowl-command list <data>            who may
  stationowl-command serve [path] --data <folder>
                                           takes commands from the page of `stationowl serve`
  stationowl-command send [path] <equipment> <command> --data <folder> --user <name>
      --device <a>=<b>  the simulated device a of the plant answers at b on this computer;
                        `stationowl serve --simulate --data <folder>` says it by itself

`send` shows the conditions and the state, waits 20 s for the command to be typed again, looks at
the conditions once more, sends it and tells whether the state shows it within 15 s. Once a plant
was changed with `stationowl apply`, the last revision in the data folder counts; leave <path> out.

`serve` does the same for the page, until it is ended: it listens on 127.0.0.1, and who wants to
command types the password there once more. While it runs, `send` has to wait.

Every step is written into commands.log in the data folder: stationowl history <data> --commands.

No role brings the permission, not even admin. The password is read from the input or from
STATIONOWL_PASSWORD. A real device is never written to: only the simulator of stationowl is.";

/// Why it was not done, with the exit code.
struct Failed(u8, String);

impl From<io::Error> for Failed {
    fn from(e: io::Error) -> Failed {
        Failed(2, e.to_string())
    }
}

fn usage(text: &str) -> Failed {
    Failed(2, format!("{text}\nhint: stationowl-command --help"))
}

fn refused(text: impl ToString) -> Failed {
    Failed(1, text.to_string())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        [] | ["--help" | "-h", ..] => Ok(HELP.to_string()),
        ["allow", folder, name] => permission(Path::new(folder), name, true),
        ["deny", folder, name] => permission(Path::new(folder), name, false),
        ["list", folder] => list(Path::new(folder)),
        ["send", ref rest @ ..] => {
            let (what, rest) = apart(rest);
            match *what {
                [equipment, order] => send(None, equipment, order, rest),
                [path, equipment, order] => send(Some(path), equipment, order, rest),
                _ => Err(usage("send [path] <equipment> <command>")),
            }
        }
        ["serve", ref rest @ ..] => {
            let (what, rest) = apart(rest);
            serve_page(what, rest)
        }
        _ => Err(usage("allow, deny, list, send or serve")),
    };
    match done {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(Failed(code, text)) => {
            eprintln!("stationowl-command: {text}");
            ExitCode::from(code)
        }
    }
}

/// The words before the first option, and the options.
fn apart<'a, 'b>(args: &'a [&'b str]) -> (&'a [&'b str], &'a [&'b str]) {
    let end = args.iter().position(|a| a.starts_with("--"));
    args.split_at(end.unwrap_or(args.len()))
}

fn serve_page(what: &[&str], rest: &[&str]) -> Result<String, Failed> {
    let given = given(rest)?;
    let Some(data) = given.data else {
        return Err(usage("for which server? --data <folder>"));
    };
    match (what, given.user) {
        ([], None) => serve::serve(None, data.to_path_buf(), given.devices),
        ([path], None) => serve::serve(Some(path), data.to_path_buf(), given.devices),
        _ => Err(usage("serve [path] --data <folder>")),
    }
}

fn permission(folder: &Path, name: &str, may: bool) -> Result<String, Failed> {
    format::known(folder)?;
    let (word, text) = if may {
        permit::allow(folder, name)?;
        ("allowed", format!("{name} may command now"))
    } else {
        permit::deny(folder, name)?;
        ("denied", format!("{name} may not command any more"))
    };
    // who sits at this computer is not known, only what was done
    let journal = Journal {
        data: folder,
        by: "",
        command: "",
    };
    journal.say(word, &text)?;
    Ok(text)
}

/// Writes down what one person does with one command.
#[derive(Clone, Copy)]
struct Journal<'a> {
    data: &'a Path,
    by: &'a str,
    command: &'a str,
}

impl Journal<'_> {
    fn say(&self, what: &str, text: &str) -> io::Result<()> {
        let entry = Entry {
            time: date::iso(now()),
            by: self.by.to_string(),
            command: self.command.to_string(),
            what: what.to_string(),
            text: text.to_string(),
        };
        let done = commands::add(self.data, &entry);
        done.map_err(|e| io::Error::other(format!("{}: {e}", commands::FILE)))
    }

    /// The reason why it ends here, written down.
    fn end(&self, what: &str, text: impl ToString) -> Failed {
        let text = text.to_string();
        match self.say(what, &text) {
            Ok(()) => refused(text),
            Err(e) => refused(format!("{text}; not written down: {e}")),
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

/// What stands behind the two dashes.
#[derive(Default)]
struct Given<'a> {
    data: Option<&'a Path>,
    user: Option<&'a str>,
    devices: Addresses,
}

fn given<'a>(rest: &[&'a str]) -> Result<Given<'a>, Failed> {
    let mut given = Given::default();
    for pair in rest.chunks(2) {
        match *pair {
            ["--data", folder] => given.data = Some(Path::new(folder)),
            ["--user", name] => given.user = Some(name),
            ["--device", text] => {
                let (a, b) = (text.split_once('='))
                    .ok_or_else(|| usage("--device 10.0.0.5:502=127.0.0.1:5020"))?;
                given.devices.insert(a.to_string(), b.to_string());
            }
            _ => return Err(usage(&format!("'{}' is not known here", pair[0]))),
        }
    }
    Ok(given)
}

#[expect(clippy::disallowed_methods, reason = "the desk is told the time here")]
fn send(path: Option<&str>, equipment: &str, order: &str, rest: &[&str]) -> Result<String, Failed> {
    let Given {
        data,
        user,
        mut devices,
    } = given(rest)?;
    let (Some(data), Some(user)) = (data, user) else {
        return Err(usage("who commands? --data <folder> --user <name>"));
    };
    if devices.is_empty() {
        devices.extend(door::simulated(data)?);
    }
    format::known(data)?;
    let (plan, revision) = plant(path, data)?;
    let command = find(&plan, equipment, order)?;
    let name = command.name();
    let journal = Journal {
        data,
        by: user,
        command: &name,
    };
    let mut field = Field { devices, journal };
    field.address(command)?;

    let password = match std::env::var("STATIONOWL_PASSWORD") {
        Ok(password) => password,
        Err(_) => ask(false)?,
    };
    let users = Users::open(data)?;
    let session = users
        .sign_in(user, &password, Instant::now())
        .map_err(|e| {
            // the next start of this program does not know of this one
            std::thread::sleep(GUESS);
            journal.end("refused", e)
        })?;
    may(&users, &session, journal)?;
    let _only = only(journal)?;

    let mut desk = Desk::default();
    let look = desk
        .select(&session, &plan, command, &mut field, Instant::now())
        .map_err(|held| journal.end(held.word(), held))?;
    journal.say("selected", &format!("{revision}: {}", look.values()))?;
    println!("{look}");
    let typed = typed(&format!(
        "type '{order}' within {} s to do it:",
        desk::CONFIRM.as_secs()
    ))?;
    if typed.as_deref() != Some(order) {
        return Err(match typed {
            Some(_) => journal.end("dropped", "something else was typed; nothing was sent"),
            None => journal.end("late", "too late; nothing was sent"),
        });
    }
    // everything may have changed meanwhile: the permission, the plant, the values
    may(&users, &session, journal)?;
    let (plan, _) = plant(path, data)?;
    let command = find(&plan, equipment, order)?;
    desk.confirm(&session, &plan, command, &mut field, Instant::now())
        .map_err(|held| journal.end(held.word(), held))?;
    println!("sent: {name}");
    loop {
        match desk.result(&command.equipment, &mut field, Instant::now()) {
            Some(outcome) if outcome.is_good() => {
                let text = outcome.to_string();
                journal.say(outcome.word(), &text)?;
                return Ok(text);
            }
            Some(outcome) => return Err(journal.end(outcome.word(), outcome)),
            None => std::thread::sleep(PAUSE),
        }
    }
}

fn find<'a>(plant: &'a Plant, equipment: &str, order: &str) -> Result<&'a Command, Failed> {
    let mut all = plant.commands.iter();
    all.find(|c| c.equipment.as_str() == equipment && c.order.word() == order)
        .ok_or_else(|| usage(&format!("the plant has no command {equipment} {order}")))
}

/// The text of a plant.
struct Text {
    files: Files,
    /// As a server knows it.
    text: String,
    /// `revision 3`
    name: String,
}

impl Text {
    fn compile(&self) -> Result<Plant, Failed> {
        compile(&self.files).plant.ok_or_else(|| {
            let text = "the plant has errors, see stationowl check";
            Failed(2, text.to_string())
        })
    }
}

/// The plant that runs with this data folder (D-053): its last revision, or else the files.
fn text(path: Option<&str>, data: &Path) -> Result<Text, Failed> {
    let files = path.map(|path| {
        let files = Files::load(Path::new(path));
        files.map_err(|e| Failed(2, format!("{path}: {e}")))
    });
    match (files.transpose()?, stationowl_revisions::last(data)?) {
        (Some(files), Some(last)) if files.joined() != last.text => {
            let text = format!("revision {} runs, not these files", last.number);
            Err(refused(format!("{text}\nhint: leave the path out")))
        }
        (_, Some(last)) => {
            let name = format!("revision {}", last.number);
            Ok(Text {
                files: Files::single(&name, &last.text),
                text: last.text,
                name,
            })
        }
        (Some(files), None) => Ok(Text {
            text: files.joined(),
            files,
            name: "as in the files".to_string(),
        }),
        (None, None) => {
            let text = "nothing was applied in this data folder: name the files of the plant";
            Err(usage(text))
        }
    }
}

fn plant(path: Option<&str>, data: &Path) -> Result<(Plant, String), Failed> {
    let text = text(path, data)?;
    Ok((text.compile()?, text.name))
}

/// Whether the person of a session may command at this moment.
#[expect(
    clippy::disallowed_methods,
    reason = "the users are told the time here"
)]
fn may(users: &Users, session: &str, journal: Journal) -> Result<(), Failed> {
    let user = users.who(session, Instant::now());
    let user = user.ok_or_else(|| journal.end("refused", "the user is not there any more"))?;
    if permit::who(journal.data)?.contains(&user) {
        Ok(())
    } else {
        Err(journal.end("refused", format!("{} may not command", user.name)))
    }
}

/// One process commands with a data folder at a time.
fn only(journal: Journal) -> Result<File, Failed> {
    let file = File::create(journal.data.join("command.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => {
            Err(journal.end("held", "somebody else is commanding now"))
        }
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

/// How long a broker may take to tell a value. One that comes later is not known, and a condition
/// on it holds the command back.
const TOLD: Duration = Duration::from_secs(3);

/// The devices of the plant, or where they answer instead.
struct Field<'a> {
    devices: Addresses,
    journal: Journal<'a>,
}

impl Field<'_> {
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

impl desk::Field for Field<'_> {
    fn read(&mut self, plant: &Plant, tags: &[Id]) -> Vec<Option<f64>> {
        // only what is asked for, so that a large plant does not make it slow
        let mut few = plant.clone();
        few.tags.retain(|t| tags.contains(t.id()));
        few.sources.retain(|s| tags.contains(&s.tag));
        few.alarms.clear();
        let store = scan_once(&few, &self.devices, TOLD);
        let good = |id| store.get(id).and_then(|reading| reading.good());
        tags.iter().map(good).collect()
    }

    fn write(&mut self, command: &Command, look: &Look) -> Result<(), wire::Refused> {
        let address = self
            .address(command)
            .map_err(|_| wire::Refused::Impossible)?;
        // first the line, then the command: nothing is sent that is not written down
        let text = format!("{} at {address}: {}", command.place(), look.values());
        self.journal.say("confirmed", &text)?;
        wire::send(address, command)
    }
}
