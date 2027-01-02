// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The data of a plant in one file (D-063): a plain tar file, so that it can be opened without
//! stationowl, with `data/` as a server keeps it, `plant/` with the texts of the plant, and at the
//! end `contents`, the hash of each file as `b2sum -l 256` tells it.
//!
//! A server may go on writing meanwhile. History and the list of commands only grow, so what is there at the start is
//! whole; revisions and users are replaced as whole files.

mod tar;

use stationowl_core::model::is_photo;
use stationowl_revisions::{Hasher, format};
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const CONTENTS: &str = "contents";
/// A list of contents that is longer than this is not ours.
const LONGEST_CONTENTS: u64 = 64 << 20;

/// What a backup has in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Packed {
    /// Names and sizes, without the list of contents.
    pub files: Vec<(String, u64)>,
    /// Files of the data folder that stationowl does not know and that stay where they are.
    pub left_out: Vec<String>,
}

impl Packed {
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|(_, size)| size).sum()
    }
}

/// A file that goes in, with the size that it has now.
struct Source {
    name: String,
    path: PathBuf,
    size: u64,
    time: u64,
}

fn invalid(text: String) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, text)
}

/// Letters, digits and `.`, `-`, `_`, not beginning with a dot.
fn is_plain(name: &str) -> bool {
    let fits = |b: u8| b.is_ascii_alphanumeric() || b".-_".contains(&b);
    !name.is_empty() && !name.starts_with('.') && name.bytes().all(fits)
}

fn is_history(name: &str) -> bool {
    let day = name.strip_suffix(".log");
    day.is_some_and(|day| {
        day.len() >= 10
            && day
                .bytes()
                .all(|b| b.is_ascii_digit() || b"-.".contains(&b))
    })
}

/// `energy-2026-12.log`, `energy-2026-12.2.log` and the state beside them; `figures-2026-12.log`.
fn is_monthly(name: &str) -> bool {
    let month = (name.strip_prefix("energy-"))
        .or(name.strip_prefix("figures-"))
        .and_then(|n| n.strip_suffix(".log"));
    name == "energy.state"
        || month.is_some_and(|month| {
            month.len() >= 7
                && month
                    .bytes()
                    .all(|b| b.is_ascii_digit() || b"-.".contains(&b))
        })
}

fn is_revision(name: &str) -> bool {
    let number = name.strip_suffix(".plant");
    number.is_some_and(|n| n.len() >= 4 && n.bytes().all(|b| b.is_ascii_digit()))
}

fn is_model(name: &str) -> bool {
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    is_plain(name) && matches!(ending, Some("plant" | "req" | "scenario"))
}

/// Whether a name may stand in a backup; nothing else is ever written to a disk.
fn is_ours(name: &str) -> bool {
    match name.split('/').collect::<Vec<_>>()[..] {
        [
            "data",
            "users.txt" | "commanders.txt" | "commands.log" | "services.log" | "format",
        ] => true,
        ["data", file] => is_history(file) || is_monthly(file),
        ["data", "revisions", file] => is_revision(file),
        ["plant", file] => is_model(file),
        ["plant", "photos", file] => is_photo(file),
        _ => false,
    }
}

/// The files of a folder that belong into the backup, by name, and the names of the others.
fn list(folder: &Path, under: &str) -> io::Result<(Vec<Source>, Vec<String>)> {
    let (mut ours, mut others) = (Vec::new(), Vec::new());
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let about = entry.metadata()?;
        let file = entry.file_name().to_string_lossy().into_owned();
        let name = format!("{under}/{file}");
        if about.is_file() && is_ours(&name) {
            let time = about.modified()?.duration_since(UNIX_EPOCH);
            ours.push(Source {
                name,
                path: entry.path(),
                size: about.len(),
                time: time.map_or(0, |t| t.as_secs()),
            });
        } else {
            others.push(file);
        }
    }
    ours.sort_by(|a, b| a.name.cmp(&b.name));
    others.sort();
    Ok((ours, others))
}

/// The photos with these names beside the plant. A link is not followed.
fn photos(plant: &Path, wanted: &BTreeSet<String>) -> io::Result<Vec<Source>> {
    let beside = if plant.is_dir() {
        plant
    } else {
        plant.parent().unwrap_or(plant)
    };
    let folder = beside.join("photos");
    if wanted.is_empty() || !fs::symlink_metadata(&folder).is_ok_and(|f| f.is_dir()) {
        return Ok(Vec::new());
    }
    let (mut all, _) = list(&folder, "plant/photos")?;
    all.retain(|s| {
        s.name
            .rsplit('/')
            .next()
            .is_some_and(|n| wanted.contains(n))
    });
    Ok(all)
}

