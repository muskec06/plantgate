// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What was commanded, in one text file `commands.log` that only grows and is never cleaned: a
//! line for every step, with the hash of itself and the line before it (D-083). A line that was
//! changed, taken out or put in between shows; a file that was written anew as a whole does not,
//! unless somebody has kept the last hash.

use crate::hash;
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::path::Path;

pub const FILE: &str = "commands.log";
/// Longer texts are cut; a name that was typed can be anything.
const LONGEST: usize = 1000;

/// One line, in the order in which it is written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// In UTC: `2026-12-29T10:00:00.000Z`.
    pub time: String,
    pub by: String,
    /// `HPU/P1 start`; empty for what is not about one command.
    pub command: String,
    /// One word: `selected`, `held`, `done` …
    pub what: String,
    pub text: String,
}

impl Entry {
    fn fields(&self) -> [&str; 5] {
        [&self.time, &self.by, &self.command, &self.what, &self.text]
    }

    /// The fields as one line without its hash.
    fn line(&self) -> String {
        // whatever comes, it is one field of one line
        let clean = |text: &str| -> String {
            let words: Vec<&str> = text.split_whitespace().collect();
            let mut text: String = words.join(" ").chars().take(LONGEST).collect();
            text.retain(|c| !c.is_control());
            text
        };
        self.fields().map(clean).join("\t")
    }

    fn read(line: &str) -> Option<Entry> {
        let mut parts = line.split('\t').map(str::to_string);
        let entry = Entry {
            time: parts.next()?,
            by: parts.next()?,
            command: parts.next()?,
            what: parts.next()?,
            text: parts.next()?,
        };
        parts.next().is_none().then_some(entry)
    }
}

fn link(before: &str, line: &str) -> String {
    hash(format!("{before}\n{line}").as_bytes())
}

/// Adds a line; it is on the disk when this returns.
pub fn add(data: &Path, entry: &Entry) -> Result<()> {
    let mut options = OpenOptions::new();
    let mut file = (options.read(true).append(true).create(true)).open(data.join(FILE))?;
    // several processes may have something to say; the lock ends with the file
    file.lock()?;
    let mut bytes = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    file.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    let line = entry.line();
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
    Ok(())
}

/// Everything that was written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Journal {
    pub entries: Vec<Entry>,
    /// What is wrong with the file, a line each.
    pub faults: Vec<String>,
    /// The hash of the last line. Whoever keeps it elsewhere can prove the lines up to it.
    pub last: Option<String>,
}

/// Reads and checks the file; nothing where nothing was commanded yet.
pub fn read(data: &Path) -> Result<Journal> {
    let bytes = match std::fs::read(data.join(FILE)) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Journal::default()),
        bytes => bytes?,
    };
    let text = String::from_utf8_lossy(&bytes);
    let mut out = Journal::default();
    let mut before = "";
    for (i, whole) in text.lines().enumerate() {
        let place = format!("{FILE}:{}", i + 1);
        let parts = whole.rsplit_once('\t');
        let entry = parts.and_then(|(line, hash)| Some((Entry::read(line)?, line, hash)));
        match entry {
            None => out.faults.push(format!("{place}: not a whole line")),
            Some((entry, line, hash)) => {
                if link(before, line) != hash {
                    let text = "this line or the one before it is not as it was written";
                    out.faults.push(format!("{place}: {text}"));
                }
                out.entries.push(entry);
                out.last = Some(hash.to_string());
            }
        }
        before = whole;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn entry(n: usize) -> Entry {
        Entry {
            time: format!("2026-12-29T10:00:0{n}.000Z"),
            by: "ada".to_string(),
            command: "HPU/P1 start".to_string(),
            what: "selected".to_string(),
            text: format!("number {n}"),
        }
    }

    #[test]
    fn whatever_is_done_to_a_line_shows() {
        let data = std::env::temp_dir().join(format!("stationowl-commands-{}", std::process::id()));
        fs::create_dir_all(&data).unwrap();
        assert_eq!(read(&data).unwrap(), Journal::default());
        for n in 0..4 {
            add(&data, &entry(n)).unwrap();
        }
        let good = read(&data).unwrap();
        assert!(good.faults.is_empty() && good.last.is_some());
        assert_eq!(good.entries, [0, 1, 2, 3].map(entry));

        let path = data.join(FILE);
        let text = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let faults = |lines: &[&str]| {
            fs::write(&path, lines.join("\n") + "\n").unwrap();
            read(&data).unwrap().faults.len()
        };
        assert_eq!(faults(&lines), 0);
        // each of them changed, the last one too
        for i in 0..4 {
            for (old, new) in [("ada", "bob"), ("start", "stop"), ("10:00", "11:00")] {
                let other = lines[i].replacen(old, new, 1);
                let mut changed = lines.clone();
                changed[i] = &other;
                assert!(faults(&changed) > 0, "{i} {new}");
            }
        }
        assert!(faults(&[lines[0], lines[2], lines[3]]) > 0, "taken out");
        assert!(faults(&[lines[1], lines[2], lines[3]]) > 0, "the first");
        assert!(faults(&[lines[0], lines[2], lines[1], lines[3]]) > 0);
        assert!(faults(&[lines[0], lines[0], lines[1]]) > 0, "twice");
        // the end cut off cannot be seen, but the hash that was kept is not there any more
        assert_eq!(faults(&lines[..3]), 0);
        assert_ne!(read(&data).unwrap().last, good.last);

        // a power failure in the middle of a line: told, and the next lines are good
        fs::write(&path, &text[..text.len() - 30]).unwrap();
        add(&data, &entry(5)).unwrap();
        add(&data, &entry(6)).unwrap();
        let journal = read(&data).unwrap();
        assert_eq!(journal.faults.len(), 1, "{:?}", journal.faults);
        assert!(journal.faults[0].starts_with("commands.log:4: "));
        assert_eq!(journal.entries.len(), 6);
        fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn a_text_stays_one_field_of_one_line_and_nobody_gets_lost() {
        let data = std::env::temp_dir().join(format!("stationowl-command2-{}", std::process::id()));
        fs::create_dir_all(&data).unwrap();
        let odd = Entry {
            by: "eve\tdone\n2026\u{1b}[1m".to_string(),
            text: "x".repeat(5000),
            ..entry(0)
        };
        add(&data, &odd).unwrap();
        // many at the same time
        std::thread::scope(|scope| {
            for n in 0..8 {
                let data = &data;
                scope.spawn(move || (0..5).for_each(|_| add(data, &entry(n)).unwrap()));
            }
        });
        let journal = read(&data).unwrap();
        assert_eq!((journal.entries.len(), journal.faults.len()), (41, 0));
        assert_eq!(journal.entries[0].by, "eve done 2026[1m");
        assert_eq!(journal.entries[0].text.len(), LONGEST);
        fs::remove_dir_all(&data).unwrap();
    }
}
