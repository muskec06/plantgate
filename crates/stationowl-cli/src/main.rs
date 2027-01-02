// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The `stationowl` command. More commands arrive with the phases (docs/PROJECT.md §5).
//!
//! Exit codes: 0 fine, 1 the plant has errors or an expectation failed, 2 the command could not run.

mod apply;
mod backup;
mod energy;
mod history;
mod mcp;
mod past;
mod plan;
mod read;
mod remote;
mod render;
mod report;
mod revisions;
mod serve;
mod service;
mod sim;
mod stats;
mod template;
mod user;
mod verify;
mod watch;

use stationowl_core::lang::{Diagnostic, Files, Origins, Outcome, Severity, compile, explain};
use stationowl_core::lists::{self, Table};
use stationowl_core::model::Plant;
use stationowl_revisions::format;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const HELP: &str = "\
stationowl: a plant as a short text

Usage: stationowl <command>

Commands:
  check <path>            report what is wrong in a plant
  review <path>           what is allowed but unwise on screens and in alarms
  verify <path> [--csv]   whether the requirements (*.req) beside the plant are met
  plan <old> <new>        what a changed model means for the running plant, and what differs
      --server <address>  instead of <old>: the plant that runs there, such as 127.0.0.1:8420
      --user <name>       who signs in there; the password is asked for
      --data <folder>     <old> and <new> are numbers of revisions there
  apply <new> --server <address> --reason <why> --user <name>
                          shows the plan and lets the server run the new model
      --back              the revision before, instead of <new>
      --yes               without asking
      --force             even if a requirement is not met
  stats <path>            count what is in it
  tags <path> [--csv]     list its measures and states
  alarms <path> [--csv]   list its alarms
  commands <path> [--csv] list what can be commanded and what holds it back; 'stationowl-command' sends
  sim <path>              simulate it and print values over time
      --scenario <file>   events and expectations; exit code 1 when one is not met
      --for <s>           how long, without a scenario (60)
      --every <s>         time between two rows
      --tags <ids>        which values, separated by commas; else those of the scenario, or the first
      --alarms            also what its alarms do
      --serve             answer on Modbus TCP like the plant's devices, and tell a broker, in real time
      --port-base <n>     first local port, one per device and then per broker (5020)
      --speed <n>         times faster than real time (1)
  read <path> [--csv]     read every value from the devices once, or hear it from their broker within
                          10 s; exit code 1 if one is not good
      --device <a>=<b>    ask address b instead of the plant's device a; can be repeated
      --authority <file>  trust only this authority (PEM) for a broker with TLS, not those of the system
      --raw <tag>         only this one: its registers, and their value in every type and order
  render <path>           write its process screens as SVG files
      --out <folder>      where (screens)
      --screen <id>       only this screen
      --lang <code>       with the plant's texts in this language; also for tags and alarms
      --at <s>            with the values after this time in the simulator
      --data <folder> --at <t>   … or as they were recorded at a time, as for 'past'
      --scenario <file>   … and with these events
      --text              print the places in grid units instead; with --at also which lines are live
      --quality           print faults, crossings and bends instead
  revisions <folder>      what was applied, by whom and why, and whether the files are unchanged
  serve [path]            collect, watch alarms, keep history and answer on 127.0.0.1
      --port <n>          where (8420)
      --data <folder>     keep history and alarm states here
      --keep <days>       how long (30); amounts of energy are kept without an end
      --period <s>        time between two readings of a device (1)
      --device <a>=<b>    ask address b instead of the plant's device a; can be repeated
      --authority <file>  trust only this authority (PEM) for a broker with TLS, not those of the system
      --simulate          ask the built-in simulator instead of the plant's devices
      --scenario <file>   … with these events
      --speed <n>         … times faster than real time (1); alarm delays stay real
      --port-base <n>     … first local port of its devices, for commands (else free ones)
  history <folder> [tag]  recorded values of a tag, or alarm events without one
      --from <t> --to <t> UTC such as 2026-12-28T14:00 (the last 24 hours)
      --points <n>        at most so many rows, each with its lowest and highest value (40)
      --csv               as CSV
      --commands          who commanded what, why it was held back and what came of it
      --check             whether the files are those that were written
  past <path> --data <folder> --at <t> [ids]   what was on and what the values were at a moment that
                          is over, local time such as 2027-01-02T06:00; ids of units, equipment or tags
      --alarms            only the alarms
      --csv               the values as CSV, or the alarms with --alarms
  energy <path> --data <folder>   who took how many kWh, what hangs on what, and what no meter
                          measured; from the folder of a server, also while it runs
      --by <how>          hour, day or month; shift or tariff; or both: day,shift (else a sum)
      --of <ids>          only these units or equipment, separated by commas
      --from <t> --to <t> local time such as 2027-01-02T06:00 (the beginning of the month until now)
      --csv               as CSV
  report <path> --data <folder> [name]   a report of the plant for a day or month that is over;
                          without a name which ones there are
      --of <date>         the one that holds this day, such as 2027-01-02 (the last one)
      --csv               as CSV, one figure a row
  service <path> --data <folder> [id]   what has to be done on the machines and how much is used up,
                          what is due first; with an id also what was written down for it
      --done --by <name>  writes down that it was done: with --at <date> (now), --hours <n> of the
                          counter and --note <text>
      --take-back <entry> --by <name>   an entry that was wrong
      --csv               as CSV, one limit a row
  backup <data> <file>    everything of a --data folder in one new tar file; a server may go on
      --plant <path>      with the texts of the plant
  restore <file> <folder> puts it into a new folder after a look at every hash
      --check             only the look; no folder
  user add <folder> <name> <role>   let somebody sign in to a server with this --data folder;
                          the role is view, operate or admin, the password is read from the input
  user remove <folder> <name>, user list <folder>
  mcp <folder>            the commands that only look, as tools for an agent (Model Context Protocol)
      --server <address>  also what runs there; with --user <name> its role must be view and
                          the password stands in STATIONOWL_PASSWORD
  card                    the whole language on one page, for a person or an agent
  template [name]         models of usual devices to copy beside a plant: meter, relay, transformer, drive
      --manual            what its values mean and what goes wrong most
  explain <code>          what a diagnostic code means and how to fix it
  --version, --help

