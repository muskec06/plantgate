// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Which lines have a voltage, as far as positions and measures tell (D-116). Where they do not,
//! the line is unknown: dead is said only when every switch to what could feed it is known to be
//! open, or a device measures no voltage. This is a picture and no proof that something is dead.

use crate::flow::{NOISE, covers};
use crate::live::status;
use crate::{Live, Status};
use stationowl_core::model::{Connection, Id, Kind, Medium, Plant, Quantity, Tag};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Voltage {
    Earthed,
    Dead,
    Unknown,
    Live,
}

impl Voltage {
    pub fn word(self) -> &'static str {
        match self {
            Voltage::Earthed => "earthed",
            Voltage::Dead => "dead",
            Voltage::Unknown => "unknown",
            Voltage::Live => "live",
        }
    }
}

/// What the lines and busbars of a plant have.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Voltages {
    /// By from and to.
    lines: BTreeMap<(String, String), Voltage>,
    places: BTreeMap<String, Voltage>,
}

impl Voltages {
    /// A line of a screen can stand for several of the plant: it has what the most dangerous one
    /// of them has. `None` for what carries no power.
    pub fn line(&self, from: &str, to: &str, medium: Option<Medium>) -> Option<Voltage> {
        // a line whose medium the plant does not say can be one of these
        if medium.is_some_and(|medium| medium != Medium::Power) {
            return None;
        }
        if let Some(own) = self.lines.get(&(from.to_string(), to.to_string())) {
            return Some(*own);
        }
        let inside = |ends: &(String, String)| covers(from, &ends.0) && covers(to, &ends.1);
        let of = self.lines.iter().filter(|(ends, _)| inside(ends));
        of.map(|(_, voltage)| *voltage).max()
    }

    /// The same of a busbar.
    pub fn place(&self, id: &str) -> Option<Voltage> {
        let of = self.places.iter().filter(|(place, _)| covers(id, place));
        of.map(|(_, voltage)| *voltage).max()
    }
}

/// How two sides of an equipment hang together.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    Closed,
    Open,
    Unknown,
}

/// Groups of ends that are joined.
struct Groups(Vec<usize>);

impl Groups {
    fn of(&self, mut end: usize) -> usize {
        while self.0[end] != end {
            end = self.0[end];
        }
        end
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.of(a), self.of(b));
        self.0[a.max(b)] = a.min(b);
    }
}

/// What is known about a group of joined ends.
#[derive(Clone, Copy, Default)]
struct Known {
    /// Something proves a voltage.
    proven: bool,
    /// A device measures none.
    zero: bool,
    /// It hangs on what normally feeds the plant.
    fed: bool,
    unsure: bool,
    earthed: bool,
}

fn carries_power(connection: &Connection, kinds: &HashMap<&Id, Kind>) -> bool {
    let electrical = |id| kinds.get(id).is_some_and(|kind| kind.is_electrical());
    match connection.medium {
        Some(medium) => medium == Medium::Power,
        None => electrical(&connection.from) || electrical(&connection.to),
    }
}

/// From and to as they are drawn: what hangs on something with `on` comes after it, so that it is
/// on the outgoing side of a switch.
fn drawn(line: &Connection) -> (&Id, &Id) {
    match line.directed {
        true => (&line.from, &line.to),
        false => (&line.to, &line.from),
    }
}

/// On or off as all states of an equipment say it; `None` where one is missing, says neither, or
/// contradicts another.
fn position(kind: Kind, states: &[Option<String>]) -> Option<Status> {
    let mut all = states.iter().map(|state| {
        let state = state.as_deref()?;
        // tripped is open, but a breaker with a fault can be anywhere
        if kind.is_switch() && state == "fault" {
            return None;
        }
        status(kind, state)
    });
    let first = all.next()??;
    all.all(|other| other == Some(first)).then_some(first)
}

