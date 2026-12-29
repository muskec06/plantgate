// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Pressures and flows of the fluid side.
//!
//! Connections have no resistance, so everything they join is one *point* with one pressure.
//! Pumps, valves, filters, coolers and meters are *links* between two points. Each step solves
//! the volume balance of all points at once (implicit, so any step size is stable):
//!
//! `(stored(p) - stored(p_before)) / dt = flow in - flow out`
//!
//! Pumps, accumulators and tanks behave differently in different regions (a pump at its limit,
//! an empty tank). The step is solved for assumed regions and repeated until they hold.

use crate::linear::Factored;
use crate::params;
use stationowl_core::model::{Connection, Equipment, Id, Kind, Medium, Plant};
use std::collections::HashMap;

/// A pump gives its rated flow up to its rated pressure and nothing at this multiple of it.
const PUMP_LIMIT: f64 = 1.2;
/// Lowest pressure a pump can suck, bar; below it the liquid tears off.
const SUCTION_LIMIT: f64 = -0.8;
/// Regions settle in two or three rounds; the bound only guards against a cycle.
const MAX_ROUNDS: usize = 30;

/// A place with one pressure.
#[derive(Clone, Debug, Default)]
struct Point {
    pressure: f64,
    /// Rated pressure of the network around it.
    rated: f64,
    /// Litres per bar that pipes and liquid take up.
    capacity: f64,
    /// (first pressure, litres per bar above it) of each accumulator.
    accumulators: Vec<(f64, f64)>,
    tank: Option<usize>,
    /// Outside the plant: the pressure stays 0.
    outside: bool,
}

