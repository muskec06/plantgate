// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A text file that only grows and is never cleaned: a line for everything that is written, with
//! the hash of itself and the line before it (D-083). A line that was changed, taken out or put in
//! between shows; a file that was written anew as a whole does not, unless somebody has kept the
//! last hash.

use crate::hash;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::path::Path;

/// Longer texts are cut; a name that was typed can be anything.
pub const LONGEST: usize = 1000;

/// Whatever comes, it is one field of one line.
fn clean(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut text: String = words.join(" ").chars().take(LONGEST).collect();
    text.retain(|c| !c.is_control());
    text
}

fn link(before: &str, line: &str) -> String {
    hash(format!("{before}\n{line}").as_bytes())
}

/// Adds a line to the file `name`; it is on the disk when this returns. Gives its number.
pub fn add(data: &Path, name: &str, fields: &[&str]) -> Result<usize> {
    let mut options = OpenOptions::new();
    let mut file = (options.read(true).append(true).create(true)).open(data.join(name))?;
    // several processes may have something to say; the lock ends with the file
    file.lock()?;
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    file.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    let line = fields
        .iter()
        .map(|f| clean(f))
        .collect::<Vec<_>>()
        .join("\t");
    let hash = link(text.lines().last().unwrap_or_default(), &line);
    // a line that was cut by a power failure stays as it is, for the check to tell
    let end = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    file.write_all(format!("{end}{line}\t{hash}\n").as_bytes())?;
    file.sync_all()?;
    #[cfg(unix)]
    if bytes.is_empty() {
        // the name too must survive a power failure
        File::open(data)?.sync_all()?;
    }
    Ok(text.lines().count() + 1)
}

/// Everything that was written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lines {
    /// The number of each line, from 1, and its fields.
    pub all: Vec<(usize, Vec<String>)>,
    /// What is wrong with the file, a line each.
    pub faults: Vec<String>,
    /// The hash of the last line. Whoever keeps it elsewhere can prove the lines up to it.
    pub last: Option<String>,
}

/// Reads and checks a file with so many fields in a line; nothing where there is none yet.
pub fn read(data: &Path, name: &str, fields: usize) -> Result<Lines> {
    let bytes = match std::fs::read(data.join(name)) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Lines::default()),
        bytes => bytes?,
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut out = Lines::default();
    let mut before = "";
    for (i, whole) in text.lines().enumerate() {
        let place = format!("{name}:{}", i + 1);
        let split = |(line, hash)| {
            let all: Vec<String> = str::split(line, '\t').map(str::to_string).collect();
            (all.len() == fields).then_some((all, line, hash))
        };
        match whole.rsplit_once('\t').and_then(split) {
            None => out.faults.push(format!("{place}: not a whole line")),
            Some((all, line, hash)) => {
                if link(before, line) != hash {
                    let text = "this line or the one before it is not as it was written";
                    out.faults.push(format!("{place}: {text}"));
                }
                out.all.push((i + 1, all));
                out.last = Some(hash.to_string());
            }
        }
        before = whole;
    }
    Ok(out)
}
