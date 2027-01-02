// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The plant as it was at a moment that is over, from the history, and how it went on.

use crate::Millis;
use crate::alarms::{Event, Status, Subject};
use crate::chain::{DAYS, files, open};
use crate::date::{self, day};
use crate::energy::{Trouble, moment};
use crate::figures::{SILENT, goes_on};
use crate::history::{self, restored};
use crate::record::{Record, Records, time_of};
use crate::store::{Quality, Reading};
use crate::{AlarmState, Engine};
use stationowl_core::lists::{Table, names};
use stationowl_core::model::calendar::Clock;
use stationowl_core::model::{Alarm, Id, Plant, Tag};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// What was known at a moment, in the order of the plant.
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    pub time: Millis,
    /// Whether somebody was looking. If not, no reading is good and no alarm is known. What was good
    /// before has the quality "none" then, its value and a time; what was never read has no time.
    pub seen: bool,
    /// When something was recorded for the last time before.
    pub last: Millis,
    pub readings: Vec<Reading>,
    /// As it was recorded. An alarm is not known while its value is not; a normal one has no time.
    pub alarms: Vec<Status>,
    /// Tags of the plant that were not recorded then, and recorded ones that it does not have.
    pub missing: usize,
    pub others: usize,
}

/// A file that is being read.
#[derive(Debug)]
struct Reel {
    period: String,
    records: Records<File>,
    /// The tags of the file, until the first record with a time.
    tags: Option<Vec<String>>,
}

/// What comes next.
#[derive(Debug)]
struct Next {
    period: String,
    time: Millis,
    tags: Option<Vec<String>>,
    record: Record,
}

/// Reads on from a moment. It sees only what was written when it came to the end of the files.
#[derive(Debug)]
pub struct Past {
    places: HashMap<String, usize>,
    alarms: HashMap<String, usize>,
    /// Position of the tag of each alarm.
    watched: Vec<Option<usize>>,
    engine: Engine,
    readings: Vec<Reading>,
    /// Which tag of the plant each one of the file is.
    order: Vec<Option<usize>>,
    time: Millis,
    /// When something was written for the last time, and into the file of which day.
    last: (Millis, String),
    files: VecDeque<(String, PathBuf)>,
    reel: Option<Reel>,
    next: Option<Next>,
    /// Values before this time are not unpacked.
    from: Millis,
}

impl Past {
    /// `None` when nothing was recorded until then.
    pub fn open(folder: &Path, plant: &Plant, time: Millis) -> io::Result<Option<Past>> {
        if !folder.exists() {
            return Ok(None);
        }
        let mut all: VecDeque<(String, PathBuf)> = files(folder, DAYS)?
            .into_iter()
            .map(|(period, _, path)| (period, path))
            .collect();
        // a file begins with everything that is known, so the one that holds the moment is enough
        let today = day(time);
        let mut first = None;
        for (i, (period, path)) in all.iter().enumerate().rev() {
            if *period <= today && history::first(path)?.is_some_and(|first| first <= time) {
                first = Some(i);
                break;
            }
        }
        let Some(first) = first else {
            return Ok(None);
        };
        all.drain(..first);
        // every value is written again after some minutes, so those before need no look; where
        // nobody was looking these minutes are others
        let mut from = time - SILENT;
        loop {
            let mut past = Past::new(plant, all.clone(), from);
            past.until(time)?;
            let whole = past.order.iter().flatten();
            let whole = whole.copied().all(|i| past.readings[i].time != 0);
            if whole || from == Millis::MIN {
                past.from = Millis::MIN;
                return Ok(Some(past));
            }
            let other = past.last.0 - SILENT;
            from = if other < from { other } else { Millis::MIN };
        }
    }

    fn new(plant: &Plant, files: VecDeque<(String, PathBuf)>, from: Millis) -> Past {
        let places = plant.tags.iter().zip(0..);
        let places: HashMap<String, usize> = places.map(|(t, i)| (t.id().to_string(), i)).collect();
        let alarms = plant.alarms.iter().zip(0..);
        let watched = plant.alarms.iter();
        Past {
            alarms: alarms.map(|(a, i)| (a.id.to_string(), i)).collect(),
            watched: watched
                .map(|a| places.get(a.tag.as_str()).copied())
                .collect(),
            engine: Engine::new(plant),
            readings: vec![Reading::default(); plant.tags.len()],
            places,
            order: Vec::new(),
            time: Millis::MIN,
            last: (Millis::MIN, String::new()),
            files,
            reel: None,
            next: None,
            from,
        }
    }

    /// Goes on until a time; one that is over already changes nothing.
    pub fn until(&mut self, time: Millis) -> io::Result<()> {
        self.time = self.time.max(time);
        loop {
            if self.next.is_none() {
                self.next = self.read()?;
            }
            match self.next.take() {
                Some(next) if next.time <= self.time => self.take(next),
                next => {
                    self.next = next;
                    return Ok(());
                }
            }
        }
    }

