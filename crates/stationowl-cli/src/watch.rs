// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl serve`: the running plant.

use crate::read::addresses;
use crate::serve::{Lab, Served};
use crate::sim::read_scenario;
use crate::{Checked, SHOWN, count, folder, load, usage, write};
use stationowl_core::lang::Files;
use stationowl_core::lang::scenario::Scenario;
use stationowl_core::model::Plant;
use stationowl_revisions::door;
use stationowl_runtime::{Addresses, Options, Runtime};
use stationowl_sim::Simulation;
use stationowl_web::{Model, Prepare, Prepared};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

/// Runs until the process is ended. Once a plant was changed with `stationowl apply`, the last
/// revision in the data folder runs, also after a restart (D-053).
pub fn watch(paths: &[&str], settings: &[(&str, &str)], simulate: bool) -> ExitCode {
    let data = settings.iter().rev().find(|(name, _)| *name == "--data");
    let last = data.map(|(_, data)| (data, stationowl_revisions::last(Path::new(data))));
    let (files, revision) = match (paths, last) {
        (_, Some((data, Err(e)))) => return usage(&format!("{data}: {e}")),
        (_, Some((data, Ok(Some(last))))) => {
            let number = last.number;
            // the plant must come up again, whatever its files have become
            let other = paths.first().filter(|path| {
                Files::load(Path::new(path)).map_or(true, |files| files.joined() != last.text)
            });
            if let Some(path) = other {
                eprintln!("stationowl: revision {number} of {data} runs; {path} is different");
                eprintln!("hint: stationowl apply {path} --server <address> --reason <why>");
            }
            (
                Files::single(&format!("revision {number}"), &last.text),
                number,
            )
        }
        ([path], _) => match load(path) {
            Ok(files) => (files, 0),
            Err(code) => return code,
        },
        _ => return usage("'serve' needs a path, or a --data folder with an applied plant"),
    };
    let checked = match Checked::read(files, SHOWN) {
        Ok(checked) => checked,
        Err(code) => return code,
    };
    let model = Model {
        // an applied text is kept as it is: its id is its name
        text: match revision {
            0 => checked.files.joined(),
            _ => checked.files.iter().map(|(_, text)| text).collect(),
        },
        revision,
        simulated: simulate,
        folder: paths.first().map(|path| folder(Path::new(path))),
    };
    match prepare(&checked.plant, settings, simulate) {
        Err(code) => code,
        Ok(plan) => run(&checked.plant, model, plan),
    }
}

struct Plan {
    port: u16,
    options: Options,
    /// The simulated devices, what happens to them and how fast.
    simulated: Option<(Simulation, Served, Scenario, u32)>,
}

fn prepare(plant: &Plant, settings: &[(&str, &str)], simulate: bool) -> Result<Plan, ExitCode> {
    let setting = |key: &str| {
        settings
            .iter()
            .rev()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| *v)
    };
    let whole = |key: &str, default: u32, least: u32, most: u32| match setting(key).map(str::parse)
    {
        None => Ok(default),
        Some(Ok(n)) if (least..=most).contains(&n) => Ok(n),
        Some(_) => Err(usage(&format!(
            "'{key}' takes a whole number from {least} to {most}"
        ))),
    };
    let port = whole("--port", 8420, 0, 65_535)? as u16;
    let keep = whole("--keep", 30, 1, 36_500)?;
    let speed = whole("--speed", 1, 1, 1000)?;
    let period = match setting("--period").map(str::parse::<f64>) {
        None => 1.0,
        Some(Ok(n)) if (0.1..=3600.0).contains(&n) => n,
        Some(_) => return Err(usage("'--period' takes seconds from 0.1 to 3600")),
    };
    if plant.sources.is_empty() {
        return Err(usage(
            "this plant has no source, so there is nothing to collect",
        ));
    }
    let mut options = Options {
        addresses: addresses(plant, settings)?,
        period: Duration::from_secs_f64(period),
        data: setting("--data").map(PathBuf::from),
        keep,
        speed: 1,
    };
    let mut simulated = None;
    if simulate {
        if options.addresses != Addresses::new() {
            return Err(usage(
                "'--device' and '--authority' do not go with '--simulate'",
            ));
        }
        let scenario = match setting("--scenario") {
            None => Scenario::default(),
            Some(path) => read_scenario(plant, path)?.1,
        };
        let first = match setting("--port-base") {
            None => None,
            Some(_) => Some(whole("--port-base", 0, 1, 65_535)? as u16),
        };
        let simulation = Simulation::new(plant);
        let served = Served::open(plant, &simulation, first)?;
        options.addresses = served.addresses();
        options.speed = speed;
        simulated = Some((simulation, served, scenario, speed));
    } else if ["--scenario", "--speed", "--port-base"]
        .iter()
        .any(|key| setting(key).is_some())
    {
        return Err(usage(
            "'--scenario', '--speed' and '--port-base' need --simulate",
        ));
    }
    Ok(Plan {
        port,
        options,
        simulated,
    })
}

/// Says which passwords anybody on the way could read.
fn warn(plant: &Plant, addresses: &Addresses) {
    for text in stationowl_runtime::unprotected(plant, addresses) {
        eprintln!("stationowl: {text}");
    }
}

fn run(plant: &Plant, model: Model, plan: Plan) -> ExitCode {
    let data = plan
        .options
        .data
        .as_ref()
        .map_or(String::new(), |d| format!("{}: ", d.display()));
    let runtime = match Runtime::start(plant.clone(), &plan.options) {
        Ok(runtime) => runtime,
        Err(e) => return usage(&format!("{data}{e}")),
    };
    let revision = match model.revision {
        0 => String::new(),
        n => format!(", revision {n}"),
    };
    // the commander finds the simulator by it, and a server without one takes it away
    if let Some(folder) = &plan.options.data {
        let devices = plan
            .simulated
            .as_ref()
            .map(|_| plan.options.addresses.iter());
        if let Err(e) = door::simulate(folder, devices) {
            return usage(&format!("{data}{e}"));
        }
    }
    warn(plant, &plan.options.addresses);
    let lab = plan.simulated.map(|(simulation, served, scenario, speed)| {
        (
            Lab::new(served, plan.options.data.clone()),
            simulation,
            scenario,
            speed,
        )
    });
    let given = plan.options.addresses;
    let devices: Prepare = match &lab {
        Some((lab, ..)) => {
            let lab = lab.clone();
            Box::new(move |plant| lab.prepare(plant))
        }
        // an address that was given for a device is good for that device only
        None => Box::new(move |plant| {
            warn(plant, &given);
            Ok(Prepared {
                addresses: given.clone(),
                done: Box::new(|| ()),
            })
        }),
    };
    let server = match stationowl_web::serve(runtime, model, devices, plan.port) {
        Ok(server) => server,
        Err(e) => {
            return usage(&format!(
                "cannot listen on 127.0.0.1:{}: {e}; another --port may be free",
                plan.port
            ));
        }
    };
    let what = if lab.is_some() {
        "simulated"
    } else {
        "collected"
    };
    let tags = count(plant.tags.len(), "tag");
    write(&format!(
        "http://{} ({tags}, {what}{revision})\n",
        server.address()
    ));
    match lab {
        Some((lab, simulation, scenario, speed)) => lab.drive(simulation, scenario, speed),
        None => loop {
            std::thread::park();
        },
    }
    drop(server);
    ExitCode::SUCCESS
}
