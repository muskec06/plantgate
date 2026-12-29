// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Automatic starting and stopping, standing for the plant's own controller. It comes from the
//! properties `control`, `start`, `stop` and `mode` (docs/LANGUAGE.md "Simulation").

use crate::machine::Machine;
use crate::params;
use stationowl_core::model::{Id, Kind, Plant};

/// Each further standby pump starts when the value is this share of the band beyond the last
/// starting point.
const STANDBY_STEP: f64 = 0.25;

/// Equipment that works together on one measure, or on one line.
#[derive(Clone, Debug)]
pub struct Group {
    control: Option<Control>,
    /// Indices of the equipment, first choice first.
    pub members: Vec<Member>,
}

#[derive(Clone, Debug)]
pub struct Member {
    pub machine: usize,
    standby: bool,
}

#[derive(Clone, Debug)]
struct Control {
    measure: Id,
    start: f64,
    stop: f64,
    /// Members wanted now.
    wanted: usize,
}

/// Collects the groups; `mode manual` and equipment without `control` or `mode` stay out.
pub fn groups(plant: &Plant) -> Vec<Group> {
    let mut groups: Vec<(String, Group)> = Vec::new();
    for (machine, e) in plant.equipment.iter().enumerate() {
        let mode = params::word(e, "mode");
        if !matches!(e.kind, Kind::Pump | Kind::Valve) || mode == Some("manual") {
            continue;
        }
        let limits = params::raw(e, "start").zip(params::raw(e, "stop"));
        let measure = params::word(e, "control").and_then(|w| Id::parse(w).ok());
        let control = measure.zip(limits).map(|(measure, (start, stop))| Control {
            measure,
            start,
            stop,
            wanted: 0,
        });
        let standby = mode == Some("duty-standby");
        if control.is_none() && !standby {
            continue;
        }
        let key = match &control {
            Some(c) => format!("{} {} {}", c.measure, c.start, c.stop),
            None => {
                let ends = plant
                    .connections
                    .iter()
                    .filter(|c| c.directed && c.from == e.id);
                ends.map(|c| c.to.to_string()).collect::<Vec<_>>().join(" ")
            }
        };
        let member = Member { machine, standby };
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, group)) => group.members.push(member),
            None => groups.push((
                key,
                Group {
                    control,
                    members: vec![member],
                },
            )),
        }
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

impl Group {
    /// Decides which members run.
    pub fn step(&mut self, machines: &mut [Machine], value: impl Fn(&Id) -> Option<f64>) {
        let wanted = match &mut self.control {
            Some(control) => {
                if let Some(value) = value(&control.measure) {
                    control.update(value, self.members.len());
                }
                control.wanted
            }
            None => 1,
        };
        let mut standby = wanted;
        for member in &self.members {
            let machine = &mut machines[member.machine];
            if machine.manual {
                // a pump started by hand does the work of one
                standby = standby.saturating_sub(usize::from(machine.works()));
                continue;
            }
            if !member.standby {
                machine.active = wanted > 0;
                continue;
            }
            machine.active = standby > 0 && !machine.fault;
            standby -= usize::from(machine.active);
        }
    }
}

impl Control {
    fn update(&mut self, value: f64, members: usize) {
        // below start for filling, above it for emptying or cooling
        let band = self.stop - self.start;
        let progress = (value - self.start) / band;
        if progress >= 1.0 {
            self.wanted = 0;
        } else if progress < 0.0 {
            let steps = 1 + (-progress / STANDBY_STEP) as usize;
            self.wanted = self.wanted.max(steps.min(members));
        }
    }
}
