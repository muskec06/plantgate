// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl render`: the process screens.

use crate::{load, past, print, usage};
use stationowl_core::lang::scenario;
use stationowl_core::model::Plant;
use stationowl_layout::{Screen, quality, scene, screens};
use stationowl_sim::{Run, STEP, Simulation};
use stationowl_svg::{Live, svg, voltage_text};
use stationowl_web::drawing;
use std::path::Path;
use std::process::ExitCode;

/// What to do with each screen.
pub enum Output {
    Text,
    Quality,
    Svg,
}

/// `shown` is the plant in the language of the screens.
pub fn render(
    plant: &Plant,
    shown: &Plant,
    language: Option<&str>,
    settings: &[(&str, &str)],
    output: &Output,
) -> ExitCode {
    let setting = |key: &str| settings.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    let values = || match setting("--data") {
        None => moment(plant, setting("--at"), setting("--scenario")),
        Some(_) if setting("--scenario").is_some() => {
            Err(usage("--data and --scenario do not go together"))
        }
        Some(folder) => {
            let at = setting("--at");
            let at = at.ok_or_else(|| usage("'--data' needs --at 2027-01-02T06:00"))?;
            let moment = past::moment(plant, folder, at)?;
            if !moment.seen {
                eprintln!("nobody was looking at this moment: no value is known");
            }
            Ok(drawing(plant, &moment.readings, &moment.alarms, ""))
        }
    };
    let mut chosen = screens(shown);
    if let Some(id) = setting("--screen") {
        chosen.retain(|s| s.id == id);
        if chosen.is_empty() {
            return usage(&format!("there is no screen '{id}'"));
        }
    }
    match output {
        Output::Text => {
            let live = match values() {
                Ok(live) => live,
                Err(code) => return code,
            };
            let text = |screen| {
                let scene = scene(screen);
                scene.to_text() + &voltage_text(&scene, &live)
            };
            let texts: Vec<String> = chosen.iter().map(text).collect();
            print(&texts.join("\n"))
        }
        Output::Quality => {
            let mut out = String::new();
            let mut faults = 0;
            for screen in &chosen {
                let quality = quality(&scene(screen));
                out.push_str(&format!("{}: {quality}\n", screen.id));
                for line in quality.faults.iter().chain(&quality.cut) {
                    out.push_str(&format!("  {line}\n"));
                }
                faults += quality.faults.len();
            }
            let printed = print(&out);
            if faults > 0 {
                ExitCode::from(1)
            } else {
                printed
            }
        }
        Output::Svg => {
            let live = match values() {
                Ok(live) => live,
                Err(code) => return code,
            };
            let live = language.map_or(live.clone(), |code| live.in_language(plant, code));
            files(
                &chosen,
                &live,
                Path::new(setting("--out").unwrap_or("screens")),
            )
        }
    }
}

/// The values after some time in the simulator; none without a time.
fn moment(plant: &Plant, at: Option<&str>, path: Option<&str>) -> Result<Live, ExitCode> {
    let Some(at) = at else {
        return match path {
            Some(_) => Err(usage("'--scenario' needs --at")),
            None => Ok(Live::default()),
        };
    };
    let seconds = match at.parse::<f64>() {
        Ok(n) if n.is_finite() && n >= 0.0 => n,
        _ => return Err(usage("'--at' takes a number of seconds")),
    };
    let mut simulation = Simulation::new(plant);
    match path {
        None => simulation.run(seconds),
        Some(path) => {
            let files = load(path)?;
            let scenario = scenario::parse(&files, plant).map_err(|diagnostics| {
                for diagnostic in &diagnostics {
                    eprintln!("{}", diagnostic.render(&files));
                }
                ExitCode::from(1)
            })?;
            let mut run = Run::new(&scenario, &[], seconds.max(STEP));
            while simulation.time() < seconds && run.moment(&mut simulation) {}
            // the scenario may be over before
            simulation.run((seconds - simulation.time()).max(0.0));
        }
    }
    Ok(Live::new(plant, |tag| simulation.value(tag)))
}

/// Writes `HPU.svg`, and `GEN-HPU.svg` for a unit in a unit (names have no dash).
fn files(screens: &[Screen], live: &Live, folder: &Path) -> ExitCode {
    let fail = |e: std::io::Error| usage(&format!("{}: {e}", folder.display()));
    if let Err(e) = std::fs::create_dir_all(folder) {
        return fail(e);
    }
    for screen in screens {
        let path = folder.join(format!("{}.svg", screen.id.replace('/', "-")));
        if let Err(e) = std::fs::write(&path, svg(&scene(screen), live)) {
            return fail(e);
        }
    }
    let count = crate::count(screens.len(), "screen");
    print(&format!("ok: {count} in {}\n", folder.display()))
}
