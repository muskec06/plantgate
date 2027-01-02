// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Amounts of energy on disk, in quarters of an hour and without an end: one file for each month
//! in UTC, `energy-2026-12.log`, chained by hashes like the history. Beside them `energy.state`
//! has what is not in them yet: the quarter that is not over and where every meter stood.
//!
//! Nothing is counted twice, whenever the program is stopped: amounts go into the state first,
//! with a number, and into the file afterwards. Who starts looks whether that number is in the
//! files and writes it if not. A state that is older than the files is not believed.

use crate::chain::{Link, MONTHS, Open, files, last, records};
use crate::date::{DAY, parse};
use crate::record::{Batch, MAGIC, Record};
use crate::store::Reading;
use crate::{LAST, Millis};
use stationowl_core::model::calendar::{date, day_number};
use stationowl_core::model::{Plant, Tag};
use stationowl_energy::report::{By, Kind, Query, Report, Window};
use stationowl_energy::tree::{Tree, tree};
use stationowl_energy::{Amount, Limits, Meter, Origin, Saved, slot, sources};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub use crate::chain::Checked;

const STATE: &str = "energy.state";
/// How often the state is written. What a power did since then is lost in a crash, and told as not
/// seen; a counter tells it afterwards.
const SAVE: Millis = 60_000;
/// Who asks gets amounts that are at most this old.
const FRESH: Millis = 1_000;
/// Longer between two looks, and the computer slept.
const LONGEST: Millis = 60_000;

struct Entry {
    /// In `Plant::tags`.
    place: usize,
    tag: String,
    /// Device, address and type: another place may be another device, which counts from elsewhere.
    how: String,
    factor: f64,
    meter: Meter,
}

/// Counts and writes the energy of a plant.
pub struct Ledger {
    folder: PathBuf,
    speed: u32,
    entries: Vec<Entry>,
    /// The number of the last amounts that were written, or are owed.
    number: u64,
    /// In the state, and maybe not yet in a file.
    owed: Option<Batch>,
    /// Over, but not written anywhere.
    closed: BTreeMap<Millis, Vec<(u32, Amount)>>,
    /// The slot of the last look, and when the state was written.
    slot: Millis,
    saved: Millis,
    file: Option<Open>,
    /// The last file that was ended, if that is known.
    ended: Option<Link>,
}

/// What `energy.state` says.
struct State {
    time: Millis,
    number: u64,
    meters: Vec<(String, String, Saved)>,
    owed: Option<Batch>,
}

fn state(folder: &Path) -> io::Result<Option<State>> {
    let path = folder.join(STATE);
    if !path.exists() {
        return Ok(None);
    }
    let mut records = records(&path)?;
    let Some(Record::Meters(time, number, meters)) = records.next() else {
        return Ok(None);
    };
    let owed = match records.next() {
        Some(Record::Amounts(n, batch)) if n == number => Some(batch),
        _ => None,
    };
    Ok(Some(State {
        time,
        number,
        meters,
        owed,
    }))
}

fn entries(plant: &Plant, speed: u32) -> Vec<Entry> {
    let places: BTreeMap<_, _> = plant.tags.iter().map(Tag::id).zip(0..).collect();
    let all = sources(plant).into_iter().filter_map(|mut source| {
        let speed = f64::from(speed);
        source.limits.most = source.limits.most.map(|most| most * speed);
        let read = plant.sources.iter().find(|s| s.tag == source.tag)?;
        Some(Entry {
            place: *places.get(&source.tag)?,
            tag: source.tag.to_string(),
            how: format!("{} {}", read.place(), read.meaning()),
            factor: match source.origin {
                Origin::Counter => source.factor,
                Origin::Power => source.factor * speed,
            },
            meter: source.meter(LONGEST),
        })
    });
    all.collect()
}

