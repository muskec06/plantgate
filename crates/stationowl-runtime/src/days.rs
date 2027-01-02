// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The days that are over (D-126): what each was like, in `figures-2027-01.log`, kept without an
//! end. A day is closed once, from the history, by a thread of its own, so that no scan waits.
//! Only a whole record counts, so a program that is killed closes the same day again later.

use crate::Millis;
use crate::chain::{Checked, FIGURES, Link, Open, files, last, records};
use crate::date::DAY;
use crate::figures::{Names, SILENT, names, read_with};
use crate::history::begin;
pub use crate::record::Name;
use crate::record::{Day, MAGIC, Record};
use stationowl_core::model::Plant;
use stationowl_core::model::calendar::Clock;
use stationowl_figures::Figures;
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

/// So long after its end a day is closed: until then a value that stayed is written again.
const WAIT: Millis = SILENT + 60_000;
/// After an error, until it is tried again.
const AGAIN: Millis = 60_000;

/// What is written to. It goes to the thread that closes days, and comes back.
#[derive(Debug, Default)]
struct Book {
    folder: PathBuf,
    /// The end of the last day that is closed, or the beginning of the first one.
    closed: Option<Millis>,
    file: Option<Open>,
    /// The last file that was ended, if that is known.
    ended: Option<Link>,
    /// Those of the file, by their position, and what is written in it about names.
    tags: Vec<String>,
    names: Names,
}

impl Book {
    fn open(folder: &Path) -> io::Result<(Book, Names)> {
        let mut book = Book {
            folder: folder.to_path_buf(),
            ended: Some(last(folder, FIGURES)?),
            ..Book::default()
        };
        for (.., path) in files(folder, FIGURES)?.into_iter().rev() {
            let mut known = Names::new();
            read_file(
                &path,
                |_| false,
                |day, names| {
                    book.closed = Some(day.to);
                    known.append(names);
                },
            )?;
            if book.closed.is_some() {
                return Ok((book, known));
            }
        }
        Ok((book, Names::new()))
    }

    fn write(&mut self, time: Millis, day: &Figures, names: &Names) -> io::Result<()> {
        let result = self.append(time, day, names);
        if result.is_err() {
            self.file = None;
            self.ended = None;
        }
        result
    }

    fn append(&mut self, time: Millis, day: &Figures, names: &Names) -> io::Result<()> {
        let period = FIGURES.period(time);
        if let Some(open) = self.file.take_if(|open| open.period != period) {
            self.ended = Some(open.end());
        }
        let mut bytes = Vec::new();
        if self.file.is_none() {
            // after an error only the disk knows
            let (before, hash) = match self.ended.take() {
                Some(ended) => ended,
                None => last(&self.folder, FIGURES)?,
            };
            self.file = Some(Open::create(&self.folder, FIGURES, time)?);
            bytes.extend(MAGIC);
            bytes.extend(Record::Before(before, hash).encode());
            self.tags.clear();
            self.names.clear();
        }
        if self.names != *names {
            let changed = names
                .iter()
                .filter(|(id, name)| self.names.get(*id) != Some(name));
            let changed = changed.map(|(id, name)| (id.clone(), name.clone()));
            bytes.extend(Record::Names(changed.collect()).encode());
            self.names.clone_from(names);
        }
        if !self.tags.iter().eq(day.tags.keys()) {
            self.tags = day.tags.keys().cloned().collect();
            bytes.extend(Record::Tags(self.tags.clone()).encode());
        }
        bytes.extend(Record::Day(Box::new(pack(day))).encode());
        if let Some(open) = &mut self.file {
            open.write(&bytes)?;
            open.file.sync_data()?;
        }
        self.closed = Some(day.to);
        Ok(())
    }
}

/// Every tag is there, in the order of the file.
fn pack(day: &Figures) -> Day {
    Day {
        from: day.from,
        to: day.to,
        seen: day.seen,
        tags: day.tags.values().cloned().collect(),
        alarms: day.alarms.iter().map(|(id, a)| (id.clone(), *a)).collect(),
        devices: day.devices.iter().map(|(id, o)| (id.clone(), *o)).collect(),
    }
}

