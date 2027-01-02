// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What has to be done on the machines, how much of it is used up, and who did it when (D-130).
//! That a service was done is a line of `services.log`. A line is never changed or deleted: one
//! that was wrong is taken back by another one.

use crate::date::{DAY, iso, parse};
use crate::energy::Trouble;
use crate::history::trend;
use crate::{Change, LAST, Millis, Reading, Runtime, days, now};
use stationowl_core::lists::{Table, names};
use stationowl_core::model::service::{Interval, Service};
use stationowl_core::model::{Id, Plant, Tag};
use stationowl_energy::report::{day_text, local_text};
use stationowl_figures::Figures;
use stationowl_revisions::lines;
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

pub use stationowl_service::{Counters, Done, Standing, State, Used};
use stationowl_service::{order, standing};

pub const FILE: &str = "services.log";
/// Written at, by, service, what, done at, hours, the number that is taken back, note.
const FIELDS: usize = 8;
const DONE: &str = "done";
const BACK: &str = "taken-back";

/// That a service was done, and whether that still counts.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// When it was written down; in UTC.
    pub written: String,
    pub service: String,
    pub done: Done,
    /// Who took it back, and when that was written.
    pub back: Option<(String, String)>,
}

/// Everything that was written down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Book {
    pub entries: Vec<Entry>,
    pub faults: Vec<String>,
    /// How many lines there are, and the hash of the last one.
    pub lines: usize,
    pub last: Option<String>,
}

impl Book {
    /// The last time a service was done, as it is known now.
    pub fn done(&self, service: &str) -> Option<&Done> {
        let own = self.entries.iter();
        let own = own.filter(|e| e.service == service && e.back.is_none());
        own.map(|e| &e.done).max_by_key(|d| (d.at, d.number))
    }
}

pub fn read(folder: &Path) -> io::Result<Book> {
    let lines = lines::read(folder, FILE, FIELDS)?;
    let mut out = Book {
        faults: lines.faults,
        lines: lines.all.len(),
        last: lines.last,
        ..Book::default()
    };
    for (number, fields) in lines.all {
        let [written, by, service, what, at, hours, of, note] = &fields[..] else {
            continue;
        };
        match (what.as_str(), parse(at)) {
            (DONE, Some(at)) => out.entries.push(Entry {
                written: written.clone(),
                service: service.clone(),
                done: Done {
                    number,
                    at,
                    by: by.clone(),
                    hours: hours.parse().ok(),
                    note: note.clone(),
                },
                back: None,
            }),
            (BACK, _) => {
                let of = of.parse().ok();
                let entry = out.entries.iter_mut().find(|e| Some(e.done.number) == of);
                if let Some(entry) = entry.filter(|e| e.back.is_none()) {
                    entry.back = Some((by.clone(), written.clone()));
                }
            }
            _ => out
                .faults
                .push(format!("{FILE}:{number}: nobody knows what '{what}' is")),
        }
    }
    Ok(out)
}

/// What somebody says about a service that was done.
#[derive(Clone, Copy, Debug, Default)]
pub struct Said<'a> {
    pub by: &'a str,
    /// Local time such as `2027-01-02` or `2027-01-02T14:00`; now without it.
    pub at: Option<&'a str>,
    pub hours: Option<&'a str>,
    pub note: &'a str,
}

fn wrong<T>(text: impl Into<String>) -> Result<T, Trouble> {
    Err(Trouble::Question(text.into()))
}

pub fn find<'a>(plant: &'a Plant, id: &str) -> Result<&'a Service, Trouble> {
    if let Some(service) = plant.services.iter().find(|s| s.id.as_str() == id) {
        return Ok(service);
    }
    let of = |s: &&Service| s.equipment.as_str() == id || s.id.as_str().ends_with(id);
    let near: Vec<&str> = (plant.services.iter().filter(of))
        .take(5)
        .map(|s| s.id.as_str())
        .collect();
    wrong(match near.is_empty() {
        true => format!("the plant has no service '{id}'"),
        false => format!(
            "the plant has no service '{id}'; there is {}",
            near.join(", ")
        ),
    })
}

/// The counter of hours in the device that a service looks at.
pub fn counter(service: &Service) -> Option<&Id> {
    let mut of = service.every.iter().filter_map(|e| e.of.as_ref());
    of.find(|of| of.value.is_none()).map(|of| &of.tag)
}