<path> is a .plant file or a folder of them. Long lists are cut; --all shows everything.";

/// Rows and diagnostics shown without `--all`.
const SHOWN: usize = 40;

/// Options without a value.
const SWITCHES: [&str; 14] = [
    "--done",
    "--check",
    "--commands",
    "--back",
    "--yes",
    "--force",
    "--all",
    "--alarms",
    "--csv",
    "--serve",
    "--simulate",
    "--text",
    "--quality",
    "--manual",
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (command, rest) = match args.split_first() {
        Some((command, rest)) => (*command, rest),
        None => ("--help", &[] as &[&str]),
    };
    // also behind a command: stationowl sim --help
    if command != "explain" && rest.iter().any(|arg| matches!(*arg, "--help" | "-h")) {
        return print(&format!("{HELP}\n"));
    }
    let flags: &[&str] = match command {
        "check" | "stats" | "review" => &["--all"],
        "plan" => &["--all", "--csv", "--server", "--user", "--data"],
        "mcp" => &["--server", "--user"],
        "revisions" => &["--all", "--csv"],
        "backup" => &["--plant"],
        "restore" => &["--check"],
        "apply" => &[
            "--all", "--back", "--yes", "--force", "--server", "--user", "--reason",
        ],
        "verify" => &["--csv"],
        "template" => &["--manual"],
        "tags" | "alarms" => &["--all", "--csv", "--lang"],
        "commands" => &["--all", "--csv"],
        "sim" => &[
            "--csv",
            "--alarms",
            "--serve",
            "--scenario",
            "--for",
            "--every",
            "--tags",
            "--port-base",
            "--speed",
        ],
        "read" => &["--all", "--csv", "--device", "--authority", "--raw"],
        "serve" => &[
            "--simulate",
            "--port",
            "--data",
            "--keep",
            "--period",
            "--device",
            "--authority",
            "--scenario",
            "--speed",
            "--port-base",
        ],
        "energy" => &["--data", "--from", "--to", "--by", "--of", "--csv", "--all"],
        "report" => &["--data", "--of", "--csv", "--all"],
        "past" => &["--data", "--at", "--alarms", "--csv", "--all"],
        "service" => &[
            "--data",
            "--done",
            "--take-back",
            "--by",
            "--at",
            "--hours",
            "--note",
            "--csv",
            "--all",
        ],
        "history" => &[
            "--all",
            "--csv",
            "--check",
            "--commands",
            "--from",
            "--to",
            "--points",
        ],
        "render" => &[
            "--lang",
            "--text",
            "--quality",
            "--screen",
            "--out",
            "--data",
            "--at",
            "--scenario",
        ],
        _ => &[],
    };
    let (mut options, mut values, mut settings) = (Vec::new(), Vec::new(), Vec::new());
    let mut rest = rest.iter().copied();
    while let Some(arg) = rest.next() {
        if !arg.starts_with("--") {
            values.push(arg);
        } else if flags.contains(&arg) && !SWITCHES.contains(&arg) {
            match rest.next() {
                Some(value) => settings.push((arg, value)),
                None => return usage(&format!("'{arg}' needs a value")),
            }
        } else {
            options.push(arg);
        }
    }
    if let Some(unknown) = options.iter().find(|o| !flags.contains(o)) {
        return usage(&format!("'{command}' has no option '{unknown}'"));
    }
    let limit = if options.contains(&"--all") {
        usize::MAX
    } else {
        SHOWN
    };
    let language = settings.iter().find(|(name, _)| *name == "--lang");
    let language = language.map(|(_, language)| *language);
    let csv = options.contains(&"--csv");
    let serve = options.contains(&"--serve");
    let data = match (command, values.as_slice()) {
        ("history" | "revisions" | "backup", [data, ..]) | ("user", [_, data, ..]) => Some(*data),
        ("serve" | "plan" | "energy" | "report" | "service" | "past" | "render", _) => {
            let given = settings.iter().rev().find(|(name, _)| *name == "--data");
            given.map(|(_, data)| *data)
        }
        _ => None,
    };
    if let Some(data) = data
        && let Err(e) = format::known(Path::new(data))
    {
        return usage(&e.to_string());
    }
    match (command, values.as_slice()) {
        ("--version" | "-V", []) => print(&format!("stationowl {}\n", stationowl_core::VERSION)),
        ("--help" | "-h" | "help", _) => print(&format!("{HELP}\n")),
        ("card", []) => print(include_str!("../../../docs/CARD.md")),
        ("template", names) => template::template(names, options.contains(&"--manual")),
        ("card", _) => usage("'card' stands alone"),
        ("explain", [code]) => match explain(code) {
            Some(c) => print(&format!("{} {}\n{}\n", c.code, c.title, c.text)),
            None => usage(&format!("there is no code '{code}'")),
        },
        ("check", [path]) => check(path, limit),
        ("verify", [path]) => with_plant(path, limit, |p, _, _| verify::verify(p, path, csv)),
        ("plan", paths) => plan(paths, &settings, csv, limit),
        ("review", [path]) => review(path, limit),
        ("stats", [path]) => with_plant(path, limit, |plant, files, time| {
            stats::print(plant, files, time, limit)
        }),
        ("tags", [path]) => with_plant(path, limit, |p, _, _| {
            in_language(p, language, |p| list(&lists::tags(p), csv, limit))
        }),
        ("alarms", [path]) => with_plant(path, limit, |p, _, _| {
            in_language(p, language, |p| list(&lists::alarms(p), csv, limit))
        }),
        ("commands", [path]) => {
            with_plant(path, limit, |p, _, _| list(&lists::commands(p), csv, limit))
        }
        ("sim", [path]) => with_plant(path, limit, |plant, _, _| {
            sim::sim(plant, &settings, csv, serve, options.contains(&"--alarms"))
        }),
        ("read", [path]) => with_plant(path, limit, |plant, _, _| {
            match settings.iter().find(|(key, _)| *key == "--raw") {
                Some((_, tag)) => read::raw(plant, &settings, tag),
                None => read::read(plant, &settings, csv, limit),
            }
        }),
        ("serve", paths @ ([] | [_])) => {
            watch::watch(paths, &settings, options.contains(&"--simulate"))
        }
        ("apply", paths) => {
            let has = |name| options.contains(&name);
            let how = apply::How {
                back: has("--back"),
                yes: has("--yes"),
                force: has("--force"),
            };
            apply::apply(paths, &settings, &how, limit)
        }
        ("mcp", [folder]) => mcp::mcp(folder, &settings),
        ("mcp", _) => usage("'mcp' needs the folder that an agent may look at"),
        ("user", words) => user::user(words),
        ("revisions", [folder]) => revisions::list(folder, csv, limit),
        ("revisions", _) => usage("'revisions' needs the --data folder of a server"),
        ("backup", [data, file]) => {
            let plant = settings.first().map(|(_, plant)| *plant);
            backup::backup(data, file, plant)
        }
        ("backup", _) => usage("'backup' needs the --data folder of a server and a new file"),
        ("restore", [file]) if options.contains(&"--check") => backup::restore(file, None),
        ("restore", [file, folder]) if options.is_empty() => backup::restore(file, Some(folder)),
        ("restore", _) => usage("'restore' needs a backup and a new folder, or --check"),
        ("report", [path]) => with_plant(path, limit, |plant, _, _| {
            report::report(plant, None, &settings, csv, limit)
        }),
        ("report", [path, name]) => with_plant(path, limit, |plant, _, _| {
            report::report(plant, Some(name), &settings, csv, limit)
        }),
        ("service", [path, id @ ..]) if id.len() < 2 => with_plant(path, limit, |plant, _, _| {
            let how = (options.contains(&"--done"), csv);
            service::service(plant, id.first().copied(), &settings, how, limit)
        }),
        ("past", [path, ids @ ..]) if ids.len() < 2 => with_plant(path, limit, |plant, _, _| {
            let how = (options.contains(&"--alarms"), csv);
            past::past(plant, ids.first().copied(), &settings, how, limit)
        }),
        ("energy", [path]) => with_plant(path, limit, |plant, _, _| {
            energy::energy(plant, &settings, csv, limit)
        }),
        ("history", [folder]) if options.contains(&"--check") => revisions::check(folder),
        ("history", [folder]) if options.contains(&"--commands") => {
            history::commands(folder, &settings, csv, limit)
        }
        ("history", [folder]) => history::events(folder, &settings, csv, limit),
        ("history", [folder, tag]) => history::values(folder, tag, &settings, csv, limit),
        ("render", [path]) => with_plant(path, limit, |plant, _, _| {
            let output = match (options.contains(&"--text"), options.contains(&"--quality")) {
                (true, _) => render::Output::Text,
                (_, true) => render::Output::Quality,
                _ => render::Output::Svg,
            };
            in_language(plant, language, |shown| {
                render::render(plant, shown, language, &settings, &output)
            })
        }),
        (
            "check" | "review" | "verify" | "stats" | "tags" | "alarms" | "commands" | "sim"
            | "read" | "render" | "serve" | "energy" | "report" | "service" | "past",
            _,
        ) => usage(&format!(
            "'{command}' needs one path to a .plant file or folder"
        )),
        ("history", _) => usage("'history' needs a folder and, for values, a tag"),
        ("explain", _) => usage("'explain' needs one code such as P1001"),
        _ => usage(&format!("unknown command '{command}'")),
    }
}

