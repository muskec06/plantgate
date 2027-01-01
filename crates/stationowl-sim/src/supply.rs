// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Electrical networks with loads: a supply gives what the loads take, or takes back what inverters
//! have left. Cables have no losses. Transformers side by side share by their rated power, as those
//! with equal impedance do. Power can go against the arrow of the plant, as through a coupler. There
//! is no voltage drop and no short circuit.

use crate::linear::Factored;
use crate::machine::Machine;
use crate::power::{FULL_SUN, GENERATOR_LOAD};
use stationowl_core::model::{Connection, Id, Kind, Plant};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Share of its rated power that a load takes.
const LOAD: f64 = 0.8;
/// Losses of a transformer as shares of its rated power: always, and at full load.
const IRON: f64 = 0.002;
const COPPER: f64 = 0.01;
/// Share of the power behind a drive that it loses.
const DRIVE: f64 = 0.03;

/// How much better a cable conducts than a transformer of 1 MVA.
const CABLE: f64 = 1000.0;

/// kW and kvar.
type Power = (f64, f64);

#[derive(Clone, Debug)]
struct Place {
    machine: Option<usize>,
    kind: Option<Kind>,
    into: Vec<usize>,
    out: Vec<usize>,
    /// Earthing switches on it.
    earths: Vec<usize>,
    supply: bool,
    load: bool,
    /// Volts, where the plant says it or it follows from a neighbour.
    nominal: Option<f64>,
    /// It has a voltage, at least on one side.
    live: bool,
    power: Power,
    /// What it takes for itself, from the step before.
    lost: Power,
}

#[derive(Clone, Debug, Default)]
pub struct Supply {
    places: Vec<Place>,
    index: HashMap<Id, usize>,
    /// Pairs of places, in the order of the plant.
    cables: Vec<(usize, usize)>,
    /// How well each one conducts, which matters in rings only.
    eases: Vec<f64>,
    /// For which places conducting the rings were factored, and the result.
    rings: Option<(Vec<bool>, Factored)>,
}

/// What can take power at the end of a cable.
fn is_load(kind: Kind, rated: bool) -> bool {
    match kind {
        Kind::Motor | Kind::Pump | Kind::Drive => true,
        Kind::Generic | Kind::Meter => rated,
        _ => false,
    }
}