/// Writes down that a service was done. Gives the number of the entry and the time.
pub fn enter(
    folder: &Path,
    plant: &Plant,
    id: &str,
    said: Said,
    now: Millis,
) -> Result<(usize, Millis), Trouble> {
    let service = find(plant, id)?;
    if said.by.trim().is_empty() {
        return wrong("it needs the name of who did it");
    }
    let clock = plant.clock.unwrap_or_default();
    let at = match said.at {
        None => now,
        Some(text) => {
            let local = parse(text).filter(|time| (DAY..LAST).contains(time));
            let local = local.ok_or_else(|| Trouble::no_time(text))?;
            // of a day alone its noon, unless that is still to come
            let day = local % DAY == 0 && !text.contains('T');
            match day {
                true if clock.local(now).0 == local / DAY => now,
                true => clock.moment(local + DAY / 2),
                false => clock.moment(local),
            }
        }
    };
    if at > now {
        return wrong("that is still to come; only what was done is written down");
    }
    let hours = match said.hours {
        None => String::new(),
        Some(_) if counter(service).is_none() => {
            return wrong(format!("no counter of hours belongs to {id}"));
        }
        Some(text) => match text.parse::<f64>() {
            Ok(hours) if (0.0..1e7).contains(&hours) => hours.to_string(),
            _ => return wrong(format!("'{text}' is no number of hours")),
        },
    };
    let (written, at_text) = (iso(now), iso(at));
    let fields = [&written, said.by, id, DONE, &at_text, &hours, "", said.note];
    let number = lines::add(folder, FILE, &fields).map_err(Trouble::Disk)?;
    Ok((number, at))
}

/// Takes an entry back. Gives the service it was about.
pub fn take_back(
    folder: &Path,
    number: &str,
    by: &str,
    note: &str,
    now: Millis,
) -> Result<String, Trouble> {
    if by.trim().is_empty() {
        return wrong("it needs the name of who takes it back");
    }
    let book = read(folder).map_err(Trouble::Disk)?;
    let same = |e: &&Entry| number.parse() == Ok(e.done.number);
    let Some(entry) = book.entries.iter().find(same) else {
        return wrong(format!("there is no entry {number}"));
    };
    if let Some((who, _)) = &entry.back {
        return wrong(format!("{who} has taken entry {number} back already"));
    }
    let (written, number) = (iso(now), entry.done.number.to_string());
    let fields = [&written, by, &entry.service, BACK, "", "", &number, note];
    lines::add(folder, FILE, &fields).map_err(Trouble::Disk)?;
    Ok(entry.service.clone())
}

/// What the counters of hours showed last, from the history of the last day.
pub fn counters(folder: &Path, plant: &Plant, now: Millis) -> io::Result<Counters> {
    let mut out = Counters::new();
    for id in counted(plant, |value| value.is_none()) {
        let Some(tag) = plant.tags.iter().find(|t| t.id().as_str() == id) else {
            continue;
        };
        let all = trend(folder, tag.id(), now - DAY, now, 1440)?;
        if let Some((time, value)) = all.iter().rev().find_map(|s| Some((s.time, s.last?))) {
            out.insert(id, (time, value));
        }
    }
    Ok(out)
}

fn counted(plant: &Plant, of: impl Fn(Option<usize>) -> bool) -> BTreeSet<String> {
    let all = plant.services.iter().flat_map(|s| &s.every);
    let all = all.filter_map(|e| e.of.as_ref());
    all.filter(|c| of(c.value))
        .map(|c| c.tag.to_string())
        .collect()
}

/// The closed days until a time, with nothing in them but what is counted.
fn closed(folder: &Path, plant: &Plant, to: Millis) -> io::Result<Vec<Figures>> {
    let wanted = counted(plant, |_| true);
    let mut days = days::read_some(folder, 0, to, |id| wanted.contains(id))?.days;
    for day in &mut days {
        day.alarms.clear();
        day.devices.clear();
    }
    Ok(days)
}

/// Every service of the plant and how it stands, what is due first.
pub fn all(
    folder: &Path,
    plant: &Plant,
    counters: &Counters,
    now: Millis,
) -> io::Result<Vec<(Service, Standing)>> {
    let days = closed(folder, plant, LAST)?;
    Ok(stand(plant, &read(folder)?, &days, counters, now))
}

fn stand(
    plant: &Plant,
    book: &Book,
    days: &[Figures],
    counters: &Counters,
    now: Millis,
) -> Vec<(Service, Standing)> {
    let clock = plant.clock.unwrap_or_default();
    let one = |service: &Service| {
        let done = book.done(service.id.as_str());
        let standing = standing(service, clock, days, counters, done, now);
        (service.clone(), standing)
    };
    let mut out: Vec<_> = plant.services.iter().map(one).collect();
    // those that are equal stay as they are in the plant
    out.sort_by(|(_, a), (_, b)| order(a, b));
    out
}

