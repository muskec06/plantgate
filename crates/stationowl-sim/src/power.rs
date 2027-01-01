// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The electrical side without loads, for those see [`crate::supply`]: inverters and generators feed, power adds up along the connections,
//! and an element without an outgoing connection stands for the grid behind it.

use crate::machine::Machine;
use crate::supply::Supply;
use stationowl_core::model::{Connection, Id, Kind, Medium, Plant};
use std::collections::HashMap;

/// Share of the rated power a generator gives.
pub const GENERATOR_LOAD: f64 = 0.8;
/// Irradiance at which an inverter gives its rated power, W/m2.
pub const FULL_SUN: f64 = 1000.0;

#[derive(Clone, Debug, Default)]
pub struct Grid {
    /// Networks with loads; the rest here knows nothing of them.
    supply: Supply,
    /// Sources before what they feed.
    places: Vec<Place>,
    index: HashMap<Id, usize>,
}

#[derive(Clone, Debug)]
struct Place {
    machine: Option<usize>,
    /// Places it feeds.
    feeds: Vec<usize>,
    /// A closed way leads to the grid.
    live: bool,
    power: f64,
    reactive: f64,
}

fn is_electrical(connection: &Connection, kinds: &HashMap<&Id, (usize, Kind)>) -> bool {
    let electrical = |id| (kinds.get(id)).is_some_and(|(_, kind)| kind.is_electrical());
    match connection.medium {
        Some(medium) => medium == Medium::Power,
        None => electrical(&connection.from) || electrical(&connection.to),
    }
}

impl Grid {
    pub fn new(plant: &Plant, machines: &[Machine]) -> Grid {
        let equipment = plant.equipment.iter().enumerate();
        let kinds: HashMap<&Id, (usize, Kind)> =
            equipment.map(|(i, e)| (&e.id, (i, e.kind))).collect();
        let lines = plant.connections.iter();
        let lines: Vec<&Connection> = lines
            .filter(|c| c.directed && is_electrical(c, &kinds))
            .collect();
        let (supply, lines) = Supply::new(plant, machines, lines);

        let mut ids: Vec<&Id> = Vec::new();
        let mut number: HashMap<&Id, usize> = HashMap::new();
        for id in lines.iter().flat_map(|c| [&c.from, &c.to]) {
            number.entry(id).or_insert_with(|| {
                ids.push(id);
                ids.len() - 1
            });
        }
        let mut feeds = vec![Vec::new(); ids.len()];
        let mut missing = vec![0; ids.len()];
        for line in &lines {
            feeds[number[&line.from]].push(number[&line.to]);
            missing[number[&line.to]] += 1;
        }
        // topological order; what is in a ring never gets ready and stays without power
        let mut order: Vec<usize> = (0..ids.len()).filter(|&i| missing[i] == 0).collect();
        let mut next = 0;
        while next < order.len() {
            for &to in &feeds[order[next]] {
                missing[to] -= 1;
                if missing[to] == 0 {
                    order.push(to);
                }
            }
            next += 1;
        }
        let mut rank = vec![usize::MAX; ids.len()];
        for (new, &old) in order.iter().enumerate() {
            rank[old] = new;
        }
        let place = |&old: &usize| Place {
            machine: kinds.get(ids[old]).map(|(i, _)| *i),
            feeds: (feeds[old].iter().map(|&to| rank[to]))
                .filter(|&to| to != usize::MAX)
                .collect(),
            live: false,
            power: 0.0,
            reactive: 0.0,
        };
        Grid {
            supply,
            places: order.iter().map(place).collect(),
            index: order
                .iter()
                .enumerate()
                .map(|(new, &old)| (ids[old].clone(), new))
                .collect(),
        }
    }

    pub fn step(&mut self, machines: &mut [Machine], irradiance: f64) {
        self.supply.step(machines, irradiance);
        for i in (0..self.places.len()).rev() {
            let place = &self.places[i];
            let passes = place.machine.is_none_or(|m| machines[m].passes());
            let onward =
                place.feeds.is_empty() || place.feeds.iter().any(|&to| self.places[to].live);
            self.places[i].live = passes && onward;
            self.places[i].power = 0.0;
            self.places[i].reactive = 0.0;
        }
        for i in 0..self.places.len() {
            let live = self.places[i].live;
            if let Some(m) = self.places[i].machine {
                let machine = &mut machines[m];
                let rated = machine.rated.unwrap_or(100.0);
                let given = match machine.kind {
                    Kind::Inverter => rated * (irradiance / FULL_SUN).clamp(0.0, 1.0),
                    Kind::Generator => rated * GENERATOR_LOAD,
                    _ => 0.0,
                };
                machine.waiting = !live || given <= 0.0;
                if live && machine.works() {
                    self.places[i].power += given;
                    self.places[i].reactive += given * machine.per_kilowatt;
                }
                machine.power = self.places[i].power;
                machine.reactive = self.places[i].reactive;
            }
            let (power, reactive) = (self.places[i].power, self.places[i].reactive);
            let ways: Vec<usize> = (self.places[i].feeds.iter().copied())
                .filter(|&to| self.places[to].live)
                .collect();
            for &to in &ways {
                self.places[to].power += power / ways.len() as f64;
                self.places[to].reactive += reactive / ways.len() as f64;
            }
        }
    }

    /// kW and kvar through an equipment or node; `None` for what is not on the electrical side.
    pub fn power(&self, id: &Id) -> Option<(f64, f64)> {
        self.supply.power(id).or_else(|| {
            let place = &self.places[*self.index.get(id)?];
            Some((place.power, place.reactive))
        })
    }

    /// Volts where it is known whether there is a voltage; 0 without one.
    pub fn voltage(&self, id: &Id) -> Option<f64> {
        self.supply.voltage(id)
    }

    /// The voltage that there should be.
    pub fn nominal(&self, id: &Id) -> Option<f64> {
        self.supply.nominal(id)
    }
}