impl Supply {
    /// The networks with a load and a place for the grid. The other cables are given back.
    pub fn new<'a>(
        plant: &Plant,
        machines: &[Machine],
        lines: Vec<&'a Connection>,
    ) -> (Supply, Vec<&'a Connection>) {
        let machine_of: HashMap<&Id, usize> = (plant.equipment.iter().enumerate())
            .map(|(i, e)| (&e.id, i))
            .collect();
        let mut ids: Vec<&Id> = Vec::new();
        let mut number: HashMap<&Id, usize> = HashMap::new();
        for id in lines.iter().flat_map(|c| [&c.from, &c.to]) {
            number.entry(id).or_insert_with(|| {
                ids.push(id);
                ids.len() - 1
            });
        }
        let mut places: Vec<Place> = (ids.iter())
            .map(|id| {
                let machine = machine_of.get(id).copied();
                Place {
                    machine,
                    kind: machine.map(|m| machines[m].kind),
                    into: Vec::new(),
                    out: Vec::new(),
                    earths: Vec::new(),
                    supply: false,
                    load: false,
                    nominal: None,
                    live: false,
                    power: (0.0, 0.0),
                    lost: (0.0, 0.0),
                }
            })
            .collect();
        for line in &lines {
            let (from, to) = (number[&line.from], number[&line.to]);
            places[from].out.push(to);
            places[to].into.push(from);
        }
        for line in &plant.connections {
            for (switch, place) in [(&line.from, &line.to), (&line.to, &line.from)] {
                if let (Some(&m), Some(&place)) = (machine_of.get(switch), number.get(place))
                    && machines[m].kind == Kind::EarthingSwitch
                {
                    places[place].earths.push(m);
                }
            }
        }
        let mut wanted = vec![false; places.len()];
        for part in parts(&places) {
            wanted[part[0]] |= find_supply(&mut places, machines, &part);
            part.iter().for_each(|&p| wanted[p] = wanted[part[0]]);
        }
        nominals(&mut places, machines);

        // only what is wanted stays, in the same order
        let mut new = vec![usize::MAX; places.len()];
        for (kept, i) in (0..places.len()).filter(|&i| wanted[i]).enumerate() {
            new[i] = kept;
        }
        let (own, rest): (Vec<_>, Vec<_>) =
            lines.into_iter().partition(|c| wanted[number[&c.from]]);
        let cables = own.iter();
        let cables = cables.map(|c| (new[number[&c.from]], new[number[&c.to]]));
        let mut supply = Supply {
            cables: cables.collect(),
            index: (number.iter().filter(|(_, n)| wanted[**n]))
                .map(|(id, n)| ((*id).clone(), new[*n]))
                .collect(),
            ..Supply::default()
        };
        for (i, mut place) in places.into_iter().enumerate() {
            if wanted[i] {
                for end in place.into.iter_mut().chain(&mut place.out) {
                    *end = new[*end];
                }
                supply.places.push(place);
            }
        }
        let ease = |place: &Place| match (place.kind, place.machine) {
            (Some(Kind::Transformer), Some(m)) => {
                (machines[m].rated.unwrap_or(1000.0) / 1000.0).clamp(0.001, CABLE)
            }
            _ => CABLE,
        };
        supply.eases = (supply.cables.iter())
            .map(|&(a, b)| ease(&supply.places[a]).min(ease(&supply.places[b])))
            .collect();
        (supply, rest)
    }

    pub fn step(&mut self, machines: &mut [Machine], irradiance: f64) {
        if self.places.is_empty() {
            return;
        }
        let earthed = |p: &Place| p.earths.iter().any(|&m| machines[m].works());
        let conducts: Vec<bool> = (self.places.iter())
            .map(|p| p.machine.is_none_or(|m| machines[m].passes()))
            .collect();
        self.spread(&conducts, |p| !earthed(p));

        let mut given: Vec<Power> = Vec::with_capacity(self.places.len());
        for place in &mut self.places {
            let mut own = (0.0, 0.0);
            if let Some(m) = place.machine {
                let machine = &mut machines[m];
                machine.supplied = place.live;
                let rated = machine.rated;
                let source = match machine.kind {
                    Kind::Inverter => {
                        rated.unwrap_or(100.0) * (irradiance / FULL_SUN).clamp(0.0, 1.0)
                    }
                    Kind::Generator => rated.unwrap_or(100.0) * GENERATOR_LOAD,
                    _ => 0.0,
                };
                machine.waiting = !place.live || source <= 0.0;
                if place.live && source > 0.0 && machine.works() {
                    own = (source, source * machine.per_kilowatt);
                } else if place.live && place.load && machine.works() {
                    let taken = rated.unwrap_or(0.0) * LOAD;
                    own = match machine.kind {
                        // what it lifts is known
                        Kind::Pump => (-machine.power, -machine.reactive),
                        _ => (-taken, -taken * machine.per_kilowatt),
                    };
                } else if place.live {
                    own = (-place.lost.0, -place.lost.1);
                }
            }
            given.push(own);
        }
        let on: Vec<bool> = (conducts.iter().zip(&self.places))
            .map(|(conducts, place)| *conducts && place.live)
            .collect();
        let real = self.flows(&on, given.iter().map(|g| g.0).collect());
        let reactive = self.flows(&on, given.iter().map(|g| g.1).collect());
        self.read(&real, &reactive, &given, machines);
    }

    /// Voltage reaches whatever a supply has a way to; an open switch has it on one side and does
    /// not lead on. What is earthed has none.
    fn spread(&mut self, conducts: &[bool], can: impl Fn(&Place) -> bool) {
        let mut open = Vec::new();
        for i in 0..self.places.len() {
            self.places[i].live = self.places[i].supply && can(&self.places[i]);
            if self.places[i].live {
                open.push(i);
            }
        }
        while let Some(i) = open.pop() {
            if !conducts[i] {
                continue;
            }
            let place = &self.places[i];
            let next: Vec<usize> = place.into.iter().chain(&place.out).copied().collect();
            for to in next {
                if !self.places[to].live && can(&self.places[to]) {
                    self.places[to].live = true;
                    open.push(to);
                }
            }
        }
    }

    /// What goes through each cable along its arrow. `given` is what each place puts in.
    fn flows(&mut self, on: &[bool], mut given: Vec<f64>) -> Vec<f64> {
        let mut flows = vec![0.0; self.cables.len()];
        let mut at: Vec<Vec<usize>> = vec![Vec::new(); self.places.len()];
        for (c, &(from, to)) in self.cables.iter().enumerate() {
            if on[from] && on[to] {
                at[from].push(c);
                at[to].push(c);
            }
        }
        // a place with one cable only sends all it has through it
        let mut ends: Vec<usize> = (0..at.len()).rev().collect();
        while let Some(i) = ends.pop() {
            let ([only], false) = (at[i].as_slice(), self.places[i].supply) else {
                continue;
            };
            let only = *only;
            let (from, to) = self.cables[only];
            let other = if from == i { to } else { from };
            flows[only] = if from == i { given[i] } else { -given[i] };
            given[other] += given[i];
            at[i].clear();
            at[other].retain(|c| *c != only);
            ends.push(other);
        }
        // what is left are rings and ways between supplies
        let left: Vec<usize> = (0..at.len()).filter(|&i| !at[i].is_empty()).collect();
        if left.is_empty() {
            return flows;
        }
        let mut place = vec![usize::MAX; at.len()];
        for (new, &old) in left.iter().enumerate() {
            place[old] = new;
        }
        if self.rings.as_ref().is_none_or(|(known, _)| known != on) {
            let n = left.len();
            let mut cells = vec![0.0; n * n];
            for (row, &i) in left.iter().enumerate() {
                cells[row * n + row] = if self.places[i].supply { CABLE } else { 0.0 };
                for &c in &at[i] {
                    let (from, to) = self.cables[c];
                    let other = place[if from == i { to } else { from }];
                    cells[row * n + row] += self.eases[c];
                    cells[row * n + other] -= self.eases[c];
                }
            }
            self.rings = Some((on.to_vec(), Factored::new(n, cells)));
        }
        let mut level: Vec<f64> = left.iter().map(|&i| given[i]).collect();
        if let Some((_, factored)) = &self.rings {
            factored.solve(&mut level);
        }
        for &i in &left {
            for &c in &at[i] {
                let (from, to) = self.cables[c];
                flows[c] = (level[place[from]] - level[place[to]]) * self.eases[c];
            }
        }
        flows
    }

    /// What a meter at each place shows, and what it will lose in the next step.
    fn read(&mut self, real: &[f64], reactive: &[f64], given: &[Power], machines: &mut [Machine]) {
        let mut into = vec![(0.0, 0.0); self.places.len()];
        let mut out = into.clone();
        // through a busbar goes what comes in, from whichever side
        let mut through: Vec<Power> = given.iter().map(|g| (g.0.max(0.0), g.1.max(0.0))).collect();
        for (c, &(from, to)) in self.cables.iter().enumerate() {
            let flow = (real[c], reactive[c]);
            out[from] = (out[from].0 + flow.0, out[from].1 + flow.1);
            into[to] = (into[to].0 + flow.0, into[to].1 + flow.1);
            for (place, sign) in [(from, -1.0), (to, 1.0)] {
                let all = &mut through[place];
                all.0 += (sign * flow.0).max(0.0);
                all.1 += (sign * flow.1).max(0.0);
            }
        }
        for (i, place) in self.places.iter_mut().enumerate() {
            place.power = match place.kind {
                None => through[i],
                Some(Kind::Drive) => into[i],
                Some(_) if place.out.is_empty() => into[i],
                Some(_) => out[i],
            };
            let Some(m) = place.machine else { continue };
            let machine = &mut machines[m];
            if machine.kind == Kind::Pump {
                continue;
            }
            (machine.power, machine.reactive) = place.power;
            place.lost = match machine.kind {
                Kind::Transformer => {
                    let rated = machine.rated.unwrap_or(0.0);
                    let share = out[i].0.hypot(out[i].1) / rated;
                    let copper = if rated > 0.0 {
                        COPPER * share * share
                    } else {
                        0.0
                    };
                    (rated * (IRON + copper), 0.0)
                }
                // the grid sees the drive and not its motor
                Kind::Drive if !place.load && machine.works() => {
                    let taken = out[i].0 * (1.0 + DRIVE);
                    (out[i].0 * DRIVE, taken * machine.per_kilowatt - out[i].1)
                }
                _ => (0.0, 0.0),
            };
        }
    }

    /// kW and kvar through a place; `None` for what is in no such network.
    pub fn power(&self, id: &Id) -> Option<Power> {
        Some(self.places[*self.index.get(id)?].power)
    }

    /// Volts at a place now; `None` as well where the plant does not say how many.
    pub fn voltage(&self, id: &Id) -> Option<f64> {
        let place = &self.places[*self.index.get(id)?];
        if place.live { place.nominal } else { Some(0.0) }
    }

    pub fn nominal(&self, id: &Id) -> Option<f64> {
        self.places[*self.index.get(id)?].nominal
    }
}

