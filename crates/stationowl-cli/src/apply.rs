// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl apply`: a server takes over a changed plant. It changes what is watched and shown;
//! nothing is written to a device (D-010).

use crate::remote::Server;
use crate::{Checked, count, load, plan, tell, usage};
use stationowl_core::lang::Files;
use std::io::{BufRead, IsTerminal, Write};
use std::process::ExitCode;

pub struct How {
    pub back: bool,
    pub yes: bool,
    pub force: bool,
}

pub fn apply(paths: &[&str], settings: &[(&str, &str)], how: &How, limit: usize) -> ExitCode {
    let setting = |name| settings.iter().find(|(n, _)| *n == name).map(|(_, v)| *v);
    let path = match (paths, how.back) {
        ([path], false) => Some(*path),
        ([], true) => None,
        _ => return usage("'apply' needs the path to the changed plant, or --back"),
    };
    let Some(address) = setting("--server") else {
        return usage("'apply' needs --server, such as 127.0.0.1:8420");
    };
    let Some(reason) = setting("--reason") else {
        return usage("'apply' needs --reason: whoever reads it later wants to know why");
    };
    let Some(user) = setting("--user") else {
        return usage("'apply' needs --user: who does it");
    };
    match change(path, address, reason, user, how, limit) {
        Ok(()) => ExitCode::SUCCESS,
        Err(code) => code,
    }
}

fn change(
    path: Option<&str>,
    address: &str,
    reason: &str,
    user: &str,
    how: &How,
    limit: usize,
) -> Result<(), ExitCode> {
    let fault = |e: std::io::Error| usage(&format!("{address}: {e}"));
    // mistakes first: nobody types a password for them
    let given = match path {
        Some(path) => Some(Checked::read(load(path)?, limit)?),
        None => None,
    };
    let mut server =
        Server::open(address, Some(user), || stationowl_users::ask(false)).map_err(fault)?;
    let running = server.running().map_err(fault)?;
    let old = Checked::read(Files::single(address, &running.model), limit)?;
    // a revision comes back as it was; the text of files tells where it comes from
    let (new, text) = match given {
        Some(new) => {
            let text = new.files.joined();
            (new, text)
        }
        None => {
            let (number, text) = server.before().map_err(fault)?;
            let files = Files::single(&format!("revision {number}"), &text);
            (Checked::read(files, limit)?, text)
        }
    };
    if text == running.model {
        tell("apply: this is what runs already\n")?;
        return Ok(());
    }
    let unmet = plan::plan(&old, &new, path, Some(&running), false, limit)?;
    if unmet > 0 && !how.force {
        let unmet = count(unmet, "requirement");
        eprintln!("not applied: {unmet} not met (--force applies it all the same)");
        return Err(ExitCode::from(1));
    }
    if !how.yes && !asked().map_err(fault)? {
        eprintln!("not applied (--yes applies it without asking)");
        return Err(ExitCode::from(1));
    }
    let revision = server
        .apply(&running.model, &text, reason, user)
        .map_err(|e| {
            eprintln!("not applied: {e}");
            ExitCode::from(1)
        })?;
    tell(&format!("applied: revision {revision} runs\n"))?;
    Ok(())
}

/// Only somebody at a terminal can say yes.
fn asked() -> std::io::Result<bool> {
    let input = std::io::stdin();
    if !input.is_terminal() {
        return Ok(false);
    }
    eprint!("let this run from now on? [y/N] ");
    std::io::stderr().flush()?;
    let mut answer = String::new();
    input.lock().read_line(&mut answer)?;
    let answer = answer.trim().to_lowercase();
    Ok(["y", "yes", "e", "evet"].contains(&answer.as_str()))
}