/// Writes to stdout. False when that failed; a closed pipe (`stationowl tags … | head`) is fine.
fn write(text: &str) -> bool {
    match std::io::stdout().write_all(text.as_bytes()) {
        Err(e) => e.kind() == std::io::ErrorKind::BrokenPipe,
        Ok(()) => true,
    }
}

fn print(text: &str) -> ExitCode {
    ExitCode::from(if write(text) { 0 } else { 2 })
}

/// The same in the middle of something that ends when nobody can read it.
fn tell(text: &str) -> Result<(), ExitCode> {
    if write(text) {
        Ok(())
    } else {
        Err(ExitCode::from(2))
    }
}

fn usage(message: &str) -> ExitCode {
    eprintln!("stationowl: {message}");
    eprintln!("hint: stationowl --help");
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
        eprintln!("stationowl: {place}{e}");
        ExitCode::from(2)
    })
}

/// The diagnostics, errors before warnings when they have to be cut.
fn diagnostics(all: &[Diagnostic], files: &Files, limit: usize) -> String {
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

/// Where the files of a plant are, from the path that names them.
fn folder(path: &Path) -> PathBuf {
    if path.is_dir() {
        return path.to_path_buf();
    }
    match path.parent() {
        // a name alone: where we are
        Some(parent) if parent.as_os_str().is_empty() => PathBuf::from("."),
        Some(parent) => parent.to_path_buf(),
        None => path.to_path_buf(),
    }
}

/// A plant without errors, and where it was written.
struct Checked {
    files: Files,
    plant: Plant,
    origins: Origins,
}

impl Checked {
    fn open(path: &str, limit: usize) -> Result<Checked, ExitCode> {
        Checked::read(load(path)?, limit)
    }

    fn read(files: Files, limit: usize) -> Result<Checked, ExitCode> {
        let mut outcome = compile(&files);
        match outcome.plant.take() {
            Some(plant) => Ok(Checked {
                files,
                plant,
                origins: outcome.origins,
            }),
            None => {
                eprint!(
                    "{}{}",
                    diagnostics(&outcome.diagnostics, &files, limit),
                    verdict(&outcome)
                );
                Err(ExitCode::from(1))
            }
        }
    }

    /// What a review says.
    fn findings(&self) -> Vec<Diagnostic> {
        let screens = stationowl_layout::screens(&self.plant);
        let values = |s| stationowl_layout::scene(s).values.len();
        let screens: Vec<_> = screens.iter().map(|s| (s.id.clone(), values(s))).collect();
        // a text by itself, such as one of a server, has no folder
        let folder = Path::new(self.files.name(0)).parent();
        let photos = self.plant.equipment.iter().filter_map(|e| {
            let fault = stationowl_web::photo::read(folder?, e.photo()?).err()?;
            Some((e.id.clone(), fault))
        });
        let photos: Vec<_> = photos.collect();
        stationowl_core::lang::review(&self.plant, &self.origins, &screens, &photos)
    }
}

/// Two models, or a model and the one that a server runs.
fn plan(paths: &[&str], settings: &[(&str, &str)], csv: bool, limit: usize) -> ExitCode {
    let setting = |name| settings.iter().find(|(n, _)| *n == name).map(|(_, v)| *v);
    let (server, user) = (setting("--server"), setting("--user"));
    let data = setting("--data");
    let done = match (paths, server) {
        ([old, new], None) if data.is_some() && user.is_none() => {
            let folder = data.unwrap_or_default();
            revisions::open(folder, old, limit).and_then(|old| {
                let now = revisions::open(folder, new, limit)?;
                plan::plan(&old, &now, None, None, csv, limit)
            })
        }
        ([old, new], None) if user.is_none() => Checked::open(old, limit).and_then(|old| {
            let now = Checked::open(new, limit)?;
            plan::plan(&old, &now, Some(new), None, csv, limit)
        }),
        // the new model first: nobody types a password for one with mistakes
        ([new], Some(server)) if data.is_none() => Checked::open(new, limit).and_then(|now| {
            let ask = || {
                let password = || stationowl_users::ask(false);
                remote::Server::open(server, user, password)?.running()
            };
            let running = ask().map_err(|e| usage(&format!("{server}: {e}")))?;
            let old = Checked::read(Files::single(server, &running.model), limit)?;
            plan::plan(&old, &now, Some(new), Some(&running), csv, limit)
        }),
        _ => Err(usage(
            "plan <old> <new> (with --data <folder>: two revisions), or plan <new> --server <address>",
        )),
    };
    done.map_or_else(|code| code, |_| ExitCode::SUCCESS)
}

/// What is allowed but unwise; exit code 1 when something is found.
fn review(path: &str, limit: usize) -> ExitCode {
    let checked = match Checked::open(path, limit) {
        Ok(checked) => checked,
        Err(code) => return code,
    };
    let found = checked.findings();
    let allowed = match checked.plant.allowed.len() {
        0 => String::new(),
        n => format!(", {n} allowed"),
    };
    let last = format!("review: {}{allowed}\n", count(found.len(), "finding"));
    let printed = print(&(diagnostics(&found, &checked.files, limit) + &last));
    if found.is_empty() {
        printed
    } else {
        ExitCode::from(1)
    }
}

fn check(path: &str, limit: usize) -> ExitCode {
    let files = match load(path) {
        Ok(files) => files,
        Err(code) => return code,
    };
    let outcome = compile(&files);
    let printed = print(&(diagnostics(&outcome.diagnostics, &files, limit) + &verdict(&outcome)));
    if outcome.plant.is_some() {
        printed
    } else {
        ExitCode::from(1)
    }
}

/// Runs a command that needs a plant without errors. Warnings are left to `check`.
#[expect(
    clippy::disallowed_methods,
    reason = "people are told how long it took"
)]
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
                diagnostics(&outcome.diagnostics, &files, limit),
                verdict(&outcome)
            );
            ExitCode::from(1)
        }
    }
}

/// Runs with the texts of the plant in a language it is written in.
fn in_language(
    plant: &Plant,
    language: Option<&str>,
    run: impl FnOnce(&Plant) -> ExitCode,
) -> ExitCode {
    match language {
        None => run(plant),
        Some(code) if plant.texts.contains_key(code) => run(&plant.in_language(code)),
        Some(code) => {
            let known: Vec<_> = plant.texts.keys().map(String::as_str).collect();
            usage(&format!(
                "this plant has no texts in '{code}'; it has: {}",
                known.join(", ")
            ))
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