type Closed = (Vec<(PathBuf, u64)>, Arc<Vec<Figures>>);

/// The closed days of one plant, for somebody who asks often: they are read again when one more is
/// closed.
#[derive(Debug, Default)]
pub struct Shelf(Mutex<Option<Closed>>);

impl Shelf {
    pub fn days(&self, folder: &Path, plant: &Plant) -> io::Result<Arc<Vec<Figures>>> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let state = days::state(folder)?;
        if let Some((old, days)) = &*kept
            && *old == state
        {
            return Ok(days.clone());
        }
        let days = Arc::new(closed(folder, plant, LAST)?);
        *kept = Some((state, days.clone()));
        Ok(days)
    }
}

impl Runtime {
    /// Every service and how it stands now, what is due first, and what was written down. `told`
    /// is the plant that runs, in one of its languages.
    pub fn services(&self, told: &Plant) -> io::Result<(Vec<(Service, Standing)>, Book)> {
        let Some(folder) = self.data().filter(|_| !told.services.is_empty()) else {
            return Ok(Default::default());
        };
        let days = self.shelf().days(folder, told)?;
        let (_, readings) = self.store().snapshot();
        let wanted = counted(told, |value| value.is_none());
        let good = |(tag, reading): (&Tag, &Reading)| {
            let id = tag.id().to_string();
            let value = reading.good().filter(|_| wanted.contains(&id))?;
            Some((id, (reading.time, value)))
        };
        let counters = told.tags.iter().zip(&readings).filter_map(good).collect();
        let book = read(folder)?;
        Ok((stand(told, &book, &days, &counters, now()), book))
    }

    fn keeps(&self) -> Result<&PathBuf, Trouble> {
        let none = || Trouble::Question("this server keeps no history (--data)".to_string());
        self.data().ok_or_else(none)
    }

    /// Writes down that a service was done, tells everybody, and gives the number of the entry.
    pub fn served(&self, id: &str, said: Said) -> Result<usize, Trouble> {
        let (number, _) = enter(self.keeps()?, self.plant(), id, said, now())?;
        self.service_event(id, Change::Served, number, said.by);
        Ok(number)
    }

    /// Takes an entry back and tells everybody. Gives the service it was about.
    pub fn taken_back(&self, number: usize, by: &str, note: &str) -> Result<String, Trouble> {
        let id = take_back(self.keeps()?, &number.to_string(), by, note, now())?;
        self.service_event(&id, Change::TakenBack, number, by);
        Ok(id)
    }
}

/// What happened to a service in some time.
#[derive(Clone, Debug, PartialEq)]
pub struct Upkeep {
    pub service: Service,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// It became due, and was so still at the end or not.
    Due {
        open: bool,
    },
    Done(Done),
}

/// What became due and what was done between two times at which days begin, and how many were due
/// at the end.
pub fn between(
    folder: &Path,
    plant: &Plant,
    (from, to): (Millis, Millis),
    wanted: impl Fn(&str) -> bool,
) -> io::Result<(Vec<Upkeep>, usize)> {
    let all: Vec<&Service> = (plant.services.iter())
        .filter(|s| wanted(s.id.as_str()))
        .collect();
    if all.is_empty() {
        return Ok((Vec::new(), 0));
    }
    let clock = plant.clock.unwrap_or_default();
    let (days, book) = (closed(folder, plant, to)?, read(folder)?);
    let none = Counters::new();
    let (mut due, mut served, mut open) = (Vec::new(), Vec::new(), 0);
    for service in all {
        // at the end of a day, before the next one begins
        let is_due = |done: Option<&Done>, end: Millis| {
            let days = &days[..days.partition_point(|day| day.to <= end)];
            standing(service, clock, days, &none, done, end - 1).state == State::Due
        };
        let own = (book.entries.iter())
            .filter(|e| e.service == service.id.as_str() && e.back.is_none() && e.done.at < to);
        let mut own: Vec<&Done> = own.map(|e| &e.done).collect();
        own.sort_by_key(|d| (d.at, d.number));
        let (before, within) = own.split_at(own.partition_point(|d| d.at < from));
        let mut last = before.last().copied();
        // what was due before does not become so
        let mut was = is_due(last, from);
        for done in within {
            let end = clock.start(clock.local(done.at).0 + 1).min(to);
            if !was && is_due(last, end) {
                due.push((service, false));
            }
            served.push((service, *done));
            (last, was) = (Some(*done), false);
        }
        if is_due(last, to) {
            open += 1;
            if !was {
                due.push((service, true));
            }
        }
    }
    due.sort_by_key(|(_, open)| !open);
    served.sort_by_key(|(_, done)| (done.at, done.number));
    let due = due.into_iter().map(|(s, open)| (s, What::Due { open }));
    let served = served.into_iter().map(|(s, d)| (s, What::Done(d.clone())));
    let out = due.chain(served).map(|(service, what)| Upkeep {
        service: service.clone(),
        what,
    });
    Ok((out.collect(), open))
}