    /// When something is recorded next; `None` at the end.
    pub fn next(&self) -> Option<Millis> {
        self.next.as_ref().map(|next| next.time)
    }

    pub fn moment(&self) -> Moment {
        let seen = match &self.next {
            // what came next tells whether somebody went on looking
            Some(next) => {
                let last = (self.last.0, self.last.1.as_str());
                let on = goes_on(last, next.tags.is_some(), &next.period, next.time);
                on || self.time == self.last.0
            }
            None => self.time - self.last.0 <= SILENT,
        };
        let mut readings = self.readings.clone();
        for reading in &mut readings {
            match reading.quality {
                Quality::None => *reading = Reading::default(),
                Quality::Good if !seen => reading.quality = Quality::None,
                _ => {}
            }
        }
        let mut alarms = self.engine.status().to_vec();
        for (status, tag) in alarms.iter_mut().zip(&self.watched) {
            status.known = tag.is_some_and(|i| readings[i].good().is_some());
            // a file does not tell since when nothing is wrong
            if status.state == AlarmState::Normal {
                status.since = 0;
            }
        }
        let there = self.order.iter().flatten().count();
        Moment {
            time: self.time,
            seen,
            last: self.last.0,
            alarms,
            missing: self.readings.len() - there,
            others: self.order.len() - there,
            readings,
        }
    }

    /// The next record that has a time.
    fn read(&mut self) -> io::Result<Option<Next>> {
        loop {
            let Some(reel) = &mut self.reel else {
                let Some((period, path)) = self.files.pop_front() else {
                    return Ok(None);
                };
                self.reel = open(&path)?.map(|records| Reel {
                    period,
                    records,
                    tags: None,
                });
                continue;
            };
            let Some(content) = reel.records.content() else {
                self.reel = None;
                continue;
            };
            if let Some(time) = time_of(content).filter(|time| *time < self.from) {
                // the first one of a file says where its tags stand
                if let Some(tags) = reel.tags.take() {
                    self.begin(&tags);
                }
                let period = self.reel.as_ref().map(|reel| reel.period.clone());
                self.last = (time, period.unwrap_or_default());
                continue;
            }
            let Some(record) = Record::decode(content) else {
                self.reel = None;
                continue;
            };
            let time = match &record {
                Record::Tags(all) => {
                    reel.tags = Some(all.clone());
                    continue;
                }
                Record::Values(time, _) | Record::Alarms(time, _) => *time,
                Record::Event { time, .. } => *time,
                _ => continue,
            };
            return Ok(Some(Next {
                period: reel.period.clone(),
                time,
                tags: reel.tags.take(),
                record,
            }));
        }
    }

    /// A file says everything anew.
    fn begin(&mut self, tags: &[String]) {
        let places = tags.iter().map(|tag| self.places.get(tag).copied());
        self.order = places.collect();
        self.readings.fill(Reading::default());
    }

    fn take(&mut self, next: Next) {
        if let Some(tags) = &next.tags {
            self.begin(tags);
        }
        self.last = (next.time, next.period);
        match next.record {
            Record::Values(time, values) => {
                for (place, raw, quality) in values {
                    if let Some(Some(i)) = self.order.get(place as usize) {
                        self.readings[*i] = Reading { raw, time, quality };
                    }
                }
            }
            Record::Alarms(_, all) => {
                self.engine.forget();
                restored(&mut self.engine, &all);
            }
            Record::Event {
                time,
                subject,
                change,
                value,
                by,
            } => {
                if let Some(i) = self.alarms.get(&subject) {
                    self.engine.replay(&Event {
                        time,
                        subject: Subject::Alarm(*i),
                        change,
                        value,
                        by,
                    });
                }
            }
            _ => {}
        }
    }
}

impl Moment {
    /// Whether an alarm called for somebody or was shelved.
    pub fn stands(&self, alarm: usize) -> bool {
        let status = &self.alarms[alarm];
        status.state != AlarmState::Normal || status.shelved_until.is_some()
    }
}

/// The moment that somebody asks for.
pub fn find(folder: &Path, plant: &Plant, at: &str, now: Millis) -> Result<Past, Trouble> {
    let time = moment(plant, at)?;
    if time > now {
        return Err(Trouble::Question(format!("'{at}' is not over yet")));
    }
    if let Some(past) = Past::open(folder, plant, time).map_err(Trouble::Disk)? {
        return Ok(past);
    }
    let first = match folder.exists() {
        true => history::begin(folder).map_err(Trouble::Disk)?,
        false => None,
    };
    Err(Trouble::Question(match first {
        Some(first) => format!(
            "nothing is recorded of that time; the first record is of {}",
            shown(plant.clock.unwrap_or_default(), first)
        ),
        None => "nothing is recorded there".to_string(),
    }))
}

