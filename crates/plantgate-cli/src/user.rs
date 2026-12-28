// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `plantgate user`: who may sign in to a server with this data folder.

use crate::{print, usage};
use plantgate_core::lists::{Table, names};
use plantgate_users::{Role, add, read, remove};
use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

pub fn user(words: &[&str]) -> ExitCode {
    let done = match words {
        ["add", folder, name, role] => {
            let Some(role) = Role::from_word(role) else {
                return usage("a role is view, operate or admin");
            };
            password().and_then(|password| {
                add(Path::new(folder), name, role, &password)?;
                Ok(format!("{name} may {} now\n", role.word()))
            })
        }
        ["remove", folder, name] => remove(Path::new(folder), name).map(|left| match left {
            0 => format!("{name} is gone; nobody is left who can sign in\n"),
            _ => format!("{name} is gone\n"),
        }),
        ["list", folder] => read(Path::new(folder)).map(|users| {
            let row = |u: &plantgate_users::User| vec![u.name.clone(), u.role.word().to_string()];
            let table = Table {
                columns: names(&["name", "role"]),
                rows: users.iter().map(row).collect(),
            };
            table.to_text(usize::MAX)
        }),
        _ => {
            return usage("user add <folder> <name> <role>, remove <folder> <name>, list <folder>");
        }
    };
    match done {
        Ok(text) => print(&text),
        Err(e) => usage(&e.to_string()),
    }
}

/// A new password.
fn password() -> std::io::Result<String> {
    ask(true)
}

/// The password of a user that is there.
pub fn password_once() -> std::io::Result<String> {
    ask(false)
}

/// One line of the input. In a terminal it is not shown, and a new one is asked for twice.
fn ask(new: bool) -> std::io::Result<String> {
    let input = std::io::stdin();
    let line = |prompt: &str| {
        if input.is_terminal() {
            eprint!("{prompt}: ");
            std::io::stderr().flush()?;
        }
        let mut text = String::new();
        input.lock().read_line(&mut text)?;
        if input.is_terminal() {
            eprintln!();
        }
        Ok::<_, std::io::Error>(text.trim_end_matches(['\r', '\n']).to_string())
    };
    if !input.is_terminal() {
        return line("");
    }
    let echo = |how: &str| {
        let mut stty = Command::new("stty");
        stty.arg(how).stderr(Stdio::null());
        stty.status().is_ok_and(|s| s.success())
    };
    if !echo("-echo") {
        eprintln!("this terminal shows what is typed");
    }
    let both = line("password").and_then(|one| {
        let again = if new { line("again")? } else { one.clone() };
        Ok((one, again))
    });
    echo("echo");
    let (one, two) = both?;
    if one == two {
        Ok(one)
    } else {
        Err(std::io::Error::other("these were two different passwords"))
    }
}
