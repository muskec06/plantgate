// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The records of a history file as bytes.
//!
//! A file starts with [`MAGIC`]. A record is its length (u32), the CRC-32 of its content (u32)
//! and the content: a kind and its fields, all little-endian. Reading stops at the first record
//! that is not whole or does not match its checksum.
//!
//! Values are most of a file, so they are packed: the distance to the tag before and the quality
//! in one byte or two, then the value in four bytes when its first nine digits fit, else in eight.

use crate::Millis;
use crate::alarms::{AlarmState, Change, Status};
use crate::store::Quality;
use stationowl_energy::{Amount, Gap, SLOT, Saved};
use stationowl_figures::{Alarm, Measure, Of, Outage, State, Value};
use std::io::{self, BufReader, Read};

pub const MAGIC: &[u8; 16] = b"stationowl hist1";
/// What it was until 2026-12, when the program had another name; the rest is the same.
const BEFORE: &[u8; 16] = b"plantgate hist 1";
/// Larger than any record that is written, small enough to be read without worry.
const LARGEST: u32 = 64 << 20;

/// Slots with what went through by tag.
pub type Batch = Vec<(Millis, Vec<(u32, Amount)>)>;

/// What something was called when a day was closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Name {
    /// Label and unit.
    Measure(String, String),
    /// Label and values.
    State(String, Vec<String>),
    /// Text and priority.
    Alarm(String, String),
}

/// A closed day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day {
    pub from: Millis,
    pub to: Millis,
    pub seen: Millis,
    /// In the order of the tags of the file, all of them.
    pub tags: Vec<Of>,
    pub alarms: Vec<(String, Alarm)>,
    pub devices: Vec<(String, Outage)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Record {
    /// The tags of this file; values name them by their position here.
    Tags(Vec<String>),
    /// In the order of the tags.
    Values(Millis, Vec<(u32, f64, Quality)>),
    /// The alarms that are not in their normal state when the file begins.
    Alarms(Millis, Vec<(String, AlarmState, Millis, Option<Millis>)>),
    /// The file that was written before this one, and its hash; both empty for the first one.
    Before(String, String),
    /// Energy by slot, and in it by the position of its tag in this file. Each has a number of its
    /// own, so that one that was written twice counts once.
    Amounts(u64, Batch),
    /// The meters when the record of amounts with this number was the last one: tag, how it is read.
    Meters(Millis, u64, Vec<(String, String, Saved)>),
    /// Of the tags and the alarms, by their id; holds for the days that follow.
    Names(Vec<(String, Name)>),
    Day(Box<Day>),
    /// The subject is the id of an alarm, or `device/station`.
    Event {
        time: Millis,
        subject: String,
        change: Change,
        value: Option<f64>,
        by: Option<String>,
    },
}

/// Eight bytes at a time ("slicing by 8"): reading a long trend is mostly this.
pub fn crc32(bytes: &[u8]) -> u32 {
    const TABLES: [[u32; 256]; 8] = {
        let mut tables = [[0; 256]; 8];
        let mut i = 0;
        while i < 256 {
            let mut c = i as u32;
            let mut bit = 0;
            while bit < 8 {
                c = if c & 1 == 1 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
                bit += 1;
            }
            tables[0][i] = c;
            i += 1;
        }
        let mut t = 1;
        while t < 8 {
            let mut i = 0;
            while i < 256 {
                let c: u32 = tables[t - 1][i];
                tables[t][i] = tables[0][(c & 0xFF) as usize] ^ (c >> 8);
                i += 1;
            }
            t += 1;
        }
        tables
    };
    let mut c: u32 = !0;
    let (eights, rest) = bytes.as_chunks::<8>();
    for eight in eights {
        let word = u64::from_le_bytes(*eight) ^ u64::from(c);
        c = 0;
        for (table, byte) in TABLES.iter().rev().zip(word.to_le_bytes()) {
            c ^= table[usize::from(byte)];
        }
    }
    let next = |c: u32, b: &u8| TABLES[0][((c ^ u32::from(*b)) & 0xFF) as usize] ^ (c >> 8);
    !rest.iter().fold(c, next)
}

/// The four-byte form of a value, if it stands for the same nine digits.
fn narrow(value: f64) -> Option<f32> {
    let narrow = value as f32;
    ((widen(narrow) - value).abs() <= value.abs() * 1e-9).then_some(narrow)
}