/// `1520 of 2000 h`, `due 2027-06-01`
fn told(used: &Used) -> String {
    if let Some(day) = used.day {
        return format!("due {}", day_text(day));
    }
    let every = &used.every;
    if used.known <= 0.0 {
        return format!("not known, of {} {}", every.amount, every.interval);
    }
    let least = if used.is_whole() { "" } else { "at least " };
    let jumps = match used.jumps {
        0 => "",
        _ => " (the counter began again)",
    };
    let (amount, interval) = (every.amount, every.interval);
    format!(
        "{least}{:.0} of {amount} {interval}{jumps}",
        used.used.floor()
    )
}

fn last(standing: &Standing, plant: &Plant) -> String {
    let day = |time| day_text(plant.clock.unwrap_or_default().local(time).0);
    match (&standing.done, standing.since) {
        (Some(done), _) => format!("{} {}", day(done.at), done.by),
        (None, Some(since)) => format!("never written down; counted since {}", day(since)),
        (None, None) => "never written down".to_string(),
    }
}

/// For a person, one row for each service.
pub fn table(plant: &Plant, all: &[(Service, Standing)]) -> Table {
    let row = |(service, standing): &(Service, Standing)| {
        let used: Vec<String> = standing.limits.iter().map(told).collect();
        vec![
            standing.state.word().to_string(),
            service.id.to_string(),
            service.text.clone(),
            used.join("; "),
            last(standing, plant),
        ]
    };
    Table {
        columns: names(&["state", "service", "what to do", "used", "last done"]),
        rows: all.iter().map(row).collect(),
    }
}

/// For a program, one row for each limit.
pub fn csv(plant: &Plant, all: &[(Service, Standing)]) -> Table {
    let clock = plant.clock.unwrap_or_default();
    let mut rows = Vec::new();
    for (service, standing) in all {
        for used in &standing.limits {
            let unit = match used.every.interval {
                i if i.is_time() => Interval::Days,
                i => i,
            };
            let done = standing.done.as_ref();
            rows.push(vec![
                service.id.to_string(),
                service.text.clone(),
                standing.state.word().to_string(),
                format!("{:.1}", used.used),
                format!("{:.0}", used.of),
                unit.to_string(),
                format!("{:.3}", used.part()),
                used.day.map_or(String::new(), day_text),
                format!("{:.3}", used.known),
                used.jumps.to_string(),
                (standing.since).map_or(String::new(), |time| local_text(clock, time)),
                done.map_or(String::new(), |d| d.number.to_string()),
                done.map_or(String::new(), |d| d.by.clone()),
            ]);
        }
    }
    let columns = [
        "service", "text", "state", "used", "of", "unit", "part", "due", "known", "jumps", "since",
        "entry", "by",
    ];
    Table {
        columns: names(&columns),
        rows,
    }
}

/// What was written down for a service, the newest first.
pub fn entries(plant: &Plant, book: &Book, service: &str) -> Table {
    let clock = plant.clock.unwrap_or_default();
    let mut own: Vec<&Entry> = book
        .entries
        .iter()
        .filter(|e| e.service == service)
        .collect();
    own.sort_by_key(|e| std::cmp::Reverse((e.done.at, e.done.number)));
    let row = |e: &&Entry| {
        vec![
            e.done.number.to_string(),
            local_text(clock, e.done.at),
            e.done.by.clone(),
            e.done.hours.map_or(String::new(), |h| h.to_string()),
            e.done.note.clone(),
            e.back
                .as_ref()
                .map_or(String::new(), |(by, _)| format!("taken back by {by}")),
        ]
    };
    Table {
        columns: names(&["entry", "done", "by", "hours", "note", ""]),
        rows: own.iter().map(row).collect(),
    }
}