#[derive(Clone, Debug)]
struct Tank {
    pressure: f64,
    full: f64,
    volume: f64,
    /// Nothing in the plant fills it, so it is kept at its level from outside.
    supplied: bool,
    /// In this step it holds no liquid, so its point is free.
    empty: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Region {
    Off,
    /// Limited by the suction side.
    Starved,
    Rated,
    /// Between rated and limiting pressure.
    Limiting,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Behaviour {
    Pump {
        flow: f64,
        pressure: f64,
        region: Region,
    },
    /// Litres per second and bar.
    Passage { conductance: f64 },
}

#[derive(Clone, Debug)]
struct Link {
    from: usize,
    to: usize,
    behaviour: Behaviour,
    /// Pump runs, valve is open.
    active: bool,
    clogged: bool,
    /// Litres per second in this step.
    flow: f64,
}

/// Where an equipment or node is in the network.
#[derive(Clone, Copy, Debug)]
struct Seat {
    inlet: usize,
    outlet: usize,
    link: Option<usize>,
    /// Filters are measured before, everything else behind.
    before: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Network {
    points: Vec<Point>,
    tanks: Vec<Tank>,
    links: Vec<Link>,
    seats: HashMap<Id, Seat>,
    parts: Vec<Part>,
}

/// Points that influence each other, with the factored matrix of the regions it was made for.
#[derive(Clone, Debug, Default)]
struct Part {
    points: Vec<usize>,
    links: Vec<usize>,
    solved_for: Vec<u8>,
    factored: Factored,
}

/// True for connections that carry a fluid.
fn is_fluid(connection: &Connection, kinds: &HashMap<&Id, Kind>) -> bool {
    let electrical = |id| {
        matches!(
            kinds.get(id),
            Some(Kind::Inverter | Kind::Breaker | Kind::Generator | Kind::Motor)
        )
    };
    match connection.medium {
        Some(medium) => matches!(medium, Medium::Oil | Medium::Water | Medium::Air),
        None => !electrical(&connection.from) && !electrical(&connection.to),
    }
}

/// Rated flow (l/s) and pressure (bar) when no pump says otherwise.
fn usual(medium: Option<Medium>) -> (f64, f64) {
    match medium {
        Some(Medium::Oil) => (1.0, 160.0),
        Some(Medium::Water) => (50.0, 6.0),
        Some(Medium::Air) => (15.0, 8.0),
        _ => (2.0, 10.0),
    }
}

/// Groups that can be joined; `find` gives the group's representative.
struct Groups(Vec<usize>);

impl Groups {
    fn find(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        self.0[a.max(b)] = a.min(b);
    }
}

impl Network {
    pub fn new(plant: &Plant) -> Network {
        let kinds: HashMap<&Id, Kind> = plant.equipment.iter().map(|e| (&e.id, e.kind)).collect();
        let fluid: Vec<&Connection> = (plant.connections.iter())
            .filter(|c| is_fluid(c, &kinds))
            .collect();
        let mut media: HashMap<&Id, Option<Medium>> = HashMap::new();
        for c in &fluid {
            for end in [&c.from, &c.to] {
                let medium = media.entry(end).or_default();
                *medium = medium.or(c.medium);
            }
        }

        // every element in the network gets an inlet and an outlet slot; joined slots are a point
        let through = |kind| {
            use Kind::*;
            matches!(kind, Pump | Valve | Filter | Cooler | HeatExchanger | Meter)
        };
        let mut slots: HashMap<&Id, (usize, usize)> = HashMap::new();
        let mut count = 0;
        let nodes = plant.nodes.iter().map(|n| (&n.id, false));
        let equipment = plant.equipment.iter().map(|e| (&e.id, through(e.kind)));
        for (id, two_sided) in nodes.chain(equipment) {
            if media.contains_key(id) {
                let outlet = count + usize::from(two_sided);
                slots.insert(id, (count, outlet));
                count = outlet + 1;
            }
        }
        let mut groups = Groups((0..count).collect());
        let mut tank_of: HashMap<usize, &Id> = HashMap::new();
        for e in plant.equipment.iter().filter(|e| e.kind == Kind::Tank) {
            if let Some((slot, _)) = slots.get(&e.id) {
                tank_of.insert(*slot, &e.id);
            }
        }
        let mut pipes = Vec::new();
        for c in &fluid {
            let (from, to) = (slots[&c.from], slots[&c.to]);
            // without a direction it hangs on the side that a link starts from
            let (a, b) = (
                groups.find(from.1),
                groups.find(if c.directed { to.0 } else { to.1 }),
            );
            let has_tank =
                |g: usize, groups: &mut Groups| tank_of.keys().any(|slot| groups.find(*slot) == g);
            if a != b && has_tank(a, &mut groups) && has_tank(b, &mut groups) {
                // two tanks keep two pressures: a pipe with a resistance joins them
                pipes.push((a, b, c));
            } else {
                groups.join(a, b);
            }
        }

        let mut network = Network::default();
        let mut point_of: HashMap<usize, usize> = HashMap::new();
        for slot in 0..count {
            let group = groups.find(slot);
            point_of.entry(group).or_insert_with(|| {
                network.points.push(Point::default());
                network.points.len() - 1
            });
        }
        let mut point = |slot: usize| point_of[&groups.find(slot)];

        // rated values of a part follow from its pumps, so parts come before parameters
        let mut parts = Groups((0..network.points.len()).collect());
        for e in &plant.equipment {
            if let Some((inlet, outlet)) = slots.get(&e.id) {
                parts.join(point(*inlet), point(*outlet));
            }
        }
        for (a, b, _) in &pipes {
            parts.join(point(*a), point(*b));
        }
        let mut pumps: HashMap<usize, (f64, f64)> = HashMap::new();
        let mut usuals: HashMap<usize, (f64, f64)> = HashMap::new();
        for e in &plant.equipment {
            let Some((slot, _)) = slots.get(&e.id) else {
                continue;
            };
            let part = parts.find(point(*slot));
            let usual = *usuals.entry(part).or_insert(usual(media[&e.id]));
            if e.kind == Kind::Pump {
                let rated = pumps.entry(part).or_default();
                rated.0 += params::number(e, "flow").unwrap_or(usual.0);
                rated.1 = params::number(e, "pressure")
                    .unwrap_or(usual.1)
                    .max(rated.1);
            }
        }
        let mut rated = |point: usize| {
            let part = parts.find(point);
            let usual = usuals.get(&part).copied().unwrap_or(usual(None));
            pumps.get(&part).copied().unwrap_or(usual)
        };

        for i in 0..network.points.len() {
            let (flow, pressure) = rated(i);
            // the rated flow fills an empty pipe to the rated pressure in a second
            network.points[i].capacity = flow / pressure;
            network.points[i].rated = pressure;
        }
        for (a, b, _) in &pipes {
            let (from, to) = (point(*a), point(*b));
            let (flow, pressure) = rated(from);
            network.links.push(Link {
                from,
                to,
                behaviour: Behaviour::Passage {
                    conductance: flow / (0.02 * pressure),
                },
                active: true,
                clogged: false,
                flow: 0.0,
            });
        }
        for node in &plant.nodes {
            if let Some((slot, _)) = slots.get(&node.id) {
                let at = point(*slot);
                network.seats.insert(node.id.clone(), Seat::single(at));
            }
        }
        for e in &plant.equipment {
            let Some((inlet, outlet)) = slots.get(&e.id) else {
                continue;
            };
            let (inlet, outlet) = (point(*inlet), point(*outlet));
            let seat = network.place(e, inlet, outlet, rated(inlet), &fluid, through(e.kind));
            network.seats.insert(e.id.clone(), seat);
        }
        network.split();
        network
    }

    /// Creates what stands for one equipment.
    fn place(
        &mut self,
        e: &Equipment,
        inlet: usize,
        outlet: usize,
        (rated_flow, rated_pressure): (f64, f64),
        fluid: &[&Connection],
        two_sided: bool,
    ) -> Seat {
        let get = |key: &str, default: f64| params::number(e, key).unwrap_or(default);
        let entered = fluid.iter().any(|c| c.directed && c.to == e.id);
        // what hangs on a link sits at its outlet
        let hung = fluid
            .iter()
            .any(|c| !c.directed && (c.from == e.id || c.to == e.id));
        let left = fluid.iter().any(|c| c.directed && c.from == e.id) || (entered && hung);
        if e.kind == Kind::Tank {
            let full = get("volume", rated_flow * 600.0).max(1e-6);
            let pressure = get("pressure", 0.0);
            self.tanks.push(Tank {
                pressure,
                full,
                volume: full * (get("level", 60.0) / 100.0).clamp(0.0, 1.0),
                supplied: !entered,
                empty: false,
            });
            self.points[inlet].tank = Some(self.tanks.len() - 1);
            self.points[inlet].pressure = pressure;
        }
        if e.kind == Kind::Accumulator {
            let volume = get("volume", rated_flow * 60.0);
            let first = get("precharge", 0.6 * rated_pressure);
            let slope = volume / rated_pressure;
            self.points[inlet].accumulators.push((first, slope));
        }
        // attached with `on` only: it hangs there and nothing flows through it
        if !two_sided || !(entered || left) {
            return Seat::single(outlet);
        }
        // an open end leads out of the plant
        let mut open_end = |point: usize, connected: bool| {
            if !connected {
                self.points[point].outside = true;
            }
        };
        open_end(inlet, entered);
        open_end(outlet, left);
        let behaviour = if e.kind == Kind::Pump {
            Behaviour::Pump {
                flow: get("flow", rated_flow),
                pressure: get("pressure", rated_pressure),
                region: Region::Off,
            }
        } else {
            let drop = get("drop", 0.02 * rated_pressure).max(1e-6);
            Behaviour::Passage {
                conductance: get("flow", rated_flow) / drop,
            }
        };
        self.links.push(Link {
            from: inlet,
            to: outlet,
            behaviour,
            active: true,
            clogged: false,
            flow: 0.0,
        });
        Seat {
            inlet,
            outlet,
            link: Some(self.links.len() - 1),
            before: e.kind == Kind::Filter,
        }
    }

    /// Finds the parts: points joined by links, not counting the outside.
    fn split(&mut self) {
        let mut groups = Groups((0..self.points.len()).collect());
        for link in &self.links {
            groups.join(link.from, link.to);
        }
        let mut index: HashMap<usize, usize> = HashMap::new();
        for point in 0..self.points.len() {
            let part = *index.entry(groups.find(point)).or_insert_with(|| {
                self.parts.push(Part::default());
                self.parts.len() - 1
            });
            self.parts[part].points.push(point);
        }
        for (i, link) in self.links.iter().enumerate() {
            self.parts[index[&groups.find(link.from)]].links.push(i);
        }
    }

    /// Moves everything on by `dt` seconds.
    pub fn step(&mut self, dt: f64) {
        let mut parts = std::mem::take(&mut self.parts);
        for part in &mut parts {
            self.step_part(part, dt);
        }
        self.parts = parts;
    }

    fn step_part(&mut self, part: &mut Part, dt: f64) {
        for &i in &part.points {
            if let Some(tank) = self.points[i].tank {
                self.tanks[tank].empty = self.tanks[tank].volume <= 0.0;
            }
        }
        let mut pressures: Vec<f64> = (part.points.iter())
            .map(|&i| self.points[i].pressure)
            .collect();
        let place: HashMap<usize, usize> = part
            .points
            .iter()
            .enumerate()
            .map(|(row, &i)| (i, row))
            .collect();
        for _ in 0..MAX_ROUNDS {
            let regions = self.regions(part, &place, &pressures);
            if regions != part.solved_for {
                part.factored = self.factor(part, &place, &pressures, dt);
                part.solved_for.clone_from(&regions);
            }
            let mut next = self.balance(part, &place, &pressures, dt);
            part.factored.solve(&mut next);
            pressures = next;
            self.flows(part, &place, &pressures);
            if !self.tanks_change(part, &place, &pressures, dt)
                && self.regions(part, &place, &pressures) == regions
            {
                break;
            }
        }
        for (row, &i) in part.points.iter().enumerate() {
            self.points[i].pressure = pressures[row];
            let Some(tank) = self.points[i].tank else {
                continue;
            };
            let net = self.net_flow(part, i);
            let tank = &mut self.tanks[tank];
            if tank.empty {
                tank.volume = 0.0;
            } else if !tank.supplied {
                // above full it runs over; below zero only by rounding
                tank.volume = (tank.volume + net * dt).clamp(0.0, tank.full);
            }
        }
    }

    /// Chooses the region of every pump for these pressures and lists all regions, the ones of
    /// accumulators and tanks too. Equal lists mean an equal matrix.
    fn regions(&mut self, part: &Part, place: &HashMap<usize, usize>, p: &[f64]) -> Vec<u8> {
        let mut list = Vec::with_capacity(part.links.len() + part.points.len());
        for &i in &part.links {
            let link = &mut self.links[i];
            let (from, to) = (p[place[&link.from]], p[place[&link.to]]);
            if let Behaviour::Pump {
                flow,
                pressure,
                region,
            } = &mut link.behaviour
            {
                let limiting = limit_flow(*flow, *pressure, to - from);
                let starved = suction_flow(*flow, from);
                *region = if !link.active || limiting <= 0.0 || starved <= 0.0 {
                    Region::Off
                } else if starved < limiting.min(*flow) {
                    Region::Starved
                } else if limiting < *flow {
                    Region::Limiting
                } else {
                    Region::Rated
                };
                list.push(*region as u8);
            } else {
                list.push(u8::from(link.active));
            }
        }
        for (row, &i) in part.points.iter().enumerate() {
            let point = &self.points[i];
            list.push(u8::from(self.is_fixed(point)));
            list.extend(
                point
                    .accumulators
                    .iter()
                    .map(|(first, _)| u8::from(p[row] > *first)),
            );
        }
        list
    }

    fn is_fixed(&self, point: &Point) -> bool {
        point.outside || point.tank.is_some_and(|t| !self.tanks[t].empty)
    }

    /// The matrix of the volume balance, one row per point.
    fn factor(&self, part: &Part, place: &HashMap<usize, usize>, p: &[f64], dt: f64) -> Factored {
        let n = part.points.len();
        let mut cells = vec![0.0; n * n];
        let fixed: Vec<bool> = part
            .points
            .iter()
            .map(|&i| self.is_fixed(&self.points[i]))
            .collect();
        for (row, &i) in part.points.iter().enumerate() {
            let point = &self.points[i];
            let above = point
                .accumulators
                .iter()
                .filter(|(first, _)| p[row] > *first);
            let slope: f64 = point.capacity + above.map(|(_, slope)| slope).sum::<f64>();
            cells[row * n + row] = if fixed[row] { 1.0 } else { slope / dt };
        }
        // flow = by_from * p(from) + by_to * p(to) + constant
        for &i in &part.links {
            let link = &self.links[i];
            let (from, to) = (place[&link.from], place[&link.to]);
            let (by_from, by_to, _) = link.line();
            for (row, sign) in [(from, 1.0), (to, -1.0)] {
                if !fixed[row] {
                    cells[row * n + from] += sign * by_from;
                    cells[row * n + to] += sign * by_to;
                }
            }
        }
        Factored::new(n, cells)
    }

    /// The right-hand side that belongs to [`Network::factor`]. `p` gives the regions; the
    /// volumes at the start of the step are those of the stored pressures.
    fn balance(&self, part: &Part, place: &HashMap<usize, usize>, p: &[f64], dt: f64) -> Vec<f64> {
        let mut right: Vec<f64> = Vec::with_capacity(part.points.len());
        for (row, &i) in part.points.iter().enumerate() {
            let point = &self.points[i];
            let tank = point.tank.map(|t| &self.tanks[t]);
            right.push(if point.outside {
                0.0
            } else if let Some(tank) = tank.filter(|t| !t.empty) {
                tank.pressure
            } else {
                let mut stored = point.capacity * point.pressure;
                // what a tank still held when it ran empty in this step
                stored += tank.map_or(0.0, |t| t.volume);
                for (first, slope) in &point.accumulators {
                    stored += slope * (point.pressure - first).max(0.0);
                    if p[row] > *first {
                        stored += slope * first;
                    }
                }
                stored / dt
            });
        }
        for &i in &part.links {
            let link = &self.links[i];
            let (_, _, constant) = link.line();
            for (point, sign) in [(link.from, -1.0), (link.to, 1.0)] {
                if !self.is_fixed(&self.points[point]) {
                    right[place[&point]] += sign * constant;
                }
            }
        }
        right
    }

    fn flows(&mut self, part: &Part, place: &HashMap<usize, usize>, p: &[f64]) {
        for &i in &part.links {
            let link = &mut self.links[i];
            let (by_from, by_to, constant) = link.line();
            link.flow = by_from * p[place[&link.from]] + by_to * p[place[&link.to]] + constant;
        }
    }

    /// Litres per second into a point through links.
    fn net_flow(&self, part: &Part, point: usize) -> f64 {
        let links = part.links.iter().map(|&l| &self.links[l]);
        links
            .map(|l| match (l.from == point, l.to == point) {
                (true, false) => -l.flow,
                (false, true) => l.flow,
                _ => 0.0,
            })
            .sum()
    }

    /// A tank that would go below empty gives up its pressure for this step, and gets it back
    /// when liquid collects in it. True when one changed.
    fn tanks_change(
        &mut self,
        part: &Part,
        place: &HashMap<usize, usize>,
        p: &[f64],
        dt: f64,
    ) -> bool {
        let mut changed = false;
        for &i in &part.points {
            let Some(tank) = self.points[i].tank.filter(|_| !self.points[i].outside) else {
                continue;
            };
            let net = self.net_flow(part, i);
            let tank = &mut self.tanks[tank];
            let empty = if tank.empty {
                p[place[&i]] <= tank.pressure
            } else {
                !tank.supplied && tank.volume + net * dt < -1e-9
            };
            changed |= empty != tank.empty;
            tank.empty = empty;
        }
        changed
    }

    /// Starts or stops a pump, opens or closes a valve.
    pub fn set_active(&mut self, id: &Id, active: bool) {
        if let Some(link) = self.seats.get(id).and_then(|s| s.link) {
            self.links[link].active = active;
        }
    }

    /// A clogged filter passes a twentieth of its flow.
    pub fn set_clogged(&mut self, id: &Id, clogged: bool) {
        let link = self.seats.get(id).and_then(|s| s.link);
        if let Some(link) = link.map(|l| &mut self.links[l])
            && link.clogged != clogged
            && let Behaviour::Passage { conductance } = &mut link.behaviour
        {
            *conductance *= if clogged { 0.05 } else { 20.0 };
            link.clogged = clogged;
            // the matrices were made for the old value
            self.parts.iter_mut().for_each(|p| p.solved_for.clear());
        }
    }

    /// Pressure at the inlet and at the outlet, bar.
    pub fn sides(&self, id: &Id) -> Option<(f64, f64)> {
        let seat = self.seats.get(id)?;
        Some((
            self.points[seat.inlet].pressure,
            self.points[seat.outlet].pressure,
        ))
    }

    /// The points at the two sides, to find what stands next to each other.
    pub fn points(&self, id: &Id) -> Option<(usize, usize)> {
        let seat = self.seats.get(id)?;
        Some((seat.inlet, seat.outlet))
    }

    /// Rated pressure of the network an element is in, bar.
    pub fn rated_pressure(&self, id: &Id) -> Option<f64> {
        Some(self.points[self.seats.get(id)?.inlet].rated)
    }

    /// bar; `None` for what is not in the network.
    pub fn pressure(&self, id: &Id) -> Option<f64> {
        let seat = self.seats.get(id)?;
        let point = if seat.before { seat.inlet } else { seat.outlet };
        Some(self.points[point].pressure)
    }

    /// Litres per second through a link, or into a point.
    pub fn flow(&self, id: &Id) -> Option<f64> {
        let seat = self.seats.get(id)?;
        if let Some(link) = seat.link {
            return Some(self.links[link].flow);
        }
        let into = self.links.iter().map(|l| match (l.from, l.to) {
            (from, to) if from == to => 0.0,
            (_, to) if to == seat.inlet => l.flow.max(0.0),
            (from, _) if from == seat.inlet => (-l.flow).max(0.0),
            _ => 0.0,
        });
        Some(into.sum())
    }

    /// Per cent of a full tank.
    pub fn level(&self, id: &Id) -> Option<f64> {
        let tank = self.points[self.seats.get(id)?.inlet].tank?;
        let tank = &self.tanks[tank];
        Some(100.0 * tank.volume / tank.full)
    }

    /// Litres in tanks, accumulators and pipes.
    pub fn volume(&self) -> f64 {
        let tanks: f64 = self.tanks.iter().map(|t| t.volume).sum();
        let points = self.points.iter().filter(|p| !self.is_fixed(p));
        let stored = points.map(|p| {
            let gas = p.accumulators.iter();
            let gas = gas.map(|(first, slope)| slope * (p.pressure - first).max(0.0));
            p.capacity * p.pressure + gas.sum::<f64>()
        });
        tanks + stored.sum::<f64>()
    }
}

impl Seat {
    fn single(point: usize) -> Seat {
        Seat {
            inlet: point,
            outlet: point,
            link: None,
            before: false,
        }
    }
}

/// Flow of a pump whose pressure difference is above the rated one.
fn limit_flow(flow: f64, pressure: f64, difference: f64) -> f64 {
    flow * (PUMP_LIMIT * pressure - difference) / ((PUMP_LIMIT - 1.0) * pressure)
}

/// Most a pump gets from an inlet at this pressure.
fn suction_flow(flow: f64, inlet: f64) -> f64 {
    flow * (inlet - SUCTION_LIMIT) / 0.5
}

impl Link {
    /// The flow as a line: factors of the pressures at `from` and `to`, and a constant.
    fn line(&self) -> (f64, f64, f64) {
        match self.behaviour {
            _ if !self.active => (0.0, 0.0, 0.0),
            Behaviour::Passage { conductance } => (conductance, -conductance, 0.0),
            Behaviour::Pump {
                flow,
                pressure,
                region,
            } => match region {
                Region::Off => (0.0, 0.0, 0.0),
                Region::Rated => (0.0, 0.0, flow),
                Region::Limiting => {
                    let slope = flow / ((PUMP_LIMIT - 1.0) * pressure);
                    (slope, -slope, limit_flow(flow, pressure, 0.0))
                }
                Region::Starved => (flow / 0.5, 0.0, suction_flow(flow, 0.0)),
            },
        }
    }
}