/// 37.53 and not 37.529998779296875.
fn widen(narrow: f32) -> f64 {
    // what is written by one is always read by the other
    narrow.to_string().parse().unwrap_or(f64::from(narrow))
}

const QUALITIES: [Quality; 4] = [Quality::None, Quality::Good, Quality::Bad, Quality::Offline];
const STATES: [AlarmState; 4] = [
    AlarmState::Normal,
    AlarmState::Active,
    AlarmState::Acknowledged,
    AlarmState::Returned,
];

/// A change as a number; the time of a shelf is stored next to it.
fn number(change: Change) -> u8 {
    match change {
        Change::Raised => 0,
        Change::Returned => 1,
        Change::Acknowledged => 2,
        Change::Shelved { .. } => 3,
        Change::Unshelved => 4,
        Change::Lost => 5,
        Change::Found => 6,
        Change::SignedIn => 7,
        Change::SignedOut => 8,
        Change::Refused => 9,
        Change::Removed => 10,
        Change::Applied => 11,
        Change::Served => 12,
        Change::TakenBack => 13,
    }
}

#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn count(&mut self, n: usize) {
        self.0.extend((n as u32).to_le_bytes());
    }

    fn time(&mut self, time: Millis) {
        self.0.extend(time.to_le_bytes());
    }

    fn text(&mut self, text: &str) {
        self.count(text.len());
        self.0.extend(text.as_bytes());
    }

    /// Seven bits a byte, the lowest first.
    fn small(&mut self, mut n: u64) {
        while n >= 0x80 {
            self.0.push(n as u8 | 0x80);
            n >>= 7;
        }
        self.0.push(n as u8);
    }

    fn maybe<T>(&mut self, value: Option<T>, put: impl FnOnce(&mut Self, T)) {
        self.0.push(u8::from(value.is_some()));
        if let Some(value) = value {
            put(self, value);
        }
    }
}

/// What is there of an amount; the rest is nothing, or a whole slot that was seen.
const FORWARD: u8 = 1;
const BACK: u8 = 2;
const PARTLY: u8 = 4;
const GAP: u8 = 8;
const RESTARTS: u8 = 16;

impl Out {
    fn number(&mut self, value: f64) {
        self.0.extend(value.to_le_bytes());
    }

    /// Seven digits are more than a meter has.
    fn short(&mut self, value: f64) {
        self.0.extend((value as f32).to_le_bytes());
    }

    fn amount(&mut self, a: &Amount) {
        let parts = [
            (a.forward != 0.0, FORWARD),
            (a.back != 0.0, BACK),
            (a.seen != SLOT, PARTLY),
            (a.gap.is_some(), GAP),
            (a.restarts > 0, RESTARTS),
        ];
        let there = parts.iter().filter(|(there, _)| *there);
        self.0.push(there.map(|(_, bit)| bit).sum());
        if a.forward != 0.0 {
            self.short(a.forward);
        }
        if a.back != 0.0 {
            self.short(a.back);
        }
        if a.seen != SLOT {
            self.small(a.seen.max(0) as u64);
        }
        if let Some(gap) = a.gap {
            self.time(gap.since);
            self.short(gap.forward);
        }
        if a.restarts > 0 {
            self.small(a.restarts.into());
        }
    }

    fn saved(&mut self, saved: &Saved) {
        let point = |out: &mut Self, (time, value)| {
            out.time(time);
            out.number(value);
        };
        self.maybe(saved.last, point);
        self.time(saved.moved);
        self.maybe(saved.before, point);
        self.count(saved.slots.len());
        for (time, amount) in &saved.slots {
            self.time(*time);
            self.amount(amount);
        }
    }
}

impl Out {
    fn signed(&mut self, n: i64) {
        self.small(((n << 1) ^ (n >> 63)) as u64);
    }

    /// In four bytes when its first nine digits fit, else in eight.
    fn packed(&mut self, value: f64) {
        self.maybe(narrow(value), |out, v| out.0.extend(v.to_le_bytes()));
        if narrow(value).is_none() {
            self.number(value);
        }
    }

