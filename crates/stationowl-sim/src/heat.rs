// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Temperatures of the liquid in tanks. What pumps put in ends as heat in the tank they draw
//! from; coolers that liquid flows through take it out again.

use crate::AMBIENT;
use crate::machine::Machine;
use crate::network::Network;
use crate::params;
use stationowl_core::model::{Id, Kind, Medium, Plant};

/// Share of a pump's electrical power that reaches the liquid as pressure.
pub const PUMP_EFFICIENCY: f64 = 0.7;
/// Heat a tank loses to the surroundings, kW per litre and kelvin.
const LOSS: f64 = 0.0002;
/// Temperature difference at which a cooler has its rated power.
const COOLER_DIFFERENCE: f64 = 30.0;

#[derive(Clone, Debug, Default)]
pub struct Heat {
    tanks: Vec<Tank>,
}

#[derive(Clone, Debug)]
struct Tank {
    point: usize,
    temperature: f64,
    /// Litres when full.
    volume: f64,
    /// kJ per litre and kelvin.
    capacity: f64,
    pumps: Vec<(usize, Id)>,
    /// Coolers that return to this tank, with their rated power in kW.
    coolers: Vec<(Id, f64)>,
}

/// kW that a pump gives to the liquid.
pub fn pump_power(network: &Network, id: &Id) -> f64 {
    let (Some((inlet, outlet)), Some(flow)) = (network.sides(id), network.flow(id)) else {
        return 0.0;
    };
    // 1 bar × 1 l/s = 0.1 kW
    ((outlet - inlet) * flow * 0.1).max(0.0)
}

impl Heat {
    pub fn new(plant: &Plant, network: &Network) -> Heat {
        let mut tanks = Vec::new();
        for (index, e) in plant.equipment.iter().enumerate() {
            let Some((point, _)) = network.points(&e.id).filter(|_| e.kind == Kind::Tank) else {
                continue;
            };
            let water = (plant.connections_of(&e.id)).any(|c| c.medium == Some(Medium::Water));
            let of_kind = |kind: Kind, outlet: bool| {
                plant.equipment.iter().enumerate().filter(move |(_, e)| {
                    let points = network.points(&e.id);
                    e.kind == kind
                        && points.is_some_and(|(a, b)| point == if outlet { b } else { a })
                })
            };
            let cooler = |(_, e): (usize, &stationowl_core::model::Equipment)| {
                (e.id.clone(), params::number(e, "cooling").unwrap_or(10.0))
            };
            tanks.push(Tank {
                point,
                temperature: Machine::new(&plant.equipment[index]).temperature,
                volume: params::number(e, "volume").unwrap_or(1000.0).max(1.0),
                capacity: if water { 4.2 } else { 1.7 },
                pumps: of_kind(Kind::Pump, false)
                    .map(|(i, e)| (i, e.id.clone()))
                    .collect(),
                coolers: of_kind(Kind::Cooler, true).map(cooler).collect(),
            });
        }
        Heat { tanks }
    }

    pub fn step(&mut self, network: &Network, machines: &[Machine], dt: f64) {
        for tank in &mut self.tanks {
            let above = tank.temperature - AMBIENT;
            let running = tank.pumps.iter().filter(|(i, _)| machines[*i].works());
            let gained: f64 = running.map(|(_, id)| pump_power(network, id)).sum();
            let flows = |id: &Id| network.flow(id).is_some_and(|f| f > 1e-6);
            let coolers = tank.coolers.iter().filter(|(id, _)| flows(id));
            let cooled: f64 = coolers
                .map(|(_, rated)| rated * above / COOLER_DIFFERENCE)
                .sum();
            let lost = LOSS * tank.volume * above;
            tank.temperature += (gained - cooled - lost) * dt / (tank.volume * tank.capacity);
        }
    }

    /// The temperature of the tank next to an element; `None` when there is none.
    pub fn temperature(&self, network: &Network, id: &Id) -> Option<f64> {
        let (inlet, outlet) = network.points(id)?;
        let tank = self
            .tanks
            .iter()
            .find(|t| t.point == inlet || t.point == outlet)?;
        Some(tank.temperature)
    }
}
