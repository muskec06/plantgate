// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl user`: who may sign in to a server with this data folder.

use crate::{print, usage};
use stationowl_core::lists::{Table, names};
use stationowl_users::{Role, add, ask, read, remove};
use std::path::Path;
use std::process::ExitCode;

pub fn user(words: &[&str]) -> ExitCode {
    let done = match words {
        ["add", folder, name, role] => {
            let Some(role) = Role::from_word(role) else {
                return usage("a role is view, operate or admin");
            };
            ask(true).and_then(|password| {
                add(Path::new(folder), name, role, &password)?;
                Ok(format!("{name} may {} now\n", role.word()))
            })
        }
        ["remove", folder, name] => remove(Path::new(folder), name).map(|left| match left {
            0 => format!("{name} is gone; nobody is left who can sign in\n"),
            _ => format!("{name} is gone\n"),
        }),
        ["list", folder] => read(Path::new(folder)).map(|users| {
            let row = |u: &stationowl_users::User| vec![u.name.clone(), u.role.word().to_string()];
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
