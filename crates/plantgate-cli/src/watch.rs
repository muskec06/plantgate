// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `plantgate serve`: the running plant.

use crate::read::addresses;
use crate::serve::Served;
use crate::sim::read_scenario;
use crate::{count, usage, write};
use plantgate_core::lang::Files;
use plantgate_core::lang::scenario::Scenario;
use plantgate_core::model::Plant;
use plantgate_runtime::{Options, Runtime};
use plantgate_sim::Simulation;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

/// Runs until the process is ended.
pub fn watch(plant: &Plant, files: &Files, settings: &[(&str, &str)], simulate: bool) -> ExitCode {
    match prepare(plant, settings, simulate) {
        Err(code) => code,
        Ok(plan) => run(plant, files.joined(), plan),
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
    };
    let mut simulated = None;
    if simulate {
        if !options.addresses.is_empty() {
            return Err(usage("'--device' and '--simulate' do not go together"));
        }
        let scenario = match setting("--scenario") {
            None => Scenario::default(),
            Some(path) => read_scenario(plant, path)?.1,
        };
        let simulation = Simulation::new(plant);
        let served = Served::open(plant, &simulation, None)?;
        options.addresses = served.addresses();
        simulated = Some((simulation, served, scenario, speed));
    } else if setting("--scenario").or(setting("--speed")).is_some() {
        return Err(usage("'--scenario' and '--speed' need --simulate"));
    }
    Ok(Plan {
        port,
        options,
        simulated,
    })
}

fn run(plant: &Plant, model: String, plan: Plan) -> ExitCode {
    let data = plan
        .options
        .data
        .as_ref()
        .map_or(String::new(), |d| format!("{}: ", d.display()));
    let runtime = match Runtime::start(plant.clone(), &plan.options) {
        Ok(runtime) => Arc::new(runtime),
        Err(e) => return usage(&format!("{data}{e}")),
    };
    let server = match plantgate_web::serve(runtime, model, plan.port) {
        Ok(server) => server,
        Err(e) => return usage(&format!("cannot listen on 127.0.0.1:{}: {e}", plan.port)),
    };
    let what = if plan.simulated.is_some() {
        "simulated"
    } else {
        "collected"
    };
    let tags = count(plant.tags.len(), "tag");
    write(&format!("http://{} ({tags}, {what})\n", server.address()));
    match plan.simulated {
        Some((mut simulation, served, scenario, speed)) => {
            served.drive_on(&mut simulation, scenario, speed);
        }
        None => loop {
            std::thread::park();
        },
    }
    drop(server);
    ExitCode::SUCCESS
}