pub(crate) fn voltages(plant: &Plant, live: &Live, value: impl Fn(&Id) -> Option<f64>) -> Voltages {
    let kinds: HashMap<&Id, Kind> = plant.equipment.iter().map(|e| (&e.id, e.kind)).collect();
    let lines: Vec<&Connection> = (plant.connections.iter())
        .filter(|c| carries_power(c, &kinds))
        .collect();
    if lines.is_empty() {
        return Voltages::default();
    }
    // every place has two ends, where lines come in and where they go out
    let mut ids: Vec<&Id> = Vec::new();
    let mut number: HashMap<&Id, usize> = HashMap::new();
    for id in lines.iter().flat_map(|c| [&c.from, &c.to]) {
        number.entry(id).or_insert_with(|| {
            ids.push(id);
            ids.len() - 1
        });
    }
    let (into, out) = (|place: usize| 2 * place, |place: usize| 2 * place + 1);

    let mut states: HashMap<&Id, Vec<Option<String>>> = HashMap::new();
    let mut measured: Vec<(usize, Quantity, bool)> = Vec::new();
    for tag in &plant.tags {
        let Some(&place) = number.get(tag.owner()) else {
            continue;
        };
        let raw = value(tag.id());
        match tag {
            Tag::State(s) => {
                let kind = kinds.get(&s.owner).copied();
                // one that tells of a spring or of remote control says nothing about the position
                let can = |wanted| {
                    kind.is_some_and(|k| s.values.iter().any(|v| status(k, v) == Some(wanted)))
                };
                let shown = raw.map(|raw| tag.show(raw));
                let is_off = || {
                    let word = kind.zip(shown.as_deref());
                    word.and_then(|(k, word)| status(k, word)) == Some(Status::Off)
                };
                // a protection that can only say tripped says nothing while it is ready
                if can(Status::On) || can(Status::Off) && is_off() {
                    states.entry(tag.owner()).or_default().push(shown);
                }
            }
            Tag::Measure(m) => {
                if let Some(raw) = raw {
                    let noise = m.range.map_or(0.0, |(low, high)| (high - low) * NOISE);
                    measured.push((place, m.quantity, raw.abs() > noise));
                }
            }
        }
    }
    let stands = |id: &Id| position(*kinds.get(id)?, states.get(id)?);
    let ways: Vec<Way> = (ids.iter())
        .map(|id| match (kinds.get(id), stands(id)) {
            (Some(Kind::Breaker | Kind::Disconnector), Some(Status::On)) => Way::Closed,
            (Some(Kind::Breaker | Kind::Disconnector), Some(Status::Off)) => Way::Open,
            // electronics that stand still are no gap in the line, and while they run both sides
            // are live by that
            (Some(Kind::Breaker | Kind::Disconnector | Kind::Drive | Kind::Inverter), _) => {
                Way::Unknown
            }
            _ => Way::Closed,
        })
        .collect();

    let mut groups = Groups((0..2 * ids.len()).collect());
    // an earth goes along metal only, not through a transformer
    let mut metal = Groups(groups.0.clone());
    // what belongs together when every switch is closed
    let mut parts = Groups(groups.0.clone());
    for line in &lines {
        let (from, to) = drawn(line);
        let (from, to) = (out(number[from]), into(number[to]));
        groups.join(from, to);
        metal.join(from, to);
        parts.join(from, to);
    }
    for (i, way) in ways.iter().enumerate() {
        parts.join(into(i), out(i));
        if *way == Way::Closed {
            groups.join(into(i), out(i));
            let apart = [Kind::Transformer, Kind::Drive, Kind::Inverter];
            if !kinds.get(ids[i]).is_some_and(|kind| apart.contains(kind)) {
                metal.join(into(i), out(i));
            }
        }
    }

    let mut known = vec![Known::default(); 2 * ids.len()];
    for &(place, quantity, some) in &measured {
        let kind = kinds.get(ids[place]).copied();
        let (left, right) = (groups.of(into(place)), groups.of(out(place)));
        match (quantity, kind) {
            // which side it has measured, of the strings or of the grid, nobody knows
            (Quantity::Voltage, Some(Kind::Inverter)) => {}
            (
                Quantity::Voltage | Quantity::Power | Quantity::ApparentPower | Quantity::Current,
                _,
            ) if some => match (kind, ways[place]) {
                (Some(Kind::Inverter), _) => known[right].proven = true,
                (Some(Kind::Drive), _) => known[left].proven = true,
                (_, Way::Closed) => known[left].proven = true,
                // one of the two sides, or the position is wrong
                _ => {
                    known[left].unsure = true;
                    known[right].unsure = true;
                }
            },
            (Quantity::Voltage, _) if ways[place] == Way::Closed => known[left].zero = true,
            _ => {}
        }
    }
    for flow in live
        .flows
        .iter()
        .filter(|f| f.medium == Some(Medium::Power))
    {
        let from = Id::parse(&flow.from).ok();
        if let Some(&from) = from.and_then(|from| number.get(&from)) {
            known[groups.of(out(from))].proven = true;
        }
    }
    let mut earths = vec![false; known.len()];
    for (i, id) in ids.iter().enumerate() {
        match (kinds.get(id), stands(id)) {
            (Some(Kind::EarthingSwitch), Some(Status::On)) => {
                earths[metal.of(into(i))] = true;
                known[groups.of(into(i))].earthed = true;
            }
            // whoever runs has a voltage
            (Some(kind), Some(Status::On)) if kind.runs() => {
                known[groups.of(into(i))].proven = true;
                known[groups.of(out(i))].proven = true;
            }
            (Some(Kind::Inverter | Kind::Generator), None) => {
                known[groups.of(out(i))].unsure = true;
            }
            _ => {}
        }
    }
    feeds(&lines, &ids, &number, &kinds, &parts, |place, end| {
        let own = &mut known[groups.of(end)];
        match place {
            true => own.fed = true,
            false => own.unsure = true,
        }
    });

    let mut found: Vec<Voltage> = (known.iter())
        .map(|k| match k {
            Known { proven: true, .. } => Voltage::Live,
            Known { zero: true, .. } => Voltage::Dead,
            Known { unsure: true, .. } => Voltage::Unknown,
            // whoever earths has made sure that nothing feeds it; the picture cannot tell
            Known {
                fed: true, earthed, ..
            } if *earthed => Voltage::Unknown,
            Known { fed: true, .. } => Voltage::Live,
            _ => Voltage::Dead,
        })
        .collect();
    // behind a switch whose position nobody knows
    loop {
        let mut news = false;
        for (i, _) in ways.iter().enumerate().filter(|(_, w)| **w == Way::Unknown) {
            let (left, right) = (groups.of(into(i)), groups.of(out(i)));
            for (one, other) in [(left, right), (right, left)] {
                if found[one] >= Voltage::Unknown
                    && found[other] == Voltage::Dead
                    && !known[other].zero
                {
                    found[other] = Voltage::Unknown;
                    news = true;
                }
            }
        }
        if !news {
            break;
        }
    }
    let at = |end: usize| match found[groups.of(end)] {
        Voltage::Dead if earths[metal.of(end)] => Voltage::Earthed,
        other => other,
    };
    Voltages {
        lines: (lines.iter())
            .map(|line| {
                let (from, to) = drawn(line);
                let ends = (from.to_string(), to.to_string());
                (ends, at(out(number[from])))
            })
            .collect(),
        places: (ids.iter().enumerate())
            .filter(|(_, id)| !kinds.contains_key(**id))
            .map(|(i, id)| (id.to_string(), at(into(i))))
            .collect(),
    }
}