/// Closes days while a server runs.
#[derive(Debug)]
pub struct Days {
    clock: Clock,
    names: Arc<Names>,
    /// Here, or with the thread.
    book: Option<Book>,
    job: Option<JoinHandle<(Book, io::Result<()>)>>,
    stop: Arc<AtomicBool>,
    closed: Option<Millis>,
    /// Not before this time.
    next: Millis,
    failed: bool,
}

impl Days {
    /// Goes on after the last day that is closed, or begins with the oldest one that is recorded.
    pub fn open(folder: &Path, plant: &Plant) -> io::Result<Days> {
        let (book, known) = Book::open(folder)?;
        let mut out = Days {
            clock: Clock::default(),
            names: Arc::new(known),
            closed: book.closed,
            book: Some(book),
            job: None,
            stop: Arc::default(),
            next: 0,
            failed: false,
        };
        out.go_on(plant);
        Ok(out)
    }

    /// With a changed plant. What a tag was is not forgotten: it was there for some of the day.
    pub fn go_on(&mut self, plant: &Plant) {
        self.clock = plant.clock.unwrap_or_default();
        let mut all = (*self.names).clone();
        all.extend(names(plant));
        self.names = Arc::new(all);
    }

    /// From when on the history is still needed: the value with which a day begins stands in the
    /// file before it. After an error nothing is, or a full disk would never have room again.
    pub fn needs(&self) -> Option<Millis> {
        let closed = self.closed.filter(|_| !self.failed)?;
        Some(closed - DAY)
    }

    /// Whether a day is being closed right now.
    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// Closes what is over, in the background. Tells how it went when something was done.
    pub fn look(&mut self, time: Millis) -> Option<io::Result<()>> {
        if let Some(job) = self.job.take_if(|job| job.is_finished()) {
            let Ok((book, done)) = job.join() else {
                // nothing is closed any more by this process, and it is told once
                self.failed = true;
                return Some(Err(io::Error::other("a day could not be closed")));
            };
            self.closed = book.closed.or(self.closed);
            self.book = Some(book);
            self.failed = done.is_err();
            if self.failed {
                self.next = time + AGAIN;
            }
            return Some(done);
        }
        if self.job.is_some() || time < self.next {
            return None;
        }
        if self.closed.is_none() {
            // an empty folder has its first file in a moment
            self.next = time + 1000;
            let folder = &self.book.as_ref()?.folder;
            let begin = match begin(folder) {
                Ok(begin) => begin?,
                Err(e) => return Some(Err(e)),
            };
            self.closed = Some(self.clock.start(self.clock.local(begin).0));
            self.next = 0;
        }
        // after a clock that was far ahead
        let today = self.clock.start(self.clock.local(time).0);
        let from = self.closed?.min(today);
        let end = end(self.clock, from);
        if time < end + WAIT {
            self.closed = Some(from);
            return None;
        }
        let mut book = self.book.take()?;
        book.closed = Some(from);
        let (clock, names, stop) = (self.clock, self.names.clone(), self.stop.clone());
        let work = move || {
            let done = close(&mut book, clock, &names, time, &stop);
            (book, done)
        };
        match std::thread::Builder::new().spawn(work) {
            Ok(job) => {
                self.job = Some(job);
                None
            }
            Err(e) => {
                self.next = time + AGAIN;
                Some(Err(e))
            }
        }
    }
}

impl Drop for Days {
    /// Nobody writes to the folder any more afterwards.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(job) = self.job.take() {
            let _ = job.join();
        }
    }
}

/// When the day ends in which a time lies.
fn end(clock: Clock, time: Millis) -> Millis {
    clock.start(clock.local(time).0 + 1)
}

fn close(
    book: &mut Book,
    clock: Clock,
    names: &Names,
    time: Millis,
    stop: &AtomicBool,
) -> io::Result<()> {
    while let Some(from) = book.closed {
        let to = end(clock, from);
        if time < to + WAIT || stop.load(Ordering::Relaxed) {
            break;
        }
        for day in read_with(&book.folder, names, &[from, to], stop)? {
            book.write(time, &day, names)?;
        }
    }
    Ok(())
}