    fn of(&mut self, from: Millis, of: &Of) {
        match of {
            Of::Measure(m) => {
                self.0.push(0);
                for value in [m.lowest, m.highest] {
                    self.maybe(value, |out, v| {
                        out.packed(v.value);
                        out.signed(v.time - from);
                    });
                }
                self.number(m.sum);
                self.signed(m.seen);
            }
            Of::State(s) => {
                self.0.push(1);
                self.count(s.values.len());
                for (value, (time, came)) in &s.values {
                    self.signed(*value);
                    self.signed(*time);
                    self.small((*came).into());
                }
            }
        }
    }

    fn day(&mut self, day: &Day) {
        self.time(day.from);
        self.time(day.to);
        self.time(day.seen);
        self.count(day.tags.len());
        day.tags.iter().for_each(|of| self.of(day.from, of));
        self.count(day.alarms.len());
        for (id, a) in &day.alarms {
            self.text(id);
            self.small(a.raised.into());
            self.small(a.acknowledged.into());
            for time in [a.on, a.waited, a.longest] {
                self.signed(time);
            }
            self.0.push(u8::from(a.open));
        }
        self.count(day.devices.len());
        for (place, o) in &day.devices {
            self.text(place);
            self.small(o.lost.into());
            self.signed(o.away);
            self.0.push(u8::from(o.open));
        }
    }

    fn name(&mut self, name: &Name) {
        let (kind, label, other) = match name {
            Name::Measure(label, unit) => (0, label, std::slice::from_ref(unit)),
            Name::State(label, values) => (1, label, &values[..]),
            Name::Alarm(text, priority) => (2, text, std::slice::from_ref(priority)),
        };
        self.0.push(kind);
        self.text(label);
        self.count(other.len());
        other.iter().for_each(|o| self.text(o));
    }
}

struct In<'a>(&'a [u8]);

