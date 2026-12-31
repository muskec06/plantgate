// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Values and alarm events on disk (D-038): append-only files, one or more for each day in UTC,
//! `2026-12-28.log`, `2026-12-28.2.log`. A file that was started is only ever continued by the
//! process that started it, so nothing behind a damaged place is overwritten. Every file starts
//! with all tags, all values and all alarms that are not normal, so it can be read alone.

#![expect(
    clippy::disallowed_methods,
    reason = "the disk is told to write every few seconds"
)]

use crate::alarms::{Engine, Event, Subject};
use crate::date::{DAY, day};
use crate::record::{Found, MAGIC, Record, Records, alarm, find};
use crate::store::{Quality, Reading};
use crate::{Change, Millis};
use stationowl_core::model::{Id, Plant, Tag};
use stationowl_revisions::Hasher;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A value that does not change is written again after this time.
const LONGEST: Millis = 10 * 60_000;
/// How often the operating system is told to put everything on the disk.
const SYNC: Duration = Duration::from_secs(10);

/// A file by its name and hash.
type Link = (String, String);

/// The file that is written to.
#[derive(Debug)]
struct Open {
    day: String,
    name: String,
    file: File,
    /// Of everything that is in it.
    hasher: Hasher,
}

impl Open {
    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.file.write_all(bytes)?;
        self.hasher.add(bytes);
        Ok(())
    }

    fn end(self) -> Link {
        (self.name, self.hasher.finish())
    }
}

/// Writes the history of a plant.
#[derive(Debug)]
pub struct History {
    folder: PathBuf,
    /// Days to keep, today included.
    keep: u32,
    tags: Vec<String>,
    /// Smallest change worth writing.
    steps: Vec<f64>,
    alarms: Vec<String>,
    /// What was written last: time and reading.
    last: Vec<Option<(Millis, Reading)>>,
    file: Option<Open>,
    /// The last file that was ended, if that is known.
    ended: Option<Link>,
    synced: Instant,
}

impl History {
    /// Creates the folder if needed. The first file is made with the first values.
    pub fn open(folder: &Path, plant: &Plant, keep: u32) -> io::Result<History> {
        std::fs::create_dir_all(folder)?;
        let mut out = History::new(folder, plant, keep);
        // a day can be long, so this is read before anybody waits for the first values
        out.ended = Some(last(folder)?);
        Ok(out)
    }

    fn new(folder: &Path, plant: &Plant, keep: u32) -> History {
        let step = |tag: &Tag| match tag {
            Tag::Measure(m) => 0.1f64.powi(m.digits() as i32),
            Tag::State(_) => 1.0,
        };
        History {
            folder: folder.to_path_buf(),
            keep: keep.max(1),
            tags: plant.tags.iter().map(|t| t.id().to_string()).collect(),
            steps: plant.tags.iter().map(step).collect(),
            alarms: plant.alarms.iter().map(|a| a.id.to_string()).collect(),
            last: vec![None; plant.tags.len()],
            file: None,
            ended: None,
            synced: Instant::now(),
        }
    }

