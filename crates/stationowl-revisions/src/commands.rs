// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What was commanded, in one text file `commands.log` with a line for every step; see
//! [`crate::lines`].

use crate::lines;
use std::io::Result;
use std::path::Path;

pub const FILE: &str = "commands.log";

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

/// Adds a line; it is on the disk when this returns.
pub fn add(data: &Path, entry: &Entry) -> Result<()> {
    let Entry {
        time,
        by,
        command,
        what,
        text,
    } = entry;
    lines::add(data, FILE, &[time, by, command, what, text]).map(|_| ())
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
    let read = lines::read(data, FILE, 5)?;
    let entry = |(_, fields): (usize, Vec<String>)| {
        let [time, by, command, what, text] = fields.try_into().ok()?;
        Some(Entry {
            time,
            by,
            command,
            what,
            text,
        })
    };
    Ok(Journal {
        entries: read.all.into_iter().filter_map(entry).collect(),
        faults: read.faults,
        last: read.last,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lines::LONGEST;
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
