// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Files that are only ever added to, one or more for each day or month, each with the hash of the
//! one before (D-055). A file that was started is only continued by the process that started it.

use crate::Millis;
use crate::date::day;
use crate::record::{Record, Records};
use stationowl_revisions::Hasher;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

/// Files that belong together: `2026-12-28.log`, `2026-12-28.2.log`; `energy-2026-12.log`.
#[derive(Clone, Copy, Debug)]
pub struct Series {
    before: &'static str,
    /// Of `2026-12-28` that much.
    length: usize,
}

/// Values and events.
pub const DAYS: Series = Series {
    before: "",
    length: 10,
};
/// Amounts of energy.
pub const MONTHS: Series = Series {
    before: "energy-",
    length: 7,
};

/// What each day was like. By the month in which it was written.
pub const FIGURES: Series = Series {
    before: "figures-",
    length: 7,
};

impl Series {
    /// The day or the month in UTC.
    pub fn period(self, time: Millis) -> String {
        let mut text = day(time);
        text.truncate(self.length);
        text
    }

    /// The period and the part of a file that is one of these.
    fn read(self, name: &str) -> Option<(String, u32)> {
        let stem = name.strip_prefix(self.before)?.strip_suffix(".log")?;
        let (period, part) = match stem.split_once('.') {
            Some((period, part)) => (period, part.parse().unwrap_or(0)),
            None => (stem, 1),
        };
        let fits = period.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        });
        (period.len() == self.length && fits && part > 0).then(|| (period.to_string(), part))
    }
}

/// A file by its name and hash.
pub type Link = (String, String);

/// The file that is written to.
#[derive(Debug)]
pub struct Open {
    pub period: String,
    name: String,
    pub file: File,
    /// Of everything that is in it.
    hasher: Hasher,
}

impl Open {
    /// A new file for a time; its number is one more than the last one in use. Begin it with
    /// [`MAGIC`](crate::record::MAGIC) and a link to the one before.
    pub fn create(folder: &Path, series: Series, time: Millis) -> io::Result<Open> {
        let period = series.period(time);
        let (name, file) = create(folder, series, &period)?;
        Ok(Open {
            period,
            name,
            file,
            hasher: Hasher::default(),
        })
    }

    pub fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.file.write_all(bytes)?;
        self.hasher.add(bytes);
        Ok(())
    }

    pub fn end(self) -> Link {
        (self.name, self.hasher.finish())
    }
}

fn create(folder: &Path, series: Series, period: &str) -> io::Result<(String, File)> {
    let used = files(folder, series)?
        .into_iter()
        .filter(|(p, ..)| p == period);
    let mut part = used.map(|(_, part, _)| part).max().unwrap_or(0) + 1;
    loop {
        let name = match part {
            1 => format!("{}{period}.log", series.before),
            _ => format!("{}{period}.{part}.log", series.before),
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

/// The files of a series by period and part.
pub fn files(folder: &Path, series: Series) -> io::Result<Vec<(String, u32, PathBuf)>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        if let Some((period, part)) = entry.file_name().to_str().and_then(|n| series.read(n)) {
            out.push((period, part, entry.path()));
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
fn links(folder: &Path, series: Series) -> io::Result<Vec<(PathBuf, Option<Link>)>> {
    let one = |(_, _, path): (String, u32, PathBuf)| Ok((path.clone(), link(&path)?));
    files(folder, series)?.into_iter().map(one).collect()
}

/// The file that was written last. That is not always the one with the last name: a clock may
/// have been set back.
pub fn last(folder: &Path, series: Series) -> io::Result<Link> {
    let all = links(folder, series)?;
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
pub fn check(folder: &Path, series: Series) -> io::Result<Checked> {
    let all = links(folder, series)?;
    let names: BTreeMap<String, &Path> = all.iter().map(|(p, _)| (name(p), &**p)).collect();
    let period = |name: &str| series.read(name).map(|(period, _)| period);
    let oldest = names.keys().next().and_then(|name| period(name));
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
            None if period(before) >= oldest && !before.is_empty() => {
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
pub fn open(path: &Path) -> io::Result<Option<Records<File>>> {
    match Records::new(File::open(path)?) {
        Ok(records) => Ok(Some(records)),
        // cut before anything was in it, or not ours
        Err(e) if matches!(e.kind(), ErrorKind::UnexpectedEof | ErrorKind::InvalidData) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The records of a file one by one.
pub fn records(path: &Path) -> io::Result<impl Iterator<Item = Record> + use<>> {
    Ok(open(path)?.into_iter().flatten())
}