/// The places that cables join, each part in the order of the plant.
fn parts(places: &[Place]) -> Vec<Vec<usize>> {
    let mut seen = vec![false; places.len()];
    let mut all = Vec::new();
    for first in 0..places.len() {
        if seen[first] {
            continue;
        }
        seen[first] = true;
        let mut part = vec![first];
        let mut next = 0;
        while next < part.len() {
            let place = &places[part[next]];
            for &to in place.into.iter().chain(&place.out) {
                if !std::mem::replace(&mut seen[to], true) {
                    part.push(to);
                }
            }
            next += 1;
        }
        part.sort_unstable();
        all.push(part);
    }
    all
}

/// Marks loads and supplies; false when one of the two is missing. A supply is what nothing feeds.
/// Where there is none, as behind a solar plant, it is what feeds nothing.
fn find_supply(places: &mut [Place], machines: &[Machine], part: &[usize]) -> bool {
    for &i in part {
        let place = &places[i];
        let rated = place.machine.and_then(|m| machines[m].rated).is_some();
        let ends = place.out.is_empty() && !place.into.is_empty();
        places[i].load = ends && place.kind.is_some_and(|k| is_load(k, rated));
    }
    let fits = |p: &Place| {
        let never = [Kind::Inverter, Kind::Generator, Kind::EarthingSwitch];
        !p.load && p.kind.is_none_or(|k| !k.runs() && !never.contains(&k))
    };
    let first = |p: &Place| fits(p) && p.into.is_empty();
    let last = |p: &Place| fits(p) && p.out.is_empty();
    let any = part.iter().any(|&i| first(&places[i]));
    let mut found = false;
    for &i in part {
        let place = &places[i];
        let supply = if any { first(place) } else { last(place) };
        places[i].supply = supply;
        found |= supply;
    }
    found && part.iter().any(|&i| places[i].load)
}