fn sources(data: &Path, plant: Option<&Path>) -> io::Result<(Vec<Source>, Vec<String>)> {
    // the history first: what it tells about a revision is then in the revisions
    let (mut all, others) = list(data, "data")?;
    if all.is_empty() && !data.join("revisions").is_dir() {
        let text = format!("{} is not the data folder of a server", data.display());
        return Err(invalid(text));
    }
    if data.join("revisions").is_dir() {
        all.extend(list(&data.join("revisions"), "data/revisions")?.0);
    }
    match plant {
        Some(folder) if folder.is_dir() => all.extend(list(folder, "plant")?.0),
        Some(file) => {
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            let parent = file.parent().filter(|p| !p.as_os_str().is_empty());
            let beside = list(parent.unwrap_or(Path::new(".")), "plant")?.0;
            all.extend(
                beside
                    .into_iter()
                    .filter(|s| s.name == format!("plant/{name}")),
            );
        }
        None => {}
    }
    if plant.is_some() && !all.iter().any(|s| s.name.starts_with("plant/")) {
        return Err(invalid("there is no .plant file to take along".to_string()));
    }
    // made anew by a server, or while it writes
    let passing = [
        "lock",
        "command.lock",
        "command.door",
        "command.new",
        "simulated.txt",
        "simulated.new",
        "revisions",
        "users.txt.new",
        "commanders.txt.new",
        "format.new",
        "energy.new",
    ];
    let others = others.into_iter().filter(|n| !passing.contains(&&**n));
    Ok((all, others.collect()))
}

/// Writes everything of a data folder, and the texts of the plant and these photos of it if it is
/// named, into a new file that only its owner can read.
pub fn pack(
    data: &Path,
    plant: Option<&Path>,
    photos: &BTreeSet<String>,
    target: &Path,
) -> io::Result<Packed> {
    if target.exists() {
        let text = format!("{} is there already", target.display());
        return Err(io::Error::new(ErrorKind::AlreadyExists, text));
    }
    let mut draft = target.as_os_str().to_owned();
    draft.push(".part");
    let draft = PathBuf::from(draft);
    let mut attempt = 0;
    loop {
        let done = write(data, plant, photos, &draft).and_then(|packed| {
            fs::rename(&draft, target)?;
            Ok(packed)
        });
        match done {
            // the oldest day was deleted by the server in between
            Err(e) if e.kind() == ErrorKind::NotFound && data.is_dir() && attempt < 3 => {
                attempt += 1
            }
            Err(e) => {
                let _ = fs::remove_file(&draft);
                return Err(e);
            }
            Ok(packed) => return Ok(packed),
        }
    }
}