/// Where the grid is: what nothing feeds, or where there is none, as behind a solar plant, what
/// feeds nothing. It counts as live until something measures that it is not. `tell` gets
/// `true` and its end, or `false` and an end of a network in which no such place is found.
fn feeds(
    lines: &[&Connection],
    ids: &[&Id],
    number: &HashMap<&Id, usize>,
    kinds: &HashMap<&Id, Kind>,
    parts: &Groups,
    mut tell: impl FnMut(bool, usize),
) {
    let (mut comes, mut goes) = (vec![false; ids.len()], vec![false; ids.len()]);
    for line in lines.iter().filter(|line| line.directed) {
        goes[number[&line.from]] = true;
        comes[number[&line.to]] = true;
    }
    // what hangs on a busbar with `on` is neither
    let fits = |i: usize| {
        (comes[i] || goes[i])
            && kinds.get(ids[i]).is_none_or(|kind| {
                !kind.runs() && !matches!(kind, Kind::EarthingSwitch | Kind::Inverter)
            })
    };
    let mut all: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for i in 0..ids.len() {
        all.entry(parts.of(2 * i)).or_default().push(i);
    }
    for part in all.values() {
        let first = part.iter().filter(|&&i| fits(i) && !comes[i]);
        let last = part.iter().filter(|&&i| fits(i) && !goes[i]);
        let (first, last): (Vec<_>, Vec<_>) = (first.collect(), last.collect());
        for i in if first.is_empty() { &last } else { &first } {
            // the side away from the plant
            tell(
                true,
                if first.is_empty() {
                    2 * **i + 1
                } else {
                    2 * **i
                },
            );
        }
        // a network that lives from its own generators needs no grid
        let own = (part.iter().filter_map(|&i| kinds.get(ids[i])))
            .any(|kind| matches!(kind, Kind::Generator | Kind::Inverter));
        if first.is_empty() && last.is_empty() && !own {
            part.iter().for_each(|i| tell(false, 2 * i));
        }
    }
}