/// Voltages spread along the cables, but not through a transformer.
fn nominals(places: &mut [Place], machines: &[Machine]) {
    let transforms = |p: &Place| p.kind == Some(Kind::Transformer);
    let mut all: BTreeMap<usize, f64> = BTreeMap::new();
    let mut open = Vec::new();
    for (i, place) in places.iter().enumerate() {
        let Some(machine) = place.machine.map(|m| &machines[m]) else {
            continue;
        };
        if transforms(place) {
            let sides = [
                (&place.into, machine.incoming),
                (&place.out, machine.voltage),
            ];
            for (ends, volts) in sides {
                open.extend(ends.iter().filter_map(|&to| Some((to, volts?))));
            }
            all.extend(machine.voltage.map(|v| (i, v)));
        } else if let Some(volts) = machine.voltage {
            all.insert(i, volts);
            open.push((i, volts));
        }
    }
    // what is written counts more than what follows from it
    let written: BTreeSet<usize> = all.keys().copied().collect();
    while let Some((i, volts)) = open.pop() {
        if transforms(&places[i]) {
            continue;
        }
        let known = all.contains_key(&i);
        if known && !written.contains(&i) {
            continue;
        }
        let volts = *all.entry(i).or_insert(volts);
        for &to in places[i].into.iter().chain(&places[i].out) {
            if !all.contains_key(&to) {
                open.push((to, volts));
            }
        }
    }
    for (i, volts) in all {
        places[i].nominal = Some(volts);
    }
}