fn private(path: &Path, new: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options
        .write(true)
        .truncate(!new)
        .create(!new)
        .create_new(new);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

fn write(
    data: &Path,
    plant: Option<&Path>,
    wanted: &BTreeSet<String>,
    draft: &Path,
) -> io::Result<Packed> {
    let (mut all, left_out) = sources(data, plant)?;
    if let Some(plant) = plant {
        all.extend(photos(plant, wanted)?);
    }
    let mut out = BufWriter::new(private(draft, false)?);
    let mut contents = String::new();
    let mut files = Vec::new();
    for mut source in all {
        let file = File::open(&source.path)?;
        // the state stands behind its files in the list and must not be older than they are, so
        // both are taken as they are now; it is replaced as a whole and may have another size
        if source.name.starts_with("data/energy") {
            source.size = file.metadata()?.len();
        }
        out.write_all(&tar::head(&source.name, source.size, source.time)?)?;
        let mut hasher = Hasher::default();
        let mut file = file.take(source.size);
        let copied = copy(&mut file, &mut hasher, Some(&mut out))?;
        if copied != source.size {
            return Err(invalid(format!("{} became shorter", source.path.display())));
        }
        out.write_all(tar::filling(source.size))?;
        contents += &format!("{}  {}\n", hasher.finish(), source.name);
        files.push((source.name, source.size));
    }
    let size = contents.len() as u64;
    out.write_all(&tar::head(CONTENTS, size, 0)?)?;
    out.write_all(contents.as_bytes())?;
    out.write_all(tar::filling(size))?;
    out.write_all(&tar::END)?;
    out.into_inner()
        .map_err(io::IntoInnerError::into_error)?
        .sync_all()?;
    Ok(Packed { files, left_out })
}

/// Copies in pieces, hashing on the way; without a target it only hashes.
fn copy(
    from: &mut impl Read,
    hasher: &mut Hasher,
    mut to: Option<&mut dyn Write>,
) -> io::Result<u64> {
    let (mut piece, mut all) = (vec![0; 1 << 16], 0);
    loop {
        let n = match from.read(&mut piece) {
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            n => n?,
        };
        if n == 0 {
            return Ok(all);
        }
        hasher.add(&piece[..n]);
        if let Some(to) = &mut to {
            to.write_all(&piece[..n])?;
        }
        all += n as u64;
    }
}

/// Goes through a backup; `place` says where a file goes, if anywhere. Gives an error unless
/// every file is the one that the list of contents names.
fn walk(
    backup: &Path,
    mut place: impl FnMut(&str) -> io::Result<Option<File>>,
) -> io::Result<Vec<(String, u64)>> {
    let wrong = |text: String| invalid(format!("{}: {text}", backup.display()));
    let mut from = BufReader::new(File::open(backup)?);
    let (mut files, mut seen, mut told) = (Vec::new(), String::new(), None);
    let mut names = BTreeSet::new();
    while let Some((name, size)) = tar::next(&mut from).map_err(|e| wrong(e.to_string()))? {
        if told.is_some() {
            return Err(wrong(format!("'{name}' stands after the list of contents")));
        }
        let mut body = (&mut from).take(size);
        if name == CONTENTS {
            if size > LONGEST_CONTENTS {
                return Err(wrong("the list of contents is too long".to_string()));
            }
            let mut text = String::new();
            body.read_to_string(&mut text)?;
            told = Some(text);
        } else {
            if !is_ours(&name) || !names.insert(name.clone()) {
                return Err(wrong(format!("'{name}' does not belong into a backup")));
            }
            let mut hasher = Hasher::default();
            let mut file = place(&name)?;
            let copied = copy(
                &mut body,
                &mut hasher,
                file.as_mut().map(|f| f as &mut dyn Write),
            )?;
            if copied != size {
                return Err(wrong(format!("it ends in the middle of {name}")));
            }
            if let Some(file) = file {
                file.sync_all()?;
            }
            seen += &format!("{}  {name}\n", hasher.finish());
            files.push((name, size));
        }
        tar::skip(&mut from, size)?;
    }
    let Some(told) = told else {
        return Err(wrong(
            "it has no list of contents, so it may be cut".to_string(),
        ));
    };
    if told != seen {
        let changed = seen.lines().find(|line| !told.lines().any(|t| t == *line));
        let name = changed.and_then(|line| line.split("  ").nth(1));
        return Err(wrong(match name {
            Some(name) => format!("{name} is not what was saved"),
            None => "a file is missing".to_string(),
        }));
    }
    Ok(files)
}

/// Whether a backup is whole; the names and sizes of its files.
pub fn look(backup: &Path) -> io::Result<Vec<(String, u64)>> {
    walk(backup, |_| Ok(None))
}

/// Puts a backup into a new folder, all of it or nothing: `data` and, if it was taken along,
/// `plant`.
pub fn unpack(backup: &Path, folder: &Path) -> io::Result<Vec<(String, u64)>> {
    let taken = match fs::read_dir(folder) {
        Err(e) if e.kind() == ErrorKind::NotFound => false,
        Err(e) => return Err(e),
        Ok(mut entries) => entries.next().is_some(),
    };
    if taken {
        let text = format!(
            "{} has something in it; name a new folder",
            folder.display()
        );
        return Err(io::Error::new(ErrorKind::AlreadyExists, text));
    }
    look(backup)?;
    let mut draft = folder.components().collect::<PathBuf>().into_os_string();
    draft.push(".part");
    let draft = PathBuf::from(draft);
    if let Some(parent) = draft.parent() {
        fs::create_dir_all(parent)?;
    }
    // not one that somebody else has made
    fs::create_dir(&draft)?;
    let done = walk(backup, |name| {
        let path = draft.join(name);
        fs::create_dir_all(path.parent().unwrap_or(&draft))?;
        private(&path, true).map(Some)
    })
    .and_then(|files| {
        let newer = |_| {
            let text = "it was saved from a newer stationowl; nothing was put back";
            invalid(format!("{}: {text}", backup.display()))
        };
        format::known(&draft.join("data")).map_err(newer)?;
        // an empty folder may be there
        if folder.exists() {
            fs::remove_dir(folder)?;
        }
        fs::rename(&draft, folder)?;
        Ok(files)
    });
    if done.is_err() {
        let _ = fs::remove_dir_all(&draft);
    }
    done
}

#[cfg(test)]
mod tests;