/// Gives each day of a file as it stands there, with the wanted tags and with what was said about
/// names since it was asked for them.
fn read_file(
    path: &Path,
    wanted: impl Fn(&str) -> bool,
    mut take: impl FnMut(Figures, &mut Names),
) -> io::Result<()> {
    let (mut tags, mut names) = (Vec::new(), Names::new());
    for record in records(path)? {
        match record {
            Record::Tags(all) => {
                let id = |id: String| wanted(&id).then_some(id);
                tags = all.into_iter().map(id).collect();
            }
            Record::Names(all) => names.extend(all),
            Record::Day(day) => {
                let both = tags.iter().zip(day.tags);
                let figures = Figures {
                    from: day.from,
                    to: day.to,
                    seen: day.seen,
                    tags: both
                        .filter_map(|(id, of)| Some((id.clone()?, of)))
                        .collect(),
                    alarms: day.alarms.into_iter().collect(),
                    devices: day.devices.into_iter().collect(),
                };
                take(figures, &mut names);
            }
            _ => {}
        }
    }
    Ok(())
}

/// Days that are closed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    /// In order. One is longer or shorter when the clock or its zone was changed.
    pub days: Vec<Figures>,
    /// Of tags and alarms by their id, as it was on the last of these days, or soon after it.
    pub names: BTreeMap<String, Name>,
}

/// Those that lie between two times with the middle of them. Also while a server writes.
pub fn read(folder: &Path, from: Millis, to: Millis) -> io::Result<Kept> {
    read_some(folder, from, to, |_| true)
}

/// Only with these tags; years of a large plant would fill the memory.
pub fn read_some(
    folder: &Path,
    from: Millis,
    to: Millis,
    wanted: impl Fn(&str) -> bool,
) -> io::Result<Kept> {
    let first = FIGURES.period(from.max(0));
    let mut out = Kept::default();
    let mut all: BTreeMap<Millis, Figures> = BTreeMap::new();
    for (period, _, path) in files(folder, FIGURES)? {
        // a day is written after its end, if need be much later
        if period < first {
            continue;
        }
        read_file(&path, &wanted, |day, names| {
            if (from..to).contains(&(day.from + (day.to - day.from) / 2)) {
                out.names.append(names);
                // what was closed once stays as it is, unless it was closed before its time by a
                // clock that was ahead: then nobody had seen it yet
                let old = all.entry(day.from).or_insert_with(|| day.clone());
                if old.seen < day.seen {
                    *old = day;
                }
            }
        })?;
    }
    out.days = all.into_values().collect();
    Ok(out)
}

/// The files and how long they are: as long as this is the same, no day was closed.
pub(crate) fn state(folder: &Path) -> io::Result<Vec<(PathBuf, u64)>> {
    let one = |(.., path): (_, _, PathBuf)| {
        let length = path.metadata()?.len();
        Ok((path, length))
    };
    files(folder, FIGURES)?.into_iter().map(one).collect()
}

/// The beginning of the first closed day and the end of the last one.
pub fn span(folder: &Path) -> io::Result<Option<(Millis, Millis)>> {
    let all = files(folder, FIGURES)?;
    let mut out: Option<(Millis, Millis)> = None;
    let mut look = |path: &Path| {
        let mut any = false;
        read_file(
            path,
            |_| false,
            |day, _| {
                any = true;
                let (from, to) = out.unwrap_or((day.from, day.to));
                out = Some((from.min(day.from), to.max(day.to)));
            },
        )?;
        io::Result::Ok(any)
    };
    for (.., path) in &all {
        if look(path)? {
            break;
        }
    }
    for (.., path) in all.iter().rev() {
        if look(path)? {
            break;
        }
    }
    Ok(out)
}

/// Whether the files are those that were written; see [`crate::history::check`].
pub fn check(folder: &Path) -> io::Result<Checked> {
    crate::chain::check(folder, FIGURES)
}