impl Ledger {
    /// Goes on where the last run ended.
    pub fn open(folder: &Path, plant: &Plant, speed: u32, time: Millis) -> io::Result<Ledger> {
        let mut number = 0;
        for (_, _, path) in files(folder, MONTHS)? {
            for record in records(&path)? {
                if let Record::Amounts(n, _) = record {
                    number = number.max(n);
                }
            }
        }
        let mut before = Ledger {
            folder: folder.to_path_buf(),
            speed,
            entries: Vec::new(),
            number,
            owed: None,
            closed: BTreeMap::new(),
            slot: slot(time),
            // with the first look, so that a counter is known from the beginning
            saved: time - SAVE,
            file: None,
            ended: Some(last(folder, MONTHS)?),
        };
        // an older one comes from a copy, or a disk that lost it: what it knows may be counted
        if let Some(state) = state(folder)?.filter(|s| s.number >= number) {
            before.owed = state.owed.filter(|_| state.number > number);
            before.number = state.number;
            let limits = Limits {
                most: None,
                step: 0.0,
            };
            let entry = |(tag, how, saved): (String, String, Saved)| Entry {
                place: usize::MAX,
                tag,
                how,
                factor: 1.0,
                // nothing is read with it, and a counter keeps all it was told
                meter: Meter::counter(limits, LONGEST).go_on(&saved),
            };
            before.entries = (state.meters.into_iter()).map(entry).collect();
        }
        let (next, done) = before.go_on(plant, time);
        done.map(|()| next)
    }

    /// Ends the file and goes on with a changed plant in a new one. A tag that is read from the
    /// same place goes on.
    pub fn go_on(mut self, plant: &Plant, time: Millis) -> (Ledger, io::Result<()>) {
        let known: BTreeMap<_, _> = (self.entries.iter())
            .map(|e| ((e.tag.clone(), e.how.clone()), e.meter.save()))
            .collect();
        self.close(Millis::MAX);
        let done = match self.entries.is_empty() {
            true => Ok(()),
            false => self.save(time),
        };
        let mut entries = entries(plant, self.speed);
        for entry in &mut entries {
            if let Some(saved) = known.get(&(entry.tag.clone(), entry.how.clone())) {
                let saved = Saved {
                    slots: Vec::new(),
                    ..saved.clone()
                };
                entry.meter = entry.meter.clone().go_on(&saved);
            }
        }
        let next = Ledger {
            entries,
            owed: None,
            closed: BTreeMap::new(),
            ended: self.file.take().map(Open::end).or(self.ended),
            ..self
        };
        (next, done)
    }

    /// Takes in what is known now. Tells how the writing went, when something was written.
    pub fn look(&mut self, time: Millis, readings: &[Reading]) -> Option<io::Result<()>> {
        if self.entries.is_empty() {
            return None;
        }
        for entry in &mut self.entries {
            let reading = readings.get(entry.place).copied().unwrap_or_default();
            let value = reading.good().map(|v| v * entry.factor);
            entry.meter.read(time, value);
        }
        let over = slot(time) != self.slot;
        if over {
            self.slot = slot(time);
            self.close(time);
        }
        (over || !(0..SAVE).contains(&(time - self.saved))).then(|| self.save(time))
    }

    /// Writes the state for somebody who asks, unless that was done just now.
    pub fn refresh(&mut self, time: Millis) -> Option<io::Result<()>> {
        let fresh = (0..FRESH).contains(&(time - self.saved));
        (!fresh).then(|| self.save(time))
    }

    fn close(&mut self, time: Millis) {
        for (i, entry) in self.entries.iter_mut().enumerate() {
            for (slot, amount) in entry.meter.take(time) {
                let all = self.closed.entry(slot).or_default();
                all.push((i as u32, amount));
            }
        }
    }

    /// Writes what is over and where every meter stands.
    pub fn save(&mut self, time: Millis) -> io::Result<()> {
        // after an error as well, or a full disk would be tried all the time
        self.saved = time;
        if self.entries.is_empty() {
            return Ok(());
        }
        self.pay(time)?;
        if !self.closed.is_empty() {
            let batch: Batch = (self.closed.iter()).map(|(t, a)| (*t, a.clone())).collect();
            self.write_state(time, self.number + 1, Some(&batch))?;
            self.number += 1;
            self.owed = Some(batch);
            self.closed.clear();
            self.pay(time)
        } else {
            self.write_state(time, self.number, None)
        }
    }

    fn write_state(&self, time: Millis, number: u64, owed: Option<&Batch>) -> io::Result<()> {
        let meters = self.entries.iter();
        let meters = meters.map(|e| (e.tag.clone(), e.how.clone(), e.meter.save()));
        let mut bytes = MAGIC.to_vec();
        bytes.extend(Record::Meters(time, number, meters.collect()).encode());
        if let Some(batch) = owed {
            bytes.extend(Record::Amounts(number, batch.clone()).encode());
        }
        // complete or not at all
        let draft = self.folder.join("energy.new");
        let mut file = File::create(&draft)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        std::fs::rename(draft, self.folder.join(STATE))
    }