impl In<'_> {
    fn bytes<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (first, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*first)
    }

    fn byte(&mut self) -> Option<u8> {
        self.bytes::<1>().map(|b| b[0])
    }

    fn count(&mut self) -> Option<usize> {
        self.bytes().map(|b| u32::from_le_bytes(b) as usize)
    }

    fn time(&mut self) -> Option<Millis> {
        self.bytes().map(i64::from_le_bytes)
    }

    fn number(&mut self) -> Option<f64> {
        self.bytes().map(f64::from_le_bytes)
    }

    fn text(&mut self) -> Option<String> {
        let length = self.count()?;
        let (text, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        String::from_utf8(text.to_vec()).ok()
    }

    fn maybe<T>(&mut self, get: impl FnOnce(&mut Self) -> Option<T>) -> Option<Option<T>> {
        match self.byte()? {
            0 => Some(None),
            _ => get(self).map(Some),
        }
    }

    fn small(&mut self) -> Option<u64> {
        let mut n = 0;
        // enough for a distance of 32 bits and three more
        for shift in (0..42).step_by(7) {
            let byte = self.byte()?;
            n |= u64::from(byte & 0x7F) << shift;
            if byte < 0x80 {
                return Some(n);
            }
        }
        None
    }

    /// The next of the values after tag `before`: tag, quality and the undecoded value.
    fn value(&mut self, before: u32) -> Option<(u32, Quality, Packed)> {
        let head = self.small()?;
        let tag = before.checked_add(u32::try_from(head >> 3).ok()?)?;
        let quality = QUALITIES[(head >> 1 & 3) as usize];
        let packed = match head & 1 {
            0 => Packed::Narrow(f32::from_le_bytes(self.bytes()?)),
            _ => Packed::Wide(self.number()?),
        };
        Some((tag, quality, packed))
    }

    fn short(&mut self) -> Option<f64> {
        self.bytes().map(|b| f64::from(f32::from_le_bytes(b)))
    }

    fn amount(&mut self) -> Option<Amount> {
        let there = self.byte()?;
        let has = |bit| there & bit != 0;
        let mut a = Amount {
            seen: SLOT,
            ..Amount::default()
        };
        if has(FORWARD) {
            a.forward = self.short()?;
        }
        if has(BACK) {
            a.back = self.short()?;
        }
        if has(PARTLY) {
            a.seen = self.small()? as Millis;
        }
        if has(GAP) {
            let (since, forward) = (self.time()?, self.short()?);
            a.gap = Some(Gap { since, forward });
        }
        if has(RESTARTS) {
            a.restarts = self.small()? as u32;
        }
        Some(a)
    }

    fn saved(&mut self) -> Option<Saved> {
        let point = |from: &mut Self| Some((from.time()?, from.number()?));
        Some(Saved {
            last: self.maybe(point)?,
            good: false,
            moved: self.time()?,
            before: self.maybe(point)?,
            slots: self.list(|from| Some((from.time()?, from.amount()?)))?,
        })
    }

    fn signed(&mut self) -> Option<i64> {
        let n = self.long()?;
        Some((n >> 1) as i64 ^ -((n & 1) as i64))
    }

    /// Like `small`, up to 64 bits.
    fn long(&mut self) -> Option<u64> {
        let mut n = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.byte()?;
            n |= u64::from(byte & 0x7F) << shift;
            if byte < 0x80 {
                return Some(n);
            }
        }
        None
    }

    fn packed(&mut self) -> Option<f64> {
        match self.byte()? {
            0 => self.number(),
            _ => self.bytes().map(|b| widen(f32::from_le_bytes(b))),
        }
    }

    fn of(&mut self, from: Millis) -> Option<Of> {
        if self.byte()? == 0 {
            let value = |own: &mut Self| {
                Some(Value {
                    value: own.packed()?,
                    time: from + own.signed()?,
                })
            };
            return Some(Of::Measure(Measure {
                lowest: self.maybe(value)?,
                highest: self.maybe(value)?,
                sum: self.number()?,
                seen: self.signed()?,
            }));
        }
        let one = |own: &mut Self| {
            let value = own.signed()?;
            Some((value, (own.signed()?, own.small()? as u32)))
        };
        let values = self.list(one)?.into_iter().collect();
        Some(Of::State(State { values }))
    }

    fn day(&mut self) -> Option<Day> {
        let from = self.time()?;
        Some(Day {
            from,
            to: self.time()?,
            seen: self.time()?,
            tags: self.list(|own| own.of(from))?,
            alarms: self.list(|own| {
                let alarm = (
                    own.text()?,
                    Alarm {
                        raised: own.small()? as u32,
                        acknowledged: own.small()? as u32,
                        on: own.signed()?,
                        waited: own.signed()?,
                        longest: own.signed()?,
                        open: own.byte()? != 0,
                    },
                );
                Some(alarm)
            })?,
            devices: self.list(|own| {
                let outage = (
                    own.text()?,
                    Outage {
                        lost: own.small()? as u32,
                        away: own.signed()?,
                        open: own.byte()? != 0,
                    },
                );
                Some(outage)
            })?,
        })
    }

    fn name(&mut self) -> Option<Name> {
        let (kind, label) = (self.byte()?, self.text()?);
        let mut other = self.list(Self::text)?;
        Some(match kind {
            0 => Name::Measure(label, other.pop()?),
            1 => Name::State(label, other),
            2 => Name::Alarm(label, other.pop()?),
            _ => return None,
        })
    }

    /// A list; the count is not trusted for reserving memory.
    fn list<T>(&mut self, mut get: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let count = self.count()?;
        (0..count).map(|_| get(self)).collect()
    }
}

enum Packed {
    Narrow(f32),
    Wide(f64),
}

impl Packed {
    fn open(self) -> f64 {
        match self {
            Packed::Narrow(v) => widen(v),
            Packed::Wide(v) => v,
        }
    }
}

/// What a content says about one tag, without unpacking all others.
pub enum Found {
    Tags(Vec<String>),
    /// `None`: it did not change at this time.
    Value(Millis, Option<(f64, Quality)>),
    Other,
}

/// `tag` is its position in the tags of the file, once they are known.
pub fn find(content: &[u8], tag: Option<u32>) -> Found {
    let tag = match (content.first(), tag) {
        (Some(1), _) => {
            return match Record::decode(content) {
                Some(Record::Tags(tags)) => Found::Tags(tags),
                _ => Found::Other,
            };
        }
        (Some(2), Some(tag)) => tag,
        _ => return Found::Other,
    };
    let mut from = In(&content[1..]);
    let (Some(time), Some(count)) = (from.time(), from.count()) else {
        return Found::Other;
    };
    let mut last = 0;
    for _ in 0..count {
        match from.value(last) {
            Some((at, quality, value)) if at == tag => {
                return Found::Value(time, Some((value.open(), quality)));
            }
            Some((at, ..)) if at < tag => last = at,
            _ => break,
        }
    }
    Found::Value(time, None)
}

