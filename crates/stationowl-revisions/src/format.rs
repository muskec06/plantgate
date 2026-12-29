// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The version of a data folder as a whole: one line in the file `format`. A folder without it is
//! of version 1, from before there was such a file.

use std::fs;
use std::io::{Error, ErrorKind, Result, Write};
use std::path::Path;

/// What this program writes. A change that an older program would misread makes it one more.
pub const FORMAT: u32 = 1;
/// The name of the file.
pub const FILE: &str = "format";
const WORDS: &str = "stationowl data ";
/// Until 2026-12 the program had another name.
const BEFORE: &str = "plantgate data ";

/// Whether this program can read a data folder, also one that is not there yet. Nobody may write
/// into one that a newer program has made.
pub fn known(data: &Path) -> Result<()> {
    let text = match fs::read_to_string(data.join(FILE)) {
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            return Ok(());
        }
        text => text?,
    };
    let number = text.trim_end();
    let number = number.strip_prefix(WORDS).or(number.strip_prefix(BEFORE));
    let told = match number.and_then(|n| n.parse::<u32>().ok()) {
        Some(1..=FORMAT) => return Ok(()),
        Some(newer) => format!(
            "{} was written by a newer stationowl (data version {newer}, this program knows {FORMAT}); \
             nothing was changed in it",
            data.display()
        ),
        None => format!(
            "{} is not a data version of stationowl",
            data.join(FILE).display()
        ),
    };
    Err(Error::new(ErrorKind::InvalidData, told))
}

/// The same, and writes the version down where it is missing.
pub fn mark(data: &Path) -> Result<()> {
    known(data)?;
    let path = data.join(FILE);
    if path.exists() {
        return Ok(());
    }
    // complete or not at all: a half line would lock the folder
    let draft = data.join("format.new");
    let mut file = fs::File::create(&draft)?;
    writeln!(file, "{WORDS}{FORMAT}")?;
    file.sync_all()?;
    fs::rename(draft, path)
}