    /// Ends the file and goes on with a changed plant in a new one.
    #[cfg_attr(
        target_family = "wasm",
        expect(dead_code, reason = "no collector there")
    )]
    pub(crate) fn go_on(mut self, plant: &Plant) -> History {
        let mut next = History::new(&self.folder, plant, self.keep);
        next.ended = self.file.take().map(Open::end).or(self.ended);
        next
    }

    /// Writes what is worth it from one scan: the values that changed, and all events. After an
    /// error the next call starts a new file.
    pub fn append(
        &mut self,
        time: Millis,
        readings: &[Reading],
        engine: &Engine,
        events: &[Event],
    ) -> io::Result<()> {
        let result = self.write(time, readings, engine, events);
        if result.is_err() {
            self.file = None;
        }
        result
    }

    fn write(
        &mut self,
        time: Millis,
        readings: &[Reading],
        engine: &Engine,
        events: &[Event],
    ) -> io::Result<()> {
        let today = day(time);
        let mut bytes = Vec::new();
        let mut events = events;
        if self.file.as_ref().is_none_or(|open| open.day != today) {
            // the state of the alarms already contains these events, so they belong to the file
            // before, or, without one, to the new file as a record only
            let late = self.encode(events);
            if let Some(open) = &mut self.file {
                open.write(&late)?;
                open.file.sync_data()?;
                events = &[];
            }
            if let Some(open) = self.file.take() {
                self.ended = Some(open.end());
            }
            // after an error only the disk knows
            let (before, hash) = match self.ended.clone() {
                Some(ended) => ended,
                None => last(&self.folder)?,
            };
            let (name, file) = create(&self.folder, &today)?;
            self.ended = None;
            self.file = Some(Open {
                day: today,
                name,
                file,
                hasher: Hasher::default(),
            });
            self.last.fill(None);
            bytes.extend(MAGIC);
            bytes.extend(Record::Before(before, hash).encode());
            bytes.extend(Record::Tags(self.tags.clone()).encode());
            let status = self.alarms.iter().zip(engine.status());
            let alarms = status
                .filter_map(|(id, status)| alarm(id, status))
                .collect();
            bytes.extend(Record::Alarms(time, alarms).encode());
            self.clean(time)?;
        }
        let mut values = Vec::new();
        for (i, reading) in readings.iter().enumerate().take(self.last.len()) {
            let worth = match self.last[i] {
                None => true,
                Some((then, old)) => {
                    let age = time - then;
                    old.quality != reading.quality
                        // a little less than the step: 0.3 - 0.2 is not quite 0.1
                        || (old.raw - reading.raw).abs() >= self.steps[i] * 0.999
                        || !(0..LONGEST).contains(&age)
                }
            };
            if worth {
                self.last[i] = Some((time, *reading));
                values.push((i as u32, reading.raw, reading.quality));
            }
        }
        if !values.is_empty() {
            bytes.extend(Record::Values(time, values).encode());
        }
        bytes.extend(self.encode(events));
        if let Some(open) = &mut self.file {
            open.write(&bytes)?;
            if self.synced.elapsed() >= SYNC {
                open.file.sync_data()?;
                self.synced = Instant::now();
            }
        }
        Ok(())
    }

    fn encode(&self, events: &[Event]) -> Vec<u8> {
        let record = |event: &Event| Record::Event {
            time: event.time,
            subject: match &event.subject {
                Subject::Alarm(i) => self.alarms.get(*i).cloned().unwrap_or_default(),
                Subject::Station(device, station) => crate::alarms::place(device, *station),
                Subject::Person(name) => name.clone(),
            },
            change: event.change,
            value: event.value,
            by: event.by.clone(),
        };
        events.iter().flat_map(|e| record(e).encode()).collect()
    }

    /// Deletes the days that are not kept. Only files with a name of ours are touched.
    fn clean(&self, time: Millis) -> io::Result<()> {
        let oldest = day(time - DAY * (i64::from(self.keep) - 1));
        for (day, _, path) in files(&self.folder)? {
            if day < oldest {
                std::fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

/// A new file for a day; its number is one more than the last one in use.
fn create(folder: &Path, day: &str) -> io::Result<(String, File)> {
    let used = files(folder)?.into_iter().filter(|(d, ..)| d == day);
    let mut part = used.map(|(_, part, _)| part).max().unwrap_or(0) + 1;
    loop {
        let name = match part {
            1 => format!("{day}.log"),
            _ => format!("{day}.{part}.log"),
        };
        // never an existing file, whoever made it
        match OpenOptions::new()
            .append(true)
            .create_new(true)
            .open(folder.join(&name))
        {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => part += 1,
            other => return other.map(|file| (name, file)),
        }
    }
}

/// The history files of a folder by day and part.
fn files(folder: &Path) -> io::Result<Vec<(String, u32, PathBuf)>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(stem) = name.to_str().and_then(|n| n.strip_suffix(".log")) else {
            continue;
        };
        let (day, part) = match stem.split_once('.') {
            Some((day, part)) => (day, part.parse().unwrap_or(0)),
            None => (stem, 1),
        };
        let digits = day.bytes().enumerate();
        let is_day = day.len() == 10
            && digits.fold(true, |ok, (i, b)| {
                ok && if i == 4 || i == 7 {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            });
        if is_day && part > 0 {
            out.push((day.to_string(), part, entry.path()));
        }
    }
    out.sort();
    Ok(out)
}

fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// What a file says about the one before it. `None` for one that is older than this or was cut
/// at its very beginning.
fn link(path: &Path) -> io::Result<Option<Link>> {
    Ok(match records(path)?.next() {
        Some(Record::Before(name, hash)) => Some((name, hash)),
        _ => None,
    })
}

fn hash(path: &Path) -> io::Result<String> {
    let mut hasher = Hasher::default();
    let mut file = File::open(path)?;
    let mut chunk = vec![0; 1 << 16];
    loop {
        match file.read(&mut chunk)? {
            0 => return Ok(hasher.finish()),
            n => hasher.add(&chunk[..n]),
        }
    }
}

/// All files with what they say about the one before, by day and part.
fn links(folder: &Path) -> io::Result<Vec<(PathBuf, Option<Link>)>> {
    let one = |(_, _, path): (String, u32, PathBuf)| Ok((path.clone(), link(&path)?));
    files(folder)?.into_iter().map(one).collect()
}

/// The file that was written last. That is not always the one with the last name: a clock may
/// have been set back.
fn last(folder: &Path) -> io::Result<Link> {
    let all = links(folder)?;
    let followed: BTreeSet<&str> = (all.iter())
        .filter_map(|(_, link)| Some(link.as_ref()?.0.as_str()))
        .collect();
    let mut open = all
        .iter()
        .filter(|(path, _)| !followed.contains(name(path).as_str()));
    // one that was cut at its beginning, by a full disk for example, is no link of the chain
    let whole = open.clone().rfind(|(_, link)| link.is_some());
    match whole.or(open.next_back()).or(all.last()) {
        Some((path, _)) => Ok((name(path), hash(path)?)),
        None => Ok(Link::default()),
    }
}

/// What a check of the history has found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Checked {
    pub files: usize,
    /// Files from before there was a chain; nothing vouches for them.
    pub old: usize,
    /// What is wrong, one line each.
    pub faults: Vec<String>,
    /// The file that nothing vouches for yet, because none came after it, and its hash now.
    pub last: Option<(String, String)>,
}

/// Whether the files are those that were written. Each one holds the hash of the one before, so
/// a change shows, unless somebody writes all that came after it anew: only a hash that is kept
/// elsewhere shows that.
pub fn check(folder: &Path) -> io::Result<Checked> {
    let all = links(folder)?;
    let names: BTreeMap<String, &Path> = all.iter().map(|(p, _)| (name(p), &**p)).collect();
    let day = |name: &str| name.get(..10).map(str::to_string);
    let oldest = names.keys().next().and_then(|name| day(name));
    let mut out = Checked {
        files: all.len(),
        ..Checked::default()
    };
    let mut followed = BTreeSet::new();
    for (path, link) in &all {
        let Some((before, expected)) = link else {
            continue;
        };
        let file = name(path);
        if !before.is_empty() && !followed.insert(before.clone()) {
            out.faults.push(format!("{before} has two files after it"));
        }
        match names.get(before) {
            Some(path) if hash(path)? != *expected => {
                out.faults
                    .push(format!("{before} was changed after {file} was begun"));
            }
            // the days that are not kept are deleted whole, from the oldest on
            None if day(before) >= oldest && !before.is_empty() => {
                out.faults
                    .push(format!("{before}, the one before {file}, is missing"));
            }
            _ => {}
        }
    }
    let mut open: Vec<_> = all
        .iter()
        .filter(|(path, _)| !followed.contains(&name(path)))
        .collect();
    out.old = open.iter().filter(|(_, link)| link.is_none()).count();
    open.retain(|(_, link)| link.is_some());
    if let Some((path, _)) = open.pop() {
        out.last = Some((name(path), hash(path)?));
    }
    for (path, _) in open {
        let file = name(path);
        out.faults
            .push(format!("what came after {file} is missing"));
    }
    Ok(out)
}

/// Opens a file; `None` when it cannot be read as history.
fn open(path: &Path) -> io::Result<Option<Records<File>>> {
    match Records::new(File::open(path)?) {
        Ok(records) => Ok(Some(records)),
        // cut before anything was in it, or not ours
        Err(e) if matches!(e.kind(), ErrorKind::UnexpectedEof | ErrorKind::InvalidData) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The records of a file one by one.
fn records(path: &Path) -> io::Result<impl Iterator<Item = Record> + use<>> {
    Ok(open(path)?.into_iter().flatten())
}

/// Puts the alarms of an engine in the state in which the last run left them.
pub fn restore(folder: &Path, plant: &Plant, engine: &mut Engine) -> io::Result<()> {
    if !folder.exists() {
        return Ok(());
    }
    for (_, _, path) in files(folder)?.into_iter().rev() {
        let records: Vec<Record> = records(&path)?.collect();
        // a file without this record was cut at its very beginning; the one before knows more
        let Some(at) = records.iter().position(|r| matches!(r, Record::Alarms(..))) else {
            continue;
        };
        for record in &records[at..] {
            match record {
                Record::Alarms(_, alarms) => {
                    for (id, state, since, shelved) in alarms {
                        if let Ok(id) = Id::parse(id) {
                            engine.restore(&id, *state, *since, *shelved);
                        }
                    }
                }
                Record::Event {
                    time,
                    subject,
                    change,
                    value,
                    by,
                } => {
                    let same = |a: &stationowl_core::model::Alarm| a.id.as_str() == subject;
                    // an alarm that the plant no longer has is left out
                    if let Some(i) = plant.alarms.iter().position(same) {
                        let subject = Subject::Alarm(i);
                        let (value, by) = (*value, by.clone());
                        engine.replay(&Event {
                            time: *time,
                            subject,
                            change: *change,
                            value,
                            by,
                        });
                    }
                }
                _ => {}
            }
        }
        return Ok(());
    }
    Ok(())
}

/// A tag in a slot of time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// Of the last value in it.
    pub time: Millis,
    /// Lowest and highest good value; `None` when there was none.
    pub range: Option<(f64, f64)>,
    /// The value at the end of the slot, if it was good.
    pub last: Option<f64>,
}

/// The files that can hold something between two times.
fn between(folder: &Path, from: Millis, to: Millis) -> io::Result<Vec<PathBuf>> {
    let (first, last) = (day(from), day(to));
    let all = files(folder)?
        .into_iter()
        .filter(|(d, ..)| *d >= first && *d <= last);
    Ok(all.map(|(.., path)| path).collect())
}

/// A tag from one time to another in at most `slots` parts of equal length. Parts in which
/// nothing was written are left out: the value stayed as it was. The first one tells the value
/// at `from`.
pub fn trend(
    folder: &Path,
    tag: &Id,
    from: Millis,
    to: Millis,
    slots: usize,
) -> io::Result<Vec<Slot>> {
    let mut points: Vec<(Millis, Option<f64>)> = Vec::new();
    let mut before: Option<(Millis, Option<f64>)> = None;
    for path in between(folder, from, to)? {
        let Some(mut records) = open(&path)? else {
            continue;
        };
        let mut number = None;
        while let Some(content) = records.content() {
            match find(content, number) {
                Found::Tags(tags) => {
                    let place = tags.iter().position(|t| t == tag.as_str());
                    number = place.map(|n| n as u32);
                }
                Found::Value(time, Some((raw, quality))) if time <= to => {
                    let point = (time, (quality == Quality::Good).then_some(raw));
                    if time >= from {
                        points.push(point);
                    } else if before.is_none_or(|(then, _)| then <= time) {
                        before = Some(point);
                    }
                }
                _ => {}
            }
        }
    }
    // the clock may have been set back in between
    points.sort_by_key(|p| p.0);
    if let Some((_, value)) = before {
        points.insert(0, (from, value));
    }
    let slots = slots.max(1) as i128;
    let length = i128::from((to - from).max(0)) + 1;
    let slot = |time: Millis| i128::from(time - from) * slots / length;
    let mut out: Vec<Slot> = Vec::new();
    for (time, value) in points {
        let single = value.map(|v| (v, v));
        match out.last_mut() {
            Some(last) if slot(last.time) == slot(time) => {
                last.range = match (last.range, value) {
                    (Some((low, high)), Some(v)) => Some((low.min(v), high.max(v))),
                    (old, None) => old,
                    (None, _) => single,
                };
                last.time = time;
                last.last = value;
            }
            _ => out.push(Slot {
                time,
                range: single,
                last: value,
            }),
        }
    }
    Ok(out)
}

/// An event as it was written, so that it can be read without the plant.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub time: Millis,
    /// The id of an alarm, or `device/station`.
    pub subject: String,
    pub change: Change,
    pub value: Option<f64>,
    pub by: Option<String>,
}

/// The events between two times that are wanted, the newest `most` of them, oldest first.
pub fn journal(
    folder: &Path,
    from: Millis,
    to: Millis,
    most: usize,
    wanted: impl Fn(&Entry) -> bool,
) -> io::Result<Vec<Entry>> {
    let mut out = Vec::new();
    for path in between(folder, from, to)? {
        out.extend(records(&path)?.filter_map(|record| match record {
            Record::Event {
                time,
                subject,
                change,
                value,
                by,
            } if (from..=to).contains(&time) => Some(Entry {
                time,
                subject,
                change,
                value,
                by,
            }),
            _ => None,
        }));
    }
    out.retain(&wanted);
    out.sort_by_key(|e| e.time);
    Ok(out.split_off(out.len().saturating_sub(most)))
}