/// When values were written, without unpacking them; `None` for every other record.
pub fn time_of(content: &[u8]) -> Option<Millis> {
    match content.split_first() {
        Some((2, rest)) => In(rest).time(),
        _ => None,
    }
}

impl Record {
    /// With its length and checksum.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Out::default();
        match self {
            Record::Tags(tags) => {
                out.0.push(1);
                out.count(tags.len());
                tags.iter().for_each(|t| out.text(t));
            }
            Record::Values(time, values) => {
                out.0.push(2);
                out.time(*time);
                out.count(values.len());
                let mut last = 0;
                for (tag, raw, quality) in values {
                    let place = QUALITIES.iter().position(|q| q == quality).unwrap_or(0);
                    let head = u64::from(tag.saturating_sub(last)) << 3 | (place as u64) << 1;
                    last = *tag;
                    match narrow(*raw) {
                        Some(raw) => {
                            out.small(head);
                            out.0.extend(raw.to_le_bytes());
                        }
                        None => {
                            out.small(head | 1);
                            out.0.extend(raw.to_le_bytes());
                        }
                    }
                }
            }
            Record::Alarms(time, alarms) => {
                out.0.push(3);
                out.time(*time);
                out.count(alarms.len());
                for (id, state, since, shelved) in alarms {
                    out.text(id);
                    out.0
                        .push(STATES.iter().position(|s| s == state).unwrap_or(0) as u8);
                    out.time(*since);
                    out.maybe(*shelved, Out::time);
                }
            }
            Record::Amounts(number, batch) => {
                out.0.push(6);
                out.time(*number as i64);
                out.count(batch.len());
                for (time, amounts) in batch {
                    out.time(*time);
                    out.count(amounts.len());
                    for (tag, amount) in amounts {
                        out.small((*tag).into());
                        out.amount(amount);
                    }
                }
            }
            Record::Meters(time, number, meters) => {
                out.0.push(7);
                out.time(*time);
                out.time(*number as i64);
                out.count(meters.len());
                for (tag, how, saved) in meters {
                    out.text(tag);
                    out.text(how);
                    out.saved(saved);
                }
            }
            Record::Names(names) => {
                out.0.push(8);
                out.count(names.len());
                for (id, name) in names {
                    out.text(id);
                    out.name(name);
                }
            }
            Record::Day(day) => {
                out.0.push(9);
                out.day(day);
            }
            Record::Before(name, hash) => {
                out.0.push(5);
                out.text(name);
                out.text(hash);
            }
            Record::Event {
                time,
                subject,
                change,
                value,
                by,
            } => {
                out.0.push(4);
                out.time(*time);
                out.text(subject);
                out.0.push(number(*change));
                if let Change::Shelved { until } = change {
                    out.time(*until);
                }
                out.maybe(*value, |out, v| out.0.extend(v.to_le_bytes()));
                out.maybe(by.as_deref(), Out::text);
            }
        }
        let mut whole = (out.0.len() as u32).to_le_bytes().to_vec();
        whole.extend(crc32(&out.0).to_le_bytes());
        whole.extend(out.0);
        whole
    }

    pub fn decode(bytes: &[u8]) -> Option<Record> {
        let mut from = In(bytes);
        let record = match from.byte()? {
            1 => Record::Tags(from.list(In::text)?),
            2 => {
                let (time, mut last) = (from.time()?, 0);
                let values = from.list(|from| {
                    let (tag, quality, value) = from.value(last)?;
                    last = tag;
                    Some((tag, value.open(), quality))
                })?;
                Record::Values(time, values)
            }
            3 => Record::Alarms(
                from.time()?,
                from.list(|from| {
                    let id = from.text()?;
                    let state = *STATES.get(usize::from(from.byte()?))?;
                    Some((id, state, from.time()?, from.maybe(In::time)?))
                })?,
            ),
            4 => Record::Event {
                time: from.time()?,
                subject: from.text()?,
                change: match from.byte()? {
                    0 => Change::Raised,
                    1 => Change::Returned,
                    2 => Change::Acknowledged,
                    3 => Change::Shelved {
                        until: from.time()?,
                    },
                    4 => Change::Unshelved,
                    5 => Change::Lost,
                    6 => Change::Found,
                    7 => Change::SignedIn,
                    8 => Change::SignedOut,
                    9 => Change::Refused,
                    10 => Change::Removed,
                    11 => Change::Applied,
                    12 => Change::Served,
                    13 => Change::TakenBack,
                    _ => return None,
                },
                value: from.maybe(In::number)?,
                by: from.maybe(In::text)?,
            },
            5 => Record::Before(from.text()?, from.text()?),
            6 => Record::Amounts(
                from.time()? as u64,
                from.list(|from| {
                    let one = |from: &mut In| Some((from.small()? as u32, from.amount()?));
                    Some((from.time()?, from.list(one)?))
                })?,
            ),
            7 => Record::Meters(
                from.time()?,
                from.time()? as u64,
                from.list(|from| Some((from.text()?, from.text()?, from.saved()?)))?,
            ),
            8 => Record::Names(from.list(|from| Some((from.text()?, from.name()?)))?),
            9 => Record::Day(Box::new(from.day()?)),
            _ => return None,
        };
        from.0.is_empty().then_some(record)
    }
}

