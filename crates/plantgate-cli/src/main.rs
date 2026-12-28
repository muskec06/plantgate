// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The `plantgate` command. More commands arrive with the phases (docs/PROJECT.md §5).
//!
//! Exit codes: 0 fine, 1 the plant has errors, 2 the command could not run.

mod stats;

use plantgate_core::lang::{Files, Outcome, Severity, compile, explain};
use plantgate_core::lists::{self, Table};
use plantgate_core::model::Plant;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

const HELP: &str = "\
plantgate: a plant as a short text

Usage: plantgate <command>

Commands:
  check <path>            report what is wrong in a plant
  stats <path>            count what is in it
  tags <path> [--csv]     list its measures and states
  alarms <path> [--csv]   list its alarms
  explain <code>          what a diagnostic code means and how to fix it
  --version, --help

<path> is a .plant file or a folder of them. Long lists are cut; --all shows everything.";

/// Rows and diagnostics shown without `--all`.
const SHOWN: usize = 40;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (command, rest) = match args.split_first() {
        Some((command, rest)) => (*command, rest),
        None => ("--help", &[] as &[&str]),
    };
    let flags: &[&str] = match command {
        "check" | "stats" => &["--all"],
        "tags" | "alarms" => &["--all", "--csv"],
        _ => &[],
    };
    let (options, values): (Vec<&str>, Vec<&str>) = rest.iter().partition(|a| a.starts_with("--"));
    if let Some(unknown) = options.iter().find(|o| !flags.contains(o)) {
        return usage(&format!("'{command}' has no option '{unknown}'"));
    }
    let limit = if options.contains(&"--all") {
        usize::MAX
    } else {
        SHOWN
    };
    let csv = options.contains(&"--csv");
    match (command, values.as_slice()) {
        ("--version" | "-V", []) => print(&format!("plantgate {}\n", plantgate_core::VERSION)),
        ("--help" | "-h" | "help", _) => print(&format!("{HELP}\n")),
        ("explain", [code]) => match explain(code) {
            Some(c) => print(&format!("{} {}\n{}\n", c.code, c.title, c.text)),
            None => usage(&format!("there is no code '{code}'")),
        },
        ("check", [path]) => check(path, limit),
        ("stats", [path]) => with_plant(path, limit, |plant, files, time| {
            stats::print(plant, files, time, limit)
        }),
        ("tags", [path]) => with_plant(path, limit, |p, _, _| list(&lists::tags(p), csv, limit)),
        ("alarms", [path]) => {
            with_plant(path, limit, |p, _, _| list(&lists::alarms(p), csv, limit))
        }
        ("check" | "stats" | "tags" | "alarms", _) => usage(&format!(
            "'{command}' needs one path to a .plant file or folder"
        )),
        ("explain", _) => usage("'explain' needs one code such as P1001"),
        _ => usage(&format!("unknown command '{command}'")),
    }
}

/// Prints to stdout; a closed pipe (`plantgate tags … | head`) is not a failure.
fn print(text: &str) -> ExitCode {
    match std::io::stdout().write_all(text.as_bytes()) {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => ExitCode::from(2),
        _ => ExitCode::SUCCESS,
    }
}

fn usage(message: &str) -> ExitCode {
    eprintln!("plantgate: {message}");
    eprintln!("hint: plantgate --help");
    ExitCode::from(2)
}

fn load(path: &str) -> Result<Files, ExitCode> {
    Files::load(Path::new(path)).map_err(|e| {
        let e = e.to_string();
        let place = if e.starts_with(path) {
            String::new()
        } else {
            format!("{path}: ")
        };
        eprintln!("plantgate: {place}{e}");
        ExitCode::from(2)
    })
}

/// The diagnostics, errors before warnings when they have to be cut.
fn diagnostics(outcome: &Outcome, files: &Files, limit: usize) -> String {
    let all = &outcome.diagnostics;
    let mut shown: Vec<_> = all.iter().collect();
    if all.len() > limit {
        shown.sort_by_key(|d| d.severity == Severity::Warning);
        shown.truncate(limit);
    }
    let mut out = String::new();
    for diagnostic in &shown {
        out.push_str(&diagnostic.render(files));
        out.push('\n');
    }
    if all.len() > shown.len() {
        out.push_str(&format!("… {} more (--all)\n", all.len() - shown.len()));
    }
    out
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

fn verdict(outcome: &Outcome) -> String {
    let all = &outcome.diagnostics;
    let warnings = all.iter().filter(|d| d.severity == Severity::Warning);
    let warnings = warnings.count();
    let warned = count(warnings, "warning");
    match &outcome.plant {
        Some(plant) => format!(
            "ok: {}, {} equipment, {}, {}, {warned}\n",
            count(plant.units.len(), "unit"),
            plant.equipment.len(),
            count(plant.tags.len(), "tag"),
            count(plant.alarms.len(), "alarm"),
        ),
        None => format!(
            "failed: {}, {warned}\n",
            count(all.len() - warnings, "error")
        ),
    }
}

fn check(path: &str, limit: usize) -> ExitCode {
    let files = match load(path) {
        Ok(files) => files,
        Err(code) => return code,
    };
    let outcome = compile(&files);
    let printed = print(&(diagnostics(&outcome, &files, limit) + &verdict(&outcome)));
    if outcome.plant.is_some() {
        printed
    } else {
        ExitCode::from(1)
    }
}

/// Runs a command that needs a plant without errors. Warnings are left to `check`.
fn with_plant(
    path: &str,
    limit: usize,
    run: impl FnOnce(&Plant, &Files, std::time::Duration) -> ExitCode,
) -> ExitCode {
    let files = match load(path) {
        Ok(files) => files,
        Err(code) => return code,
    };
    let start = Instant::now();
    let outcome = compile(&files);
    let time = start.elapsed();
    match &outcome.plant {
        Some(plant) => run(plant, &files, time),
        None => {
            eprint!(
                "{}{}",
                diagnostics(&outcome, &files, limit),
                verdict(&outcome)
            );
            ExitCode::from(1)
        }
    }
}

fn list(table: &Table, csv: bool, limit: usize) -> ExitCode {
    print(&if csv {
        table.to_csv()
    } else {
        table.to_text(limit)
    })
}
