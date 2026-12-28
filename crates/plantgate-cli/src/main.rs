// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The `plantgate` command. Commands arrive with the phases (docs/PROJECT.md §5).

use std::process::ExitCode;

const HELP: &str = "\
plantgate: a plant as a short text

Usage: plantgate <command>

Commands:
  --version   print the version
  --help      print this help

More commands arrive in phase 0: check, stats, tags, alarms, explain.";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--version" | "-V") => {
            println!("plantgate {}", plantgate_core::VERSION);
            ExitCode::SUCCESS
        }
        None | Some("--help" | "-h" | "help") => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("plantgate: unknown command '{other}'");
            eprintln!("hint: plantgate --help");
            ExitCode::from(2)
        }
    }
}
