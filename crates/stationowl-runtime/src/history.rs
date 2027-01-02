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

pub use crate::chain::Checked;

use crate::alarms::{Engine, Event, Subject};
use crate::chain::{DAYS, Link, Open, files, last, open, records};
use crate::date::{DAY, day};
use crate::record::{Found, MAGIC, Record, alarm, find};
use crate::store::{Quality, Reading};
use crate::{AlarmState, Change, Millis};
use stationowl_core::model::{Id, Plant, Tag};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A value that does not change is written again after this time.
pub(crate) const LONGEST: Millis = 10 * 60_000;
/// How often the operating system is told to put everything on the disk.
const SYNC: Duration = Duration::from_secs(10);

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
    /// Nothing from here on is deleted yet.
    needed: Option<Millis>,
}

impl History {
    /// Creates the folder if needed. The first file is made with the first values.
    pub fn open(folder: &Path, plant: &Plant, keep: u32) -> io::Result<History> {
        std::fs::create_dir_all(folder)?;
        let mut out = History::new(folder, plant, keep);
        // a day can be long, so this is read before anybody waits for the first values
        out.ended = Some(last(folder, DAYS)?);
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
            needed: None,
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

    /// Nothing from this time on is deleted yet, however long days are kept.
    pub fn hold(&mut self, from: Option<Millis>) {
        self.needed = from;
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
        if self.file.as_ref().is_none_or(|open| open.period != today) {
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
                None => last(&self.folder, DAYS)?,
            };
            let file = Open::create(&self.folder, DAYS, time)?;
            self.ended = None;
            self.file = Some(file);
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
                Subject::Person(name) | Subject::Service(name) => name.clone(),
            },
            change: event.change,
            value: event.value,
            by: event.by.clone(),
        };
        events.iter().flat_map(|e| record(e).encode()).collect()
    }

    /// Deletes the days that are not kept. Only files with a name of ours are touched.
    fn clean(&self, time: Millis) -> io::Result<()> {
        let kept = time - DAY * (i64::from(self.keep) - 1);
        let oldest = day(self.needed.map_or(kept, |needed| needed.min(kept)));
        for (day, _, path) in files(&self.folder, DAYS)? {
            if day < oldest {
                std::fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

/// When something was recorded for the first time, as far as it is there.
pub fn begin(folder: &Path) -> io::Result<Option<Millis>> {
    for (.., path) in files(folder, DAYS)? {
        let time = first(&path)?;
        if time.is_some() {
            return Ok(time);
        }
    }
    Ok(None)
}

/// The time of the first record of a file that has one.
pub(crate) fn first(path: &Path) -> io::Result<Option<Millis>> {
    Ok(records(path)?.find_map(|record| match record {
        Record::Values(time, _) | Record::Alarms(time, _) => Some(time),
        Record::Event { time, .. } => Some(time),
        _ => None,
    }))
}

/// Whether the files of the values and events are those that were written.
pub fn check(folder: &Path) -> io::Result<Checked> {
    crate::chain::check(folder, DAYS)
}

/// Puts the alarms of an engine in the state in which the last run left them.
pub fn restore(folder: &Path, plant: &Plant, engine: &mut Engine) -> io::Result<()> {
    if !folder.exists() {
        return Ok(());
    }
    for (_, _, path) in files(folder, DAYS)?.into_iter().rev() {
        // a day can be a gigabyte, and values are most of it
        let alarms = |r: &Record| matches!(r, Record::Alarms(..) | Record::Event { .. });
        let records: Vec<Record> = records(&path)?.filter(alarms).collect();
        // a file without this record was cut at its very beginning; the one before knows more
        let Some(at) = records.iter().position(|r| matches!(r, Record::Alarms(..))) else {
            continue;
        };
        for record in &records[at..] {
            match record {
                Record::Alarms(_, alarms) => restored(engine, alarms),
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

/// Takes over the alarms with which a file begins.
pub(crate) fn restored(
    engine: &mut Engine,
    alarms: &[(String, AlarmState, Millis, Option<Millis>)],
) {
    for (id, state, since, shelved) in alarms {
        if let Ok(id) = Id::parse(id) {
            engine.restore(&id, *state, *since, *shelved);
        }
    }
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
    let all = files(folder, DAYS)?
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