/// The whole records of a file, up to the first broken one.
#[derive(Debug)]
pub struct Records<R> {
    from: BufReader<R>,
    content: Vec<u8>,
}

impl<R: Read> Records<R> {
    /// An error when this is not a history file.
    pub fn new(from: R) -> io::Result<Records<R>> {
        let mut from = BufReader::with_capacity(1 << 16, from);
        let mut magic = [0; 16];
        from.read_exact(&mut magic)?;
        if [MAGIC, BEFORE].contains(&&magic) {
            Ok(Records {
                from,
                content: Vec::new(),
            })
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "not a stationowl history file",
            ))
        }
    }

    /// The bytes of the next record, for [`find`].
    pub fn content(&mut self) -> Option<&[u8]> {
        let mut word = [0; 4];
        self.from.read_exact(&mut word).ok()?;
        let length = u32::from_le_bytes(word);
        self.from.read_exact(&mut word).ok()?;
        if length > LARGEST {
            return None;
        }
        self.content.clear();
        let mut part = (&mut self.from).take(u64::from(length));
        let got = part.read_to_end(&mut self.content).ok()?;
        let whole = got == length as usize && crc32(&self.content) == u32::from_le_bytes(word);
        whole.then_some(&self.content)
    }
}

impl<R: Read> Iterator for Records<R> {
    type Item = Record;

    fn next(&mut self) -> Option<Record> {
        Record::decode(self.content()?)
    }
}