    /// Writes what is owed. After an error the same goes into a new file, with the same number.
    fn pay(&mut self, time: Millis) -> io::Result<()> {
        let Some(batch) = self.owed.take() else {
            return Ok(());
        };
        let result = self.append(time, &batch);
        if result.is_err() {
            self.file = None;
            self.ended = None;
            self.owed = Some(batch);
        }
        result
    }

    fn append(&mut self, time: Millis, batch: &Batch) -> io::Result<()> {
        let period = MONTHS.period(time);
        if let Some(open) = self.file.take_if(|open| open.period != period) {
            self.ended = Some(open.end());
        }
        let open = match &mut self.file {
            Some(open) => open,
            None => {
                // after an error only the disk knows
                let (before, hash) = match self.ended.take() {
                    Some(ended) => ended,
                    None => last(&self.folder, MONTHS)?,
                };
                let open = self.file.insert(Open::create(&self.folder, MONTHS, time)?);
                let tags = self.entries.iter().map(|e| e.tag.clone()).collect();
                let mut bytes = MAGIC.to_vec();
                bytes.extend(Record::Before(before, hash).encode());
                bytes.extend(Record::Tags(tags).encode());
                open.write(&bytes)?;
                open
            }
        };
        open.write(&Record::Amounts(self.number, batch.clone()).encode())?;
        open.file.sync_data()
    }
}

/// What was kept of each tag.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    /// When it was written for the last time; 0 when nothing ever was.
    pub until: Millis,
    /// Slots in their order, without those in which nothing was known.
    pub tags: BTreeMap<String, Vec<(Millis, Amount)>>,
}

/// The slots that begin at `from` or later and before `to`, the one that is not over included.
/// Also while a server writes.
pub fn read(folder: &Path, from: Millis, to: Millis) -> io::Result<Kept> {
    // a slot is written when it is over, so the last one of a month stands in the next file
    let (first, latest) = (MONTHS.period(from), MONTHS.period(to.min(LAST) + DAY));
    let mut out = Kept::default();
    let all = &mut out.tags;
    let mut add = |tags: &[String], batch: Batch| {
        for (time, amounts) in batch {
            if !(from..to).contains(&time) {
                continue;
            }
            for (tag, amount) in amounts {
                let Some(tag) = tags.get(tag as usize) else {
                    continue;
                };
                if !all.contains_key(tag) {
                    all.insert(tag.clone(), Vec::new());
                }
                if let Some(slots) = all.get_mut(tag) {
                    slots.push((time, amount));
                }
            }
        }
    };
    let mut numbers = BTreeSet::new();
    for (period, _, path) in files(folder, MONTHS)? {
        if period < first || period > latest {
            continue;
        }
        let mut tags = Vec::new();
        for record in records(&path)? {
            match record {
                Record::Tags(all) => tags = all,
                Record::Amounts(number, batch) if numbers.insert(number) => add(&tags, batch),
                _ => {}
            }
        }
    }
    let newest = numbers.last().copied().unwrap_or(0);
    let mut until = 0;
    if let Some(state) = state(folder)? {
        until = state.time;
        if state.number >= newest {
            let tags: Vec<String> = state.meters.iter().map(|(t, ..)| t.clone()).collect();
            if let Some(batch) = state.owed.filter(|_| !numbers.contains(&state.number)) {
                add(&tags, batch);
            }
            for (i, (_, _, saved)) in state.meters.into_iter().enumerate() {
                let one = |(time, amount)| (time, vec![(i as u32, amount)]);
                add(&tags, saved.slots.into_iter().map(one).collect());
            }
        }
    }
    out.until = until;
    for slots in out.tags.values_mut() {
        // the parts of a slot are one
        slots.sort_by_key(|(time, _)| *time);
        slots.dedup_by(|(time, part), (first, whole)| {
            let same = time == first;
            if same {
                whole.add(part);
            }
            same
        });
    }
    Ok(out)
}

