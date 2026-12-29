// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Asking a person at a terminal, or a program, for a password.

use std::io::{BufRead, IsTerminal, Write};
use std::process::{Command, Stdio};

/// One line of the input. In a terminal it is not shown, and a new one is asked for twice.
pub fn ask(new: bool) -> std::io::Result<String> {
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