/// An alarm for [`Record::Alarms`]; `None` when it is normal and not shelved.
pub fn alarm(id: &str, status: &Status) -> Option<(String, AlarmState, Millis, Option<Millis>)> {
    let normal = status.state == AlarmState::Normal && status.shelved_until.is_none();
    (!normal).then(|| {
        (
            id.to_string(),
            status.state,
            status.since,
            status.shelved_until,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Record> {
        let event = |change, value, by: Option<&str>| Record::Event {
            time: -5,
            subject: "A/P/low".to_string(),
            change,
            value,
            by: by.map(str::to_string),
        };
        let whole = Amount {
            forward: 37.5,
            seen: SLOT,
            ..Amount::default()
        };
        let part = Amount {
            forward: 0.0,
            back: 0.25,
            seen: 899_999,
            gap: Some(Gap {
                since: -5,
                forward: 1e6,
            }),
            restarts: 200,
        };
        let saved = Saved {
            last: Some((7, 1.0 / 3.0)),
            good: false,
            moved: 3,
            before: Some((1, 9.0)),
            slots: vec![(0, part)],
        };
        let value = |value| Some(Value { value, time: 99 });
        let day = Day {
            from: -5,
            to: 1 << 40,
            seen: 7,
            tags: vec![
                Of::Measure(Measure {
                    lowest: value(1.0 / 3.0),
                    highest: value(37.53),
                    sum: 1e18,
                    seen: 1 << 40,
                }),
                Of::Measure(Measure::default()),
                Of::State(State {
                    values: [(-1, (9, 300)), (1, (0, 0))].into(),
                }),
            ],
            alarms: vec![(
                "A/P/low".to_string(),
                Alarm {
                    raised: 2,
                    on: 1 << 33,
                    acknowledged: 1,
                    waited: 200,
                    longest: 3,
                    open: true,
                },
            )],
            devices: vec![(
                "a/1".to_string(),
                Outage {
                    lost: 1,
                    away: 400,
                    open: false,
                },
            )],
        };
        let names = [
            Name::Measure("Power".to_string(), "kW".to_string()),
            Name::State("".to_string(), vec!["off".to_string(), "on".to_string()]),
            Name::Alarm("Too low".to_string(), "high".to_string()),
        ];
        vec![
            Record::Names(names.map(|n| ("A/P".to_string(), n)).to_vec()),
            Record::Day(Box::new(day)),
            Record::Tags(vec!["A/P".to_string(), "A/Ö".to_string()]),
            Record::Values(
                1,
                vec![(0, 1.5, Quality::Good), (1, -0.0, Quality::Offline)],
            ),
            Record::Alarms(
                2,
                vec![("A/P/low".to_string(), AlarmState::Returned, 1, Some(9))],
            ),
            Record::Before("2026-12-28.log".to_string(), "ab".to_string()),
            Record::Amounts(9, vec![(SLOT, vec![(0, whole), (300, part)]), (0, vec![])]),
            Record::Meters(8, 9, vec![("A/E".to_string(), "x".to_string(), saved)]),
            event(Change::Raised, Some(99.5), None),
            event(Change::Shelved { until: 77 }, None, Some("ada")),
            event(Change::Found, None, None),
            event(Change::SignedIn, None, None),
            event(Change::Refused, None, None),
            event(Change::Removed, None, None),
            event(Change::Applied, Some(2.0), None),
            event(Change::Served, Some(3.0), Some("ada")),
            event(Change::TakenBack, Some(3.0), Some("ben")),
        ]
    }

    #[test]
    fn records_make_the_round_trip_and_stop_at_damage() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(
            crc32(b"The quick brown fox jumps over the lazy dog"),
            0x414F_A339
        );
        let mut bytes = MAGIC.to_vec();
        let mut ends = vec![bytes.len()];
        for record in all() {
            bytes.extend(record.encode());
            ends.push(bytes.len());
        }
        let read = |bytes: &[u8]| Records::new(bytes).unwrap().collect::<Vec<_>>();
        assert_eq!(read(&bytes), all());
        // cut anywhere: everything before the cut is there
        for cut in ends[0]..bytes.len() {
            let whole = ends.iter().filter(|e| **e <= cut).count() - 1;
            assert_eq!(read(&bytes[..cut]), all()[..whole]);
        }
        // one flipped bit anywhere: never a wrong record, never a panic
        for at in ends[0]..bytes.len() {
            let mut broken = bytes.clone();
            broken[at] ^= 0x10;
            let whole = ends.iter().filter(|e| **e <= at).count() - 1;
            assert_eq!(read(&broken), all()[..whole], "byte {at}");
        }
        assert!(Records::new(&b"something else..."[..]).is_err());
    }

    #[test]
    fn values_are_packed_and_come_back() {
        let numbers = [
            0.0,
            37.53,
            3753.0 * 0.01,
            -0.1,
            1e-3,
            65_535.0,
            4_294_967.295,
            1.0 / 3.0,
            1e300,
        ];
        let tags = [0, 1, 15, 16, 31, 5000, 5001, 70_000, u32::MAX];
        let values = tags
            .iter()
            .zip(numbers)
            .map(|(t, v)| (*t, v, Quality::Good))
            .collect();
        let bytes = Record::Values(7, values).encode();
        let Some(Record::Values(7, back)) = Record::decode(&bytes[8..]) else {
            panic!("not read back");
        };
        for ((tag, value, _), (t, v)) in back.iter().zip(tags.iter().zip(numbers)) {
            assert_eq!(tag, t);
            assert!(
                (value - v).abs() <= v.abs() * 1e-9,
                "{value} instead of {v}"
            );
            let Found::Value(7, Some((found, Quality::Good))) = find(&bytes[8..], Some(*t)) else {
                panic!("{t} not found");
            };
            assert_eq!(found, *value);
        }
        assert_eq!(back[1].1, 37.53);
        assert!(matches!(find(&bytes[8..], Some(14)), Found::Value(7, None)));
        // a neighbour takes five bytes
        let two = |n| Record::Values(7, (0..n).map(|t| (t, 37.5, Quality::Good)).collect());
        assert_eq!(two(2).encode().len() - two(1).encode().len(), 5);
    }
}
