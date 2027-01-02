// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Every model that a plant has run with, in `<data>/revisions/0002.plant`: a head of comments
//! that says who, when and why, and the text of the plant (D-054). A file is written once. Its
//! head holds the hash of the file before it, so a later change of an old one can be seen.

pub mod commands;
pub mod door;
pub mod format;
pub mod lines;

use blake2::digest::consts::U32;
use blake2::{Blake2b, Digest};
use std::fmt::Write as _;
use std::fs::{File, read_dir};
use std::io::{self, Error, ErrorKind, Write};
use std::path::{Path, PathBuf};

const FOLDER: &str = "revisions";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Revision {
    pub number: u32,
    /// As `2026-12-28T14:00:00.000Z`.
    pub time: String,
    /// Empty for the first one: nobody has applied it.
    pub by: String,
    pub reason: String,
    /// The hash of the file before; empty for the first one.
    pub before: String,
    /// The model.
    pub text: String,
    /// The hash of this file, as `b2sum -l 256` tells it.
    pub hash: String,
}

/// BLAKE2b with 256 bits, piece by piece.
#[derive(Clone, Debug, Default)]
pub struct Hasher(Blake2b<U32>);

impl Hasher {
    pub fn add(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    /// In hexadecimal digits.
    pub fn finish(self) -> String {
        let mut out = String::new();
        for byte in self.0.finalize() {
            let _ = write!(out, "{byte:02x}");
        }
        out
    }
}

pub fn hash(bytes: &[u8]) -> String {
    let mut hasher = Hasher::default();
    hasher.add(bytes);
    hasher.finish()
}

/// A short name for a model by its text, whatever its revision is.
pub fn id(text: &str) -> String {
    let mut hash = hash(text.as_bytes());
    hash.truncate(12);
    hash
}

fn path(data: &Path, number: u32) -> PathBuf {
    data.join(FOLDER).join(format!("{number:04}.plant"))
}

/// The numbers of all revisions, rising. None without the folder.
pub fn numbers(data: &Path) -> io::Result<Vec<u32>> {
    let folder = match read_dir(data.join(FOLDER)) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    let mut out = Vec::new();
    for entry in folder {
        let name = entry?.file_name();
        let number = name.to_str().and_then(|n| n.strip_suffix(".plant"));
        let number = number
            .and_then(|n| n.parse::<u32>().ok())
            .filter(|n| *n > 0);
        // only names that we give
        out.extend(number.filter(|n| *name == *format!("{n:04}.plant")));
    }
    out.sort_unstable();
    Ok(out)
}

pub fn read(data: &Path, number: u32) -> io::Result<Revision> {
    let path = path(data, number);
    let whole = std::fs::read_to_string(&path)?;
    let strange = || {
        let text = format!("{} is not a revision of stationowl", path.display());
        Error::new(ErrorKind::InvalidData, text)
    };
    let mut rest = whole.as_str();
    let mut field = |name: &str| {
        let (line, after) = rest.split_once('\n')?;
        rest = after;
        let value = line.strip_prefix("# ")?.strip_prefix(name)?;
        Some(value.trim().to_string())
    };
    let told = field("").and_then(|line| {
        // the program had another name until 2026-12
        let number = ["stationowl revision ", "plantgate revision "]
            .iter()
            .find_map(|name| line.strip_prefix(name));
        number?.parse::<u32>().ok()
    });
    let fields = ["time", "by", "reason", "before", "model"].map(&mut field);
    let [Some(time), Some(by), Some(reason), Some(before), Some(_)] = fields else {
        return Err(strange());
    };
    if told != Some(number) {
        return Err(strange());
    }
    Ok(Revision {
        number,
        time,
        by,
        reason,
        before,
        text: rest.to_string(),
        hash: hash(whole.as_bytes()),
    })
}

/// The revision that runs, if one was ever applied.
pub fn last(data: &Path) -> io::Result<Option<Revision>> {
    let last = numbers(data)?.pop();
    last.map(|number| read(data, number)).transpose()
}

/// What is wrong with the chain, one line each. Nothing can vouch for the last revision but its
/// hash, if somebody has kept that elsewhere.
pub fn check(data: &Path) -> io::Result<Vec<String>> {
    let mut faults = Vec::new();
    let mut before: Option<(u32, Option<String>)> = None;
    for number in numbers(data)? {
        let expected = before.as_ref().map_or(1, |(n, _)| n + 1);
        if number > expected {
            faults.push(match number - expected {
                1 => format!("revision {expected} is missing"),
                _ => format!("revisions {expected} to {} are missing", number - 1),
            });
        }
        let revision = match read(data, number) {
            Ok(revision) => revision,
            Err(e) if e.kind() == ErrorKind::InvalidData => {
                faults.push(e.to_string());
                before = Some((number, None));
                continue;
            }
            Err(e) => return Err(e),
        };
        match &before {
            Some((last, Some(hash))) if number == expected && *hash != revision.before => {
                faults.push(format!(
                    "revision {last} is not the one that {number} came after"
                ));
            }
            None if number == 1 && !revision.before.is_empty() => {
                faults.push("revision 1 says that there was one before it".to_string());
            }
            _ => {}
        }
        before = Some((number, Some(revision.hash)));
    }
    Ok(faults)
}

/// Keeps a model as the next revision. The file is there complete or not at all.
pub fn add(data: &Path, text: &str, time: &str, by: &str, reason: &str) -> io::Result<Revision> {
    let before = last(data)?;
    let number = before.as_ref().map_or(1, |b| b.number + 1);
    // one line each, whatever comes
    let line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let revision = Revision {
        number,
        time: line(time),
        by: line(by),
        reason: line(reason),
        before: before.map_or(String::new(), |b| b.hash),
        text: text.to_string(),
        hash: String::new(),
    };
    let head = [
        format!("# stationowl revision {number}"),
        format!("# time {}", revision.time),
        format!("# by {}", revision.by),
        format!("# reason {}", revision.reason),
        format!("# before {}", revision.before),
        "# model".to_string(),
    ];
    let whole = format!("{}\n{text}", head.join("\n"));
    let folder = data.join(FOLDER);
    std::fs::create_dir_all(&folder)?;
    let draft = folder.join("draft");
    let mut file = File::create(&draft)?;
    file.write_all(whole.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(&draft, path(data, number))?;
    // the name too must survive a power failure
    #[cfg(unix)]
    File::open(&folder)?.sync_all()?;
    Ok(Revision {
        hash: hash(whole.as_bytes()),
        ..revision
    })
}

/// Takes back the last revision, for the case that it could not be made to run after all.
pub fn withdraw(data: &Path, revision: &Revision) -> io::Result<()> {
    std::fs::remove_file(path(data, revision.number))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revisions_come_back_and_hold_together() {
        let data = std::env::temp_dir().join(format!("stationowl-rev{}", std::process::id()));
        assert_eq!(last(&data).unwrap(), None);
        let one = add(&data, "unit A\n", "2026-12-28T14:00:00.000Z", "", "").unwrap();
        let two = add(&data, "unit B\r\n\n# x", "t", "ada", "more\n# by eve").unwrap();
        assert_eq!((one.number, two.number), (1, 2));
        assert_eq!(two.before, one.hash);
        assert_eq!(two.reason, "more # by eve");
        std::fs::write(data.join("revisions/7.plant"), "").unwrap();
        assert_eq!(numbers(&data).unwrap(), [1, 2]);
        assert_eq!(read(&data, 1).unwrap(), one);
        assert_eq!(last(&data).unwrap(), Some(two.clone()));
        withdraw(&data, &two).unwrap();
        assert_eq!(last(&data).unwrap(), Some(one));
        std::fs::write(data.join("revisions/0001.plant"), "unit A\n").unwrap();
        assert!(last(&data).is_err());
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn a_changed_a_missing_and_a_swapped_file_are_found() {
        let data = std::env::temp_dir().join(format!("stationowl-chain{}", std::process::id()));
        for n in 1..=4 {
            add(&data, &format!("unit A{n}\n"), "t", "ada", "why").unwrap();
        }
        let file = |n| path(&data, n);
        let kept: Vec<_> = (1..=4).map(|n| std::fs::read(file(n)).unwrap()).collect();
        let restore = || {
            for (n, bytes) in (1..).zip(&kept) {
                std::fs::write(file(n), bytes).unwrap();
            }
        };
        assert!(check(&data).unwrap().is_empty());

        let text = String::from_utf8(kept[1].clone()).unwrap();
        // the whole line: a hash may hold the letters too
        std::fs::write(file(2), text.replace("# by ada", "# by eve")).unwrap();
        let faults = ["revision 2 is not the one that 3 came after"];
        assert_eq!(check(&data).unwrap(), faults);
        restore();
        std::fs::remove_file(file(3)).unwrap();
        assert_eq!(check(&data).unwrap(), ["revision 3 is missing"]);
        restore();
        // under each other's name
        std::fs::write(file(2), &kept[2]).unwrap();
        std::fs::write(file(3), &kept[1]).unwrap();
        assert_eq!(check(&data).unwrap().len(), 2);
        restore();
        assert!(check(&data).unwrap().is_empty());
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn the_hash_is_the_one_everybody_knows() {
        // RFC 7693 has only the long one; this is `printf abc | b2sum -l 256`
        let abc = "bddd813c634239723171ef3fee98579b94964e3bb1cb3e427262c8c068d52319";
        assert_eq!(hash(b"abc"), abc);
        assert_eq!(id("abc"), abc[..12]);
    }
}
