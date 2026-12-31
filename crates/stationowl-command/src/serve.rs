// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl-command serve`: the commander for the page (D-089). The web server only carries
//! what the page asks. Who commands signs in here with the password, and every step looks at the
//! permission, the plant and the values itself.

#![expect(
    clippy::disallowed_methods,
    reason = "the desk and the users are told the time here"
)]

use crate::desk::{Desk, Held, Look, Looked};
use crate::{Failed, Field, Journal, PAUSE, only, permit, text};
use crate::{desk, wire};
use stationowl_core::model::{Command, Id, Plant};
use stationowl_revisions::{door, format, id};
use stationowl_runtime::Addresses;
use stationowl_users::{Denied, Users, secret};
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Questions at once.
const MOST: usize = 16;
/// A question comes from this computer, all at once.
const ARRIVE: Duration = Duration::from_secs(2);

/// The plant that runs, with its text and a name for it.
struct Known {
    id: String,
    plant: Plant,
    name: String,
}

struct Service {
    data: PathBuf,
    path: Option<String>,
    /// Empty: where the server says that it simulates them.
    given: Addresses,
    users: Users,
    desk: Mutex<Desk>,
    /// The last plant that was asked for.
    known: Mutex<Option<Arc<Known>>>,
    /// What became of the last command to an equipment, and who gave it; `None` while it is
    /// looked for.
    told: Mutex<HashMap<Id, (String, Option<&'static str>)>>,
}

fn hold<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn serve(path: Option<&str>, data: PathBuf, given: Addresses) -> Result<String, Failed> {
    format::known(&data)?;
    let name = {
        let text = text(path, &data)?;
        text.compile()?;
        text.name
    };
    let journal = Journal {
        data: &data,
        by: "",
        command: "",
    };
    let _only = only(journal)?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let key = secret()?;
    door::open(&data, listener.local_addr()?.port(), &key)?;
    journal.say("started", &name)?;
    println!("commands from the page are taken, {name}; only the simulator gets them");
    io::stdout().flush()?;
    let service = Arc::new(Service {
        users: Users::open(&data)?,
        path: path.map(str::to_string),
        given,
        data,
        desk: Mutex::default(),
        known: Mutex::default(),
        told: Mutex::default(),
    });
    let key: Arc<str> = key.into();
    let open = Arc::new(AtomicUsize::new(0));
    loop {
        let Ok((stream, _)) = listener.accept() else {
            std::thread::sleep(PAUSE);
            continue;
        };
        if open.fetch_add(1, Ordering::Relaxed) >= MOST {
            open.fetch_sub(1, Ordering::Relaxed);
            continue;
        }
        let (service, key, open) = (service.clone(), key.clone(), open.clone());
        std::thread::spawn(move || {
            // whoever asked wrongly or went away gets nothing
            let _ = answer(&service, &key, stream);
            open.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

fn answer(service: &Arc<Service>, key: &str, mut stream: TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(ARRIVE))?;
    stream.set_write_timeout(Some(ARRIVE))?;
    let mut reader = BufReader::new(stream.try_clone()?.take(door::LONGEST));
    let mut line = String::new();
    reader.read_line(&mut line)?;
    stream.write_all(format!("{}\n", door::proof(key, line.trim_end())).as_bytes())?;
    let mut text = String::new();
    reader.read_to_string(&mut text)?;
    let mut lines = text.split('\n');
    if lines.next() != Some(key) {
        return Ok(());
    }
    let mut next = || lines.next().unwrap_or_default();
    let question = Question {
        act: next(),
        model: next(),
        language: next(),
        user: next(),
        secret: next(),
        equipment: next(),
        order: next(),
    };
    let answer = service.answer(&question);
    stream.write_all((answer.join("\n") + "\n").as_bytes())
}

/// The lines of a question after the key.
struct Question<'a> {
    act: &'a str,
    /// The id of the text of the plant that the page shows.
    model: &'a str,
    language: &'a str,
    /// Who is signed in at the server.
    user: &'a str,
    /// The password to enter, and what was given for it afterwards.
    secret: &'a str,
    equipment: &'a str,
    order: &'a str,
}

/// One word, and lines of fields for some of them.
type Said = Vec<String>;

fn word(word: &str) -> Said {
    vec![word.to_string()]
}

/// A text as one field of a line.
fn field(text: &str) -> String {
    text.replace(['\t', '\n', '\r'], " ")
}

fn condition(looked: &Looked) -> String {
    let holds = if looked.holds { "yes" } else { "no" };
    let [why, needs, now] = [&looked.why, &looked.needs, &looked.now].map(|t| field(t));
    format!("condition\t{why}\t{needs}\t{now}\t{holds}")
}

/// Values that were read before, for several commands that need the same.
struct Seen(HashMap<Id, Option<f64>>);

impl desk::Field for Seen {
    fn read(&mut self, _: &Plant, tags: &[Id]) -> Vec<Option<f64>> {
        tags.iter()
            .map(|t| self.0.get(t).copied().flatten())
            .collect()
    }

    fn write(&mut self, _: &Command, _: &Look) -> Result<(), wire::Refused> {
        Err(wire::Refused::Impossible)
    }
}

impl Service {
    fn answer(self: &Arc<Service>, q: &Question) -> Said {
        let said = match q.act {
            "may" => self
                .allowed(q.user)
                .map(|yes| if yes { word("yes") } else { word("no") }),
            "enter" => self.enter(q),
            "leave" => {
                self.users.sign_out(q.secret);
                Ok(word("left"))
            }
            "look" => self.look(q),
            "select" | "confirm" | "drop" => self.act(q),
            "result" => self
                .permitted(q)
                .map(|no| no.unwrap_or_else(|| self.result(q))),
            _ => Ok(word("unknown")),
        };
        said.unwrap_or_else(|Failed(_, text)| {
            eprintln!("stationowl-command: {text}");
            vec!["trouble".to_string(), field(&text)]
        })
    }

    fn allowed(&self, name: &str) -> Result<bool, Failed> {
        Ok(permit::who(&self.data)?.iter().any(|u| u.name == name))
    }

    fn enter(&self, q: &Question) -> Result<Said, Failed> {
        let journal = self.journal(q.user, "");
        let session = match self.users.sign_in(q.user, q.secret, Instant::now()) {
            Ok(session) => session,
            // it is not checked, so there is nothing to tell
            Err(Denied::Wait(left)) => {
                return Ok(vec!["wait".to_string(), left.as_secs().max(1).to_string()]);
            }
            Err(denied) => {
                journal.say("refused", &denied.to_string())?;
                return Ok(word("wrong"));
            }
        };
        if self.allowed(q.user)? {
            Ok(vec!["entered".to_string(), session])
        } else {
            self.users.sign_out(&session);
            journal.say("refused", &format!("{} may not command", q.user))?;
            Ok(word("refused"))
        }
    }

    fn journal<'a>(&'a self, by: &'a str, command: &'a str) -> Journal<'a> {
        Journal {
            data: &self.data,
            by,
            command,
        }
    }

    /// What to answer to somebody who may not command now, looked at every time.
    fn permitted(&self, q: &Question) -> Result<Option<Said>, Failed> {
        let user = self.users.who(q.secret, Instant::now());
        // the one who is signed in at the page, and nobody else
        let Some(user) = user.filter(|u| u.name == q.user) else {
            return Ok(Some(word("over")));
        };
        let may = permit::who(&self.data)?.contains(&user);
        Ok((!may).then(|| word("refused")))
    }

    /// The plant that runs, unless the page shows another one.
    fn known(&self, q: &Question) -> Result<Option<Arc<Known>>, Failed> {
        // files that were given at the start end with the first revision
        let revised = stationowl_revisions::last(&self.data)?.is_some();
        let path = self.path.as_deref().filter(|_| !revised);
        let text = text(path, &self.data)?;
        let id = id(&text.text);
        if id != q.model {
            return Ok(None);
        }
        let mut known = hold(&self.known);
        if let Some(known) = known.as_ref().filter(|k| k.id == id && k.name == text.name) {
            return Ok(Some(known.clone()));
        }
        let new = Arc::new(Known {
            id,
            plant: text.compile()?,
            name: text.name,
        });
        *known = Some(new.clone());
        Ok(Some(new))
    }

    fn field<'a>(&self, journal: Journal<'a>) -> Result<Field<'a>, Failed> {
        let devices = if self.given.is_empty() {
            door::simulated(&self.data)?.into_iter().collect()
        } else {
            self.given.clone()
        };
        Ok(Field { devices, journal })
    }

    /// Which commands an equipment has and what holds each of them back now.
    fn look(&self, q: &Question) -> Result<Said, Failed> {
        if let Some(no) = self.permitted(q)? {
            return Ok(no);
        }
        let Some(known) = self.known(q)? else {
            return Ok(word("other"));
        };
        let plant = known.plant.in_language(q.language);
        let all = plant.commands.iter();
        let commands: Vec<&Command> = all
            .filter(|c| c.equipment.as_str() == q.equipment)
            .collect();
        let conditions = commands.iter().flat_map(|c| plant.conditions_of(c));
        let mut tags: Vec<Id> = conditions.map(|c| c.tag.clone()).collect();
        tags.sort();
        tags.dedup();
        let values = match tags.is_empty() {
            true => Vec::new(),
            false => desk::Field::read(&mut self.field(self.journal(q.user, ""))?, &plant, &tags),
        };
        let mut seen = Seen(tags.into_iter().zip(values).collect());
        let mut said = word("commands");
        for command in commands {
            said.push(format!("command\t{}", command.order));
            let look = Look::at(&plant, command, &mut seen);
            said.extend(look.conditions.iter().map(condition));
        }
        Ok(said)
    }

    fn act(self: &Arc<Service>, q: &Question) -> Result<Said, Failed> {
        // one at a time; everything is looked at after the wait
        let mut desk = hold(&self.desk);
        let name = format!("{} {}", q.equipment, q.order);
        let journal = self.journal(q.user, &name);
        if let Some(no) = self.permitted(q)? {
            journal.say("refused", "not signed in here, or without the permission")?;
            return Ok(no);
        }
        let known = self.known(q)?;
        let find = |plant: &Plant| {
            let mut all = plant.commands.iter();
            let is =
                |c: &&Command| c.equipment.as_str() == q.equipment && c.order.word() == q.order;
            all.find(is).cloned()
        };
        let Some((known, command)) = known.and_then(|k| Some((k.clone(), find(&k.plant)?))) else {
            return Ok(word("other"));
        };
        let plant = &known.plant;
        let mut field = self.field(journal)?;
        let now = Instant::now();
        let held = match q.act {
            "drop" => {
                if desk.leave(q.secret, &command.equipment) {
                    journal.say("dropped", "nothing was sent")?;
                }
                return Ok(word("dropped"));
            }
            "select" => match desk.select(q.secret, plant, &command, &mut field, now) {
                Ok(look) => {
                    let line = format!("{}: {}", known.name, look.values());
                    if let Err(e) = journal.say("selected", &line) {
                        desk.leave(q.secret, &command.equipment);
                        return Err(e.into());
                    }
                    let mut said = word("selected");
                    said.push(format!("seconds\t{}", desk::CONFIRM.as_secs()));
                    said.extend(look.conditions.iter().map(condition));
                    return Ok(said);
                }
                Err(held) => held,
            },
            _ => match desk.confirm(q.secret, plant, &command, &mut field, now) {
                Ok(()) => {
                    let pending = (q.secret.to_string(), None);
                    hold(&self.told).insert(command.equipment.clone(), pending);
                    let (service, by) = (self.clone(), q.user.to_string());
                    let session = q.secret.to_string();
                    std::thread::spawn(move || service.watch(&session, &by, &command));
                    return Ok(word("sent"));
                }
                Err(held) => held,
            },
        };
        journal.say(held.word(), &held.to_string())?;
        Ok(match held {
            Held::Taken => word("taken"),
            Held::NotSelected => word("unselected"),
            Held::Late => word("late"),
            Held::Changed => word("other"),
            Held::Conditions(why) => {
                let lines = why.iter().map(condition);
                std::iter::once("held".to_string()).chain(lines).collect()
            }
            Held::Write(refused) => vec!["unsent".to_string(), field_of(&refused)],
        })
    }

    /// Looks for the effect, also when nobody asks for it any more: the journal needs an end.
    fn watch(&self, session: &str, by: &str, command: &Command) {
        let name = command.name();
        let journal = self.journal(by, &name);
        let outcome = loop {
            std::thread::sleep(PAUSE);
            let Ok(mut field) = self.field(journal) else {
                continue;
            };
            let found = hold(&self.desk).result(&command.equipment, &mut field, Instant::now());
            if let Some(outcome) = found {
                break outcome;
            }
        };
        if let Err(e) = journal.say(outcome.word(), &outcome.to_string()) {
            eprintln!("stationowl-command: {name}: {outcome}; not written down: {e}");
        }
        let told = (session.to_string(), Some(outcome.word()));
        hold(&self.told).insert(command.equipment.clone(), told);
    }

    fn result(&self, q: &Question) -> Said {
        let told = hold(&self.told);
        let mut all = told.iter();
        let own = all.find(|(id, (session, _))| id.as_str() == q.equipment && session == q.secret);
        word(own.map_or("unselected", |(_, (_, word))| word.unwrap_or("waiting")))
    }
}

fn field_of(refused: &wire::Refused) -> String {
    field(&refused.to_string())
}
