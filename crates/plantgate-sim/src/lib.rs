// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Steps a plant through time so that its tags have plausible values without a real device.
//!
//! The physics is simplified on purpose: it shows how a plant behaves, not how to size it.
//! There is no clock and no randomness here (D-024): the same plant and the same calls give the
//! same numbers.

mod control;
mod heat;
mod linear;
mod machine;
mod network;
mod params;
mod power;

use machine::Machine;
use network::Network;
use plantgate_core::model::{Id, Kind, Plant, Quantity, Tag, Unit};
use std::collections::{BTreeMap, HashMap};

/// Length of one step in seconds.
pub const STEP: f64 = 0.1;
/// Temperature around the plant, degrees Celsius.
const AMBIENT: f64 = 20.0;
/// Seconds a valve or cylinder takes for its whole travel.
const TRAVEL: f64 = 10.0;

/// What a person or a scenario can do to an equipment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    Stop,
    Open,
    Close,
    /// Pump, motor, inverter or generator fault, breaker trip, filter clogged.
    Trip,
    /// Ends a fault.
    Reset,
    /// Gives a pump or valve that was commanded by hand back to automatic control.
    Auto,
}

/// A running plant.
#[derive(Clone, Debug)]
pub struct Simulation {
    plant: Plant,
    /// One per equipment, in the order of `plant.equipment`.
    machines: Vec<Machine>,
    machine_of: HashMap<Id, usize>,
    network: Network,
    heat: heat::Heat,
    grid: power::Grid,
    groups: Vec<control::Group>,
    /// Index into `plant.tags`.
    tag_of: HashMap<Id, usize>,
    irradiance: Vec<Id>,
    /// Current measures per owner; they share its current.
    strings: HashMap<Id, usize>,
    held: BTreeMap<Id, f64>,
    steps: u64,
}

impl Simulation {
    pub fn new(plant: &Plant) -> Simulation {
        let mut irradiance = Vec::new();
        let mut strings = HashMap::new();
        for tag in &plant.tags {
            if let Tag::Measure(m) = tag {
                match m.quantity {
                    Quantity::Irradiance => irradiance.push(m.id.clone()),
                    Quantity::Current => *strings.entry(m.owner.clone()).or_default() += 1,
                    _ => {}
                }
            }
        }
        let network = Network::new(plant);
        let mut simulation = Simulation {
            machines: plant.equipment.iter().map(Machine::new).collect(),
            machine_of: positions(plant.equipment.iter().map(|e| &e.id)),
            heat: heat::Heat::new(plant, &network),
            network,
            grid: power::Grid::new(plant),
            groups: control::groups(plant),
            tag_of: positions(plant.tags.iter().map(Tag::id)),
            irradiance,
            strings,
            held: BTreeMap::new(),
            steps: 0,
            plant: plant.clone(),
        };
        // automatic pumps wait for their measure
        for member in simulation.groups.iter().flat_map(|g| &g.members) {
            simulation.machines[member.machine].active = false;
        }
        for machine in &mut simulation.machines {
            machine.position = f64::from(u8::from(machine.kind == Kind::Valve && machine.active));
        }
        simulation.pass_on();
        simulation
    }

    /// Seconds since the start.
    pub fn time(&self) -> f64 {
        // steps per second, so that 3 steps are 0.3 and not 0.30000000000000004
        self.steps as f64 / (1.0 / STEP)
    }

    pub fn step(&mut self) {
        let mut groups = std::mem::take(&mut self.groups);
        let mut machines = std::mem::take(&mut self.machines);
        for group in &mut groups {
            // the machines are away, but a measure to control on is one of the network or a tank
            group.step(&mut machines, |id| self.control_value(id));
        }
        self.groups = groups;
        self.machines = machines;
        self.pass_on();
        self.network.step(STEP);
        self.heat.step(&self.network, &self.machines, STEP);
        let sun = self.sun();
        self.grid.step(&mut self.machines, sun);
        self.move_on();
        self.steps += 1;
    }

    /// Tells the network which pumps run and which valves are open.
    fn pass_on(&mut self) {
        for (machine, e) in self.machines.iter().zip(&self.plant.equipment) {
            match e.kind {
                Kind::Pump => self.network.set_active(&e.id, machine.works()),
                Kind::Valve => self.network.set_active(&e.id, machine.active),
                Kind::Filter => self.network.set_clogged(&e.id, machine.fault),
                _ => {}
            }
        }
    }

