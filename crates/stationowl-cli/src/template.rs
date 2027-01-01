// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl template`: models of usual devices, to be copied beside a plant. They are copies on
//! purpose (D-117): the registers of a device have to be written there, and a plant that runs does
//! not change because this program does.

use crate::{print, usage};
use std::process::ExitCode;

struct Device {
    name: &'static str,
    about: &'static str,
    plant: &'static str,
    manual: &'static str,
}

macro_rules! devices {
    ($(($name:literal, $about:literal)),* $(,)?) => {
        &[$(Device {
            name: $name,
            about: $about,
            plant: include_str!(concat!("../../../templates/", $name, ".plant")),
            manual: include_str!(concat!("../../../templates/", $name, ".md")),
        }),*]
    };
}

const DEVICES: &[Device] = devices![
    (
        "energy-meter",
        "voltages, currents, power, energy, distortion"
    ),
    (
        "feeder-relay",
        "a breaker with its position, protection and currents"
    ),
    (
        "transformer-monitor",
        "a transformer with its temperatures and gas relay"
    ),
    ("drive", "a frequency converter with its state and motor"),
];

pub fn template(names: &[&str], manual: bool) -> ExitCode {
    match names {
        [] if manual => usage("'--manual' needs the name of a template"),
        [] => {
            let line = |d: &Device| format!("{:<20} {}\n", d.name, d.about);
            let all: String = DEVICES.iter().map(line).collect();
            print(&format!(
                "{all}copy one beside your plant: stationowl template drive > drive.plant\n"
            ))
        }
        [name] => match DEVICES.iter().find(|d| d.name == *name) {
            Some(device) if manual => print(device.manual),
            Some(device) => print(device.plant),
            None => {
                let all: Vec<&str> = DEVICES.iter().map(|d| d.name).collect();
                usage(&format!(
                    "there is no template '{name}', only {}",
                    all.join(", ")
                ))
            }
        },
        _ => usage("'template' takes one name"),
    }
}
