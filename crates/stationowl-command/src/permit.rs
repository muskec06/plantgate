// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Who may command (D-071): a list of its own beside the users of a data folder. No role brings
//! it, and it ends with the user: another person of that name does not have it.

use stationowl_users::{User, read};
use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::Path;

/// The file in the data folder.
pub const FILE: &str = "commanders.txt";

fn other(text: String) -> io::Error {
    io::Error::other(text)
}

/// Name and mark of each line.
fn lines(folder: &Path) -> io::Result<Vec<(String, String)>> {
    let path = folder.join(FILE);
    let text = match fs::read_to_string(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        text => text?,
    };
    let lines = text.lines().enumerate();
    let lines = lines.filter(|(_, l)| !l.trim().is_empty() && !l.starts_with('#'));
    lines
        .map(|(i, line)| {
            let mut words = line.split_whitespace();
            match (words.next(), words.next(), words.next()) {
                (Some(name), Some(mark), None) => Ok((name.to_string(), mark.to_string())),
                _ => {
                    let place = format!("{}:{}", path.display(), i + 1);
                    Err(other(format!("{place}: not a line of this list")))
                }
            }
        })
        .collect()
}

/// The users who may command now.
pub fn who(folder: &Path) -> io::Result<Vec<User>> {
    let lines = lines(folder)?;
    let mut users = read(folder)?;
    users.retain(|u| lines.iter().any(|(n, m)| *n == u.name && *m == u.mark()));
    Ok(users)
}

fn write(folder: &Path, users: &[User]) -> io::Result<()> {
    let mut text = String::from("# who may command; changed by 'stationowl-command'\n");
    for user in users {
        text += &format!("{} {}\n", user.name, user.mark());
    }
    let draft = folder.join(format!("{FILE}.new"));
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&draft)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&draft, folder.join(FILE))
}

/// Gives the permission to one of the users.
pub fn allow(folder: &Path, name: &str) -> io::Result<()> {
    let mut all = who(folder)?;
    if all.iter().any(|u| u.name == name) {
        return Err(other(format!("{name} may command already")));
    }
    let user = read(folder)?.into_iter().find(|u| u.name == name);
    all.push(user.ok_or_else(|| other(format!("there is no user {name}")))?);
    write(folder, &all)
}

/// Takes it away.
pub fn deny(folder: &Path, name: &str) -> io::Result<()> {
    let mut all = who(folder)?;
    let before = all.len();
    all.retain(|u| u.name != name);
    if all.len() == before {
        return Err(other(format!("{name} could not command")));
    }
    write(folder, &all)
}