    /// Mean irradiance; the middle of the usual range when the plant does not measure it.
    fn sun(&self) -> f64 {
        let values: Vec<f64> = self
            .irradiance
            .iter()
            .filter_map(|id| self.value(id))
            .collect();
        if values.is_empty() {
            return 750.0;
        }
        values.iter().sum::<f64>() / values.len() as f64
    }

    /// Counters, travel and temperatures of the equipment itself.
    fn move_on(&mut self) {
        for (i, e) in self.plant.equipment.iter().enumerate() {
            let fed = e.kind == Kind::Cylinder && self.is_fed(&e.id);
            let hydraulic = if e.kind == Kind::Pump {
                heat::pump_power(&self.network, &e.id) / heat::PUMP_EFFICIENCY
            } else {
                0.0
            };
            let machine = &mut self.machines[i];
            let works = machine.works();
            if e.kind == Kind::Pump {
                machine.power = if works { hydraulic } else { 0.0 };
            }
            machine.hours += if works { STEP / 3600.0 } else { 0.0 };
            machine.energy += machine.power * STEP / 3600.0;
            let load = match machine.rated {
                Some(rated) if rated > 0.0 => (machine.power / rated).clamp(0.0, 1.2),
                _ => f64::from(u8::from(works)),
            };
            if e.kind != Kind::Tank {
                // full load is 40 K above the surroundings, reached in about 10 minutes
                let target = AMBIENT + 40.0 * load;
                machine.temperature += (target - machine.temperature) * STEP / 200.0;
            }
            let target = match e.kind {
                Kind::Valve if machine.active => 1.0,
                Kind::Cylinder if fed => 0.6,
                _ => 0.0,
            };
            let step = STEP / TRAVEL;
            machine.position += (target - machine.position).clamp(-step, step);
        }
    }

    /// A cylinder is pushed out while an open valve connects it to a network with pressure.
    fn is_fed(&self, id: &Id) -> bool {
        let valves = self
            .plant
            .connections
            .iter()
            .filter(|c| c.directed && c.to == *id);
        valves.into_iter().any(|c| {
            let open = self
                .machine_of
                .get(&c.from)
                .is_none_or(|&m| self.machines[m].active);
            let rated = self.network.rated_pressure(&c.from).unwrap_or(f64::MAX);
            let pressure = self.network.sides(&c.from).map_or(0.0, |(inlet, _)| inlet);
            open && pressure > 0.4 * rated
        })
    }

