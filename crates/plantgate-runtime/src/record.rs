// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The records of a history file as bytes.
//!
//! A file starts with [`MAGIC`]. A record is its length (u32), the CRC-32 of its content (u32)
//! and the content: a kind and its fields, all little-endian. Reading stops at the first record
//! that is not whole or does not match its checksum.

use crate::Millis;
use crate::alarms::{AlarmState, Change, Status};
use crate::store::Quality;
use std::io::{self, BufReader, Read};

pub const MAGIC: &[u8; 16] = b"plantgate hist 1";
/// Larger than any record that is written, small enough to be read without worry.
const LARGEST: u32 = 64 << 20;

#[derive(Clone, Debug, PartialEq)]
pub enum Record {
    /// The tags of this file; values name them by their position here.
    Tags(Vec<String>),
    Values(Millis, Vec<(u32, f64, Quality)>),
    /// The alarms that are not in their normal state when the file begins.
    Alarms(Millis, Vec<(String, AlarmState, Millis, Option<Millis>)>),
    /// The subject is the id of an alarm, or `device/station`.
    Event {
        time: Millis,
        subject: String,
        change: Change,
        value: Option<f64>,
        by: Option<String>,
    },
}

pub fn crc32(bytes: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0; 256];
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
            table[i] = c;
            i += 1;
        }
        table
    };
    let next = |c: u32, b: &u8| TABLE[((c ^ u32::from(*b)) & 0xFF) as usize] ^ (c >> 8);
    !bytes.iter().fold(!0, next)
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

    fn maybe<T>(&mut self, value: Option<T>, put: impl FnOnce(&mut Self, T)) {
        self.0.push(u8::from(value.is_some()));
        if let Some(value) = value {
            put(self, value);
        }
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

    /// A list; the count is not trusted for reserving memory.
    fn list<T>(&mut self, mut get: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let count = self.count()?;
        (0..count).map(|_| get(self)).collect()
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
                for (tag, raw, quality) in values {
                    out.0.extend(tag.to_le_bytes());
                    out.0.extend(raw.to_le_bytes());
                    out.0
                        .push(QUALITIES.iter().position(|q| q == quality).unwrap_or(0) as u8);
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

    fn decode(bytes: &[u8]) -> Option<Record> {
        let mut from = In(bytes);
        let record = match from.byte()? {
            1 => Record::Tags(from.list(In::text)?),
            2 => Record::Values(
                from.time()?,
                from.list(|from| {
                    let tag = from.bytes().map(u32::from_le_bytes)?;
                    Some((
                        tag,
                        from.number()?,
                        *QUALITIES.get(usize::from(from.byte()?))?,
                    ))
                })?,
            ),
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
                    _ => return None,
                },
                value: from.maybe(In::number)?,
                by: from.maybe(In::text)?,
            },
            _ => return None,
        };
        from.0.is_empty().then_some(record)
    }
}

/// The whole records of a file, up to the first broken one.
pub struct Records<R> {
    from: BufReader<R>,
}

impl<R: Read> Records<R> {
    /// An error when this is not a history file.
    pub fn new(from: R) -> io::Result<Records<R>> {
        let mut from = BufReader::with_capacity(1 << 16, from);
        let mut magic = [0; 16];
        from.read_exact(&mut magic)?;
        if &magic == MAGIC {
            Ok(Records { from })
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "not a plantgate history file",
            ))
        }
    }
}

impl<R: Read> Iterator for Records<R> {
    type Item = Record;

    fn next(&mut self) -> Option<Record> {
        let mut word = [0; 4];
        self.from.read_exact(&mut word).ok()?;
        let length = u32::from_le_bytes(word);
        self.from.read_exact(&mut word).ok()?;
        if length > LARGEST {
            return None;
        }
        let mut content = Vec::new();
        let got = (&mut self.from)
            .take(u64::from(length))
            .read_to_end(&mut content)
            .ok()?;
        if got != length as usize || crc32(&content) != u32::from_le_bytes(word) {
            return None;
        }
        Record::decode(&content)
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
        vec![
            Record::Tags(vec!["A/P".to_string(), "A/Ö".to_string()]),
            Record::Values(
                1,
                vec![(0, 1.5, Quality::Good), (1, -0.0, Quality::Offline)],
            ),
            Record::Alarms(
                2,
                vec![("A/P/low".to_string(), AlarmState::Returned, 1, Some(9))],
            ),
            event(Change::Raised, Some(99.5), None),
            event(Change::Shelved { until: 77 }, None, Some("ada")),
            event(Change::Found, None, None),
        ]
    }

    #[test]
    fn records_make_the_round_trip_and_stop_at_damage() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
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
}