/// Which tags are meant by ids of units, equipment or tags, separated by commas; all without.
pub fn wanted(plant: &Plant, ids: Option<&str>) -> Result<Vec<bool>, Trouble> {
    let under = |id: &str, of: &str| {
        let rest = id.strip_prefix(of);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    let Some(ids) = ids else {
        return Ok(vec![true; plant.tags.len()]);
    };
    // a tag belongs to its equipment, whatever its own id is
    let is = |tag: &Tag, of: &str| under(tag.id().as_str(), of) || under(tag.owner().as_str(), of);
    let ids: Vec<&str> = ids.split(',').collect();
    if let Some(none) = ids.iter().find(|of| !plant.tags.iter().any(|t| is(t, of))) {
        let text = format!("'{none}' has no values; 'stationowl tags' lists them");
        return Err(Trouble::Question(text));
    }
    let any = |tag| ids.iter().any(|of| is(tag, of));
    Ok(plant.tags.iter().map(any).collect())
}

/// For a person or an agent: what stood, and the values unless only the alarms are wanted.
pub fn text(plant: &Plant, moment: &Moment, wanted: &[bool], only: bool, limit: usize) -> String {
    let mut out = head(moment, plant.clock.unwrap_or_default());
    let on = alarms(plant, moment, wanted);
    if on.rows.is_empty() {
        let none = match moment.seen {
            true => "no alarm was on",
            false => "no alarm was on before",
        };
        out.push_str(&format!("{none}\n"));
    } else {
        out.push_str(&format!("\n{}", on.to_text(limit)));
    }
    if !only {
        out.push_str(&format!(
            "\n{}",
            values(plant, moment, wanted).to_text(limit)
        ));
    }
    out
}

fn count(n: usize) -> String {
    format!("{n} value{}", if n == 1 { "" } else { "s" })
}

/// `2027-01-02 06:00:00`, as a clock at the plant shows it.
fn shown(clock: Clock, time: Millis) -> String {
    let text = date::iso(time + clock.ahead(time) * 60_000);
    text[..19].replace('T', " ")
}

fn head(moment: &Moment, clock: Clock) -> String {
    let mut out = format!("{} at the plant\n", shown(clock, moment.time));
    if !moment.seen {
        let last = shown(clock, moment.last);
        out.push_str(&format!(
            "nobody was looking: what follows is what was known before, at {last}\n"
        ));
    }
    if moment.missing > 0 {
        let tags = count(moment.missing);
        out.push_str(&format!(
            "the plant was another one: {tags} of today not recorded\n"
        ));
    }
    if moment.others > 0 {
        let tags = count(moment.others);
        out.push_str(&format!(
            "the plant was another one: {tags} recorded that it no longer has\n"
        ));
    }
    out
}

/// Of the wanted tags, one a row.
pub fn values(plant: &Plant, moment: &Moment, wanted: &[bool]) -> Table {
    let all = plant.tags.iter().zip(&moment.readings).zip(wanted);
    let rows = all
        .filter(|(_, wanted)| **wanted)
        .map(|((tag, reading), _)| {
            let unit = match tag {
                Tag::Measure(m) => m.unit.to_string(),
                Tag::State(_) => String::new(),
            };
            // of a device that does not answer nobody knows it
            let known =
                reading.good().is_some() || reading.quality == Quality::None && reading.time != 0;
            let value = match known {
                true => tag.show(reading.raw),
                false => String::new(),
            };
            let quality = match moment.seen {
                true => reading.quality.word(),
                false => "unseen",
            };
            vec![
                tag.id().to_string(),
                value,
                unit,
                quality.to_string(),
                tag.label().to_string(),
            ]
        });
    Table {
        columns: names(&["tag", "value", "unit", "quality", "label"]),
        rows: rows.collect(),
    }
}

/// The alarms that stood, of the wanted tags.
pub fn alarms(plant: &Plant, moment: &Moment, wanted: &[bool]) -> Table {
    let clock = plant.clock.unwrap_or_default();
    let tags = plant.tags.iter().zip(wanted);
    let tags: HashSet<&Id> = tags
        .filter(|(_, wanted)| **wanted)
        .map(|(t, _)| t.id())
        .collect();
    let all = (plant.alarms.iter().zip(&moment.alarms).enumerate())
        .filter(|(i, (alarm, _))| moment.stands(*i) && tags.contains(&alarm.tag));
    let row = |(_, (alarm, status)): (usize, (&Alarm, &Status))| {
        let shelved = status.shelved_until;
        vec![
            alarm.id.to_string(),
            status.state.word().to_string(),
            shown(clock, status.since),
            shelved.map_or(String::new(), |until| shown(clock, until)),
            alarm.priority.to_string(),
            alarm.text.clone(),
        ]
    };
    Table {
        columns: names(&[
            "alarm",
            "state",
            "since",
            "shelved_until",
            "priority",
            "text",
        ]),
        rows: all.map(row).collect(),
    }
}