    /// Steps until `seconds` have passed from now.
    pub fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds / STEP).round() as u64 {
            self.step();
        }
    }

    /// Acts on an equipment. False when this kind of equipment cannot do that.
    pub fn act(&mut self, id: &Id, action: Action) -> bool {
        let Some(&index) = self.machine_of.get(id) else {
            return false;
        };
        let machine = &mut self.machines[index];
        let turns = matches!(
            machine.kind,
            Kind::Pump | Kind::Motor | Kind::Inverter | Kind::Generator
        );
        let switches = matches!(machine.kind, Kind::Valve | Kind::Breaker);
        let fails = turns || matches!(machine.kind, Kind::Breaker | Kind::Filter);
        match action {
            Action::Start | Action::Stop if turns => machine.active = action == Action::Start,
            Action::Open | Action::Close if switches => {
                // an open valve lets through, an open breaker does not
                machine.active = (action == Action::Open) == (machine.kind == Kind::Valve);
            }
            Action::Trip | Action::Reset if fails => {
                machine.fault = action == Action::Trip;
                return true;
            }
            Action::Auto if turns || switches => {
                machine.manual = false;
                return true;
            }
            _ => return false,
        }
        machine.manual = true;
        true
    }

    /// Holds a tag at a value, like a stuck sensor. An irradiance held this way is also what
    /// the inverters see, because nothing else sets the sun. False for an unknown tag.
    pub fn hold(&mut self, tag: &Id, value: f64) -> bool {
        let known = self.tag_of.contains_key(tag);
        if known {
            self.held.insert(tag.clone(), value);
        }
        known
    }

    /// Ends [`Simulation::hold`].
    pub fn release(&mut self, tag: &Id) {
        self.held.remove(tag);
    }

    /// The value of a tag: a measure in its own unit, a state as the position of its value.
    pub fn value(&self, tag: &Id) -> Option<f64> {
        if let Some(held) = self.held.get(tag) {
            return Some(*held);
        }
        let tag = &self.plant.tags[*self.tag_of.get(tag)?];
        Some(self.driven(tag).unwrap_or_else(|| rest(tag)))
    }

    /// The name of a state's value.
    pub fn state(&self, tag: &Id) -> Option<&str> {
        let Tag::State(state) = &self.plant.tags[*self.tag_of.get(tag)?] else {
            return None;
        };
        state
            .values
            .get(self.value(tag)? as usize)
            .map(String::as_str)
    }

    /// Tags that nothing in the simulation moves: the surroundings, and what has no known
    /// behaviour. They rest in the middle of their range, a state at its first value.
    pub fn resting(&self) -> impl Iterator<Item = &Id> {
        let resting = self.plant.tags.iter().filter(|t| self.driven(t).is_none());
        resting.map(Tag::id)
    }

    /// Values that automatic control may use while the machines are being decided on.
    fn control_value(&self, id: &Id) -> Option<f64> {
        if let Some(held) = self.held.get(id) {
            return Some(*held);
        }
        match &self.plant.tags[*self.tag_of.get(id)?] {
            Tag::Measure(m) => {
                let value = self.fluid(&m.owner, m.quantity)?;
                Some(params::external(value, m.unit))
            }
            Tag::State(_) => None,
        }
    }

    fn fluid(&self, owner: &Id, quantity: Quantity) -> Option<f64> {
        match quantity {
            Quantity::Pressure => self.network.pressure(owner),
            Quantity::Flow => self.network.flow(owner),
            Quantity::Level => self.network.level(owner),
            Quantity::Temperature => self.heat.temperature(&self.network, owner),
            _ => None,
        }
    }

    fn driven(&self, tag: &Tag) -> Option<f64> {
        let machine = self.machine_of.get(tag.owner()).map(|&i| &self.machines[i]);
        let m = match tag {
            Tag::State(s) => return machine?.state(&s.values).map(|i| i as f64),
            Tag::Measure(m) => m,
        };
        let scaled = |share: f64| m.range.map(|(low, high)| low + share * (high - low));
        let value = match (m.quantity, machine) {
            (Quantity::Hours, Some(machine)) => machine.hours,
            (Quantity::Energy, Some(machine)) => machine.energy,
            (Quantity::Power, Some(machine)) if machine.kind == Kind::Pump => machine.power,
            (Quantity::Power, _) => self.grid.power(&m.owner)?,
            (Quantity::Voltage, Some(machine)) => machine.voltage?,
            (Quantity::Current, Some(machine)) => {
                let kilovolts = machine.voltage.unwrap_or(400.0) / 1000.0;
                let share = self.strings.get(&m.owner).copied().unwrap_or(1).max(1);
                machine.power / (3f64.sqrt() * kilovolts) / share as f64
            }
            (Quantity::Position, Some(machine))
                if matches!(machine.kind, Kind::Valve | Kind::Cylinder) =>
            {
                return scaled(machine.position);
            }
            (Quantity::Speed, Some(machine))
                if matches!(machine.kind, Kind::Pump | Kind::Motor | Kind::Generator) =>
            {
                return scaled(if machine.works() { 0.8 } else { 0.0 });
            }
            (quantity, machine) => match (self.fluid(&m.owner, quantity), machine) {
                (Some(value), _) => value,
                (None, Some(machine)) if quantity == Quantity::Temperature => machine.temperature,
                _ => return None,
            },
        };
        Some(params::external(value, m.unit))
    }

    /// Litres of liquid in the plant.
    pub fn volume(&self) -> f64 {
        self.network.volume()
    }
}

fn positions<'a>(ids: impl Iterator<Item = &'a Id>) -> HashMap<Id, usize> {
    ids.enumerate().map(|(i, id)| (id.clone(), i)).collect()
}

/// Where a tag stays that nothing moves.
fn rest(tag: &Tag) -> f64 {
    match tag {
        Tag::Measure(m) => match m.range {
            Some((low, high)) => (low + high) / 2.0,
            None if m.unit == Unit::Hertz => 50.0,
            None => 0.0,
        },
        Tag::State(_) => 0.0,
    }
}