/// What somebody wants to know, as text.
#[derive(Clone, Copy, Debug, Default)]
pub struct Question<'a> {
    /// Local time such as `2027-01-02` or `2027-01-02T06:00`, with a `Z` in UTC, or milliseconds.
    /// Without it from the beginning of this month, and until now.
    pub from: Option<&'a str>,
    pub to: Option<&'a str>,
    /// See [`By::parse`].
    pub by: &'a str,
    /// Ids separated by commas.
    pub of: &'a str,
}

/// Why there is no report.
#[derive(Debug)]
pub enum Trouble {
    /// The question cannot be understood.
    Question(String),
    Disk(io::Error),
}

impl Trouble {
    pub(crate) fn no_time(text: &str) -> Trouble {
        Trouble::Question(format!(
            "'{text}' is no time: 2027-01-02 or 2027-01-02T06:00"
        ))
    }
}

/// The day, week, month or year that holds a local date, or now.
pub fn window(plant: &Plant, span: &str, at: Option<&str>, now: Millis) -> Result<Window, Trouble> {
    let day = match at {
        None => plant.clock.unwrap_or_default().local(now).0,
        Some(text) => {
            let time = parse(text).filter(|time| (0..LAST).contains(time));
            time.ok_or_else(|| Trouble::no_time(text))? / DAY
        }
    };
    let wrong = || Trouble::Question("the span is day, week, month or year".to_string());
    Window::parse(span, day).ok_or_else(wrong)
}

/// A time as somebody writes it: that of a clock at the plant, UTC with a `Z`, or milliseconds.
pub fn moment(plant: &Plant, text: &str) -> Result<Millis, Trouble> {
    let clock = plant.clock.unwrap_or_default();
    let time = match (text.parse(), text.ends_with('Z')) {
        (Ok(time), _) => Some(time),
        (_, true) => parse(text),
        _ => parse(text).map(|local| clock.moment(local)),
    };
    time.filter(|time| (0..LAST).contains(time))
        .ok_or_else(|| Trouble::no_time(text))
}

/// More rows than anybody reads.
const MOST: usize = 500_000;

/// The report for a plant from the folder of its server.
pub fn report(
    folder: &Path,
    plant: &Plant,
    question: &Question,
    now: Millis,
) -> Result<(Tree, Report), Trouble> {
    let wrong = |text: &str| Trouble::Question(text.to_string());
    let clock = plant.clock.unwrap_or_default();
    let time = |text: &str| moment(plant, text);
    let to = question.to.map_or(Ok(now), time)?;
    let from = match question.from {
        Some(text) => time(text)?,
        None => {
            let (year, month, _) = date(clock.local(to).0);
            clock.start(day_number(year, month, 1))
        }
    };
    if from > to {
        return Err(wrong("the beginning is after the end"));
    }
    let by = By::parse(question.by).ok_or_else(|| {
        wrong("divided by hour, day or month, by shift or tariff, or both: day,shift")
    })?;
    let none = match by.period {
        Some(Kind::Shift) => plant.shifts.is_empty().then_some("shifts"),
        Some(Kind::Tariff) => plant.tariffs.is_empty().then_some("tariffs"),
        None => None,
    };
    if let Some(none) = none {
        return Err(Trouble::Question(format!("the plant has no {none}")));
    }
    let tree = tree(plant);
    if tree.points.is_empty() {
        return Err(wrong("the plant measures no energy and no power"));
    }
    let kept = read(folder, slot(from), to).map_err(Trouble::Disk)?;
    let query = Query {
        from: slot(from),
        to,
        until: kept.until,
        by,
    };
    let of: Vec<&str> = question.of.split(',').filter(|id| !id.is_empty()).collect();
    let all = stationowl_energy::report::report(plant, &tree, &kept.tags, &query).only(&tree, &of);
    if all.lines.is_empty() {
        return Err(Trouble::Question(format!(
            "there is no meter in '{}'",
            question.of
        )));
    }
    if all.groups.len() * all.lines.len() > MOST {
        return Err(wrong(
            "this would be too long: ask for a shorter time or for fewer meters",
        ));
    }
    Ok((tree, all))
}

/// Whether the files are those that were written; see [`crate::history::check`].
pub fn check(folder: &Path) -> io::Result<Checked> {
    crate::chain::check(folder, MONTHS)
}
