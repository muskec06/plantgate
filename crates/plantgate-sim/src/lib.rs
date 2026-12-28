// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Steps a plant through time so that its tags have plausible values without a real device.
//!
//! The physics is simplified on purpose: it shows how a plant behaves, not how to size it.
//! There is no clock and no randomness here (D-024): the same plant and the same calls give the
//! same numbers.

mod linear;
mod network;
mod params;

use network::Network;
use plantgate_core::model::{Id, Plant, Quantity, Tag};

/// Length of one step in seconds.
pub const STEP: f64 = 0.1;

/// What a person or a scenario can do to an equipment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    Stop,
    Open,
    Close,
}

/// A running plant.
#[derive(Clone, Debug)]
pub struct Simulation {
    plant: Plant,
    network: Network,
    steps: u64,
}

impl Simulation {
    pub fn new(plant: &Plant) -> Simulation {
        Simulation {
            plant: plant.clone(),
            network: Network::new(plant),
            steps: 0,
        }
    }

    /// Seconds since the start.
    pub fn time(&self) -> f64 {
        // steps per second, so that 3 steps are 0.3 and not 0.30000000000000004
        self.steps as f64 / (1.0 / STEP)
    }

    pub fn step(&mut self) {
        self.network.step(STEP);
        self.steps += 1;
    }

    /// Steps until `seconds` have passed from now.
    pub fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds / STEP).round() as u64 {
            self.step();
        }
    }

    /// Acts on an equipment. False when the equipment has nothing to start or open.
    pub fn act(&mut self, id: &Id, action: Action) -> bool {
        let active = matches!(action, Action::Start | Action::Open);
        self.network.set_active(id, active)
    }

    /// The value of a measure in its own unit; `None` when nothing in the simulation drives it.
    pub fn value(&self, tag: &Id) -> Option<f64> {
        let Tag::Measure(measure) = self.plant.tag(tag)? else {
            return None;
        };
        let owner = &measure.owner;
        let value = match measure.quantity {
            Quantity::Pressure => self.network.pressure(owner)?,
            Quantity::Flow => self.network.flow(owner)?,
            Quantity::Level => self.network.level(owner)?,
            _ => return None,
        };
        Some(params::external(value, measure.unit))
    }

    /// Litres of liquid in the plant.
    pub fn volume(&self) -> f64 {
        self.network.volume()
    }
}
