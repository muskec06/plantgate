// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Where something flows, as far as the model and the values prove it (D-087). What starts it is
//! a pump that runs, or a meter, breaker or inverter whose flow or power is above zero. It goes
//! on through equipment only where there is a single way for it, because what goes in must come
//! out; it stops at a stopped pump, a closed valve, and at everything that can store. Where
//! nothing is known nothing flows: a still pipe says "not proven", a moving one is never a guess.

use stationowl_core::model::{Id, Kind, Medium, Plant, Quantity, Tag};
use std::collections::{HashMap, HashSet};

use crate::Status;

/// A connection of the model in which something flows.
#[derive(Clone, Debug, PartialEq)]
pub struct Flow {
    pub from: String,
    pub to: String,
    pub medium: Option<Medium>,
}

impl Flow {
    /// Whether it is in a pipe of a screen, whose ends may be a unit (`HPU`) or a frame of equal
    /// units (`PV/INV01..INV35`).
    pub fn is_in(&self, from: &str, to: &str, medium: Option<Medium>) -> bool {
        self.medium == medium && covers(from, &self.from) && covers(to, &self.to)
    }
}

/// Whether an id is in what a pipe or a frame of a screen is called.
pub(crate) fn covers(name: &str, id: &str) -> bool {
    let inside = |unit: &str| {
        id.strip_prefix(unit)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    let Some((first, last)) = name.split_once("..") else {
        return inside(name);
    };
    let parent = first.rsplit_once('/').map_or("", |(parent, _)| parent);
    let Some(rest) = id.strip_prefix(parent) else {
        return false;
    };
    let own = rest.trim_start_matches('/').split('/').next().unwrap_or("");
    let first = first.rsplit('/').next().unwrap_or(first);
    let number = |name: &str| {
        let word = name.trim_end_matches(|c: char| c.is_ascii_digit());
        name[word.len()..]
            .parse::<u32>()
            .ok()
            .map(|n| (word.to_string(), n))
    };
    match (number(first), number(own), number(last)) {
        (Some(a), Some(x), Some(z)) => a.0 == x.0 && (a.1..=z.1).contains(&x.1),
        _ => false,
    }
}

/// Less than this part of the range is the noise of a transmitter, not a flow.
pub(crate) const NOISE: f64 = 0.005;

/// What an equipment itself says about one medium.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Word {
    Flows,
    /// Shut, or measured to be zero.
    Stands,
    /// Against the arrows: nothing is said about the pipes.
    Back,
}

/// Oil and water in one heat exchanger are two ways.
type Place<'a> = (&'a Id, Option<Medium>);

#[derive(Default)]
struct Joint {
    into: Vec<usize>,
    out: Vec<usize>,
    /// Its own values prove a flow.
    flows: bool,
    /// What comes in goes out: nothing is stored here, nothing hangs on it.
    passes: bool,
}

impl Joint {
    fn all(&self) -> impl Iterator<Item = &usize> {
        self.into.iter().chain(&self.out)
    }
}

fn measured(
    readings: &HashMap<(&Id, Quantity), Vec<(f64, f64)>>,
    id: &Id,
    medium: Option<Medium>,
) -> Option<Word> {
    // the current of a pump says nothing about its water
    let of: &[Quantity] = match medium {
        Some(Medium::Power) => &[Quantity::Power, Quantity::Current],
        _ => &[Quantity::Flow],
    };
    let values = of.iter().find_map(|q| readings.get(&(id, *q)))?;
    Some(if values.iter().any(|(v, noise)| v > noise) {
        Word::Flows
    } else if values.iter().any(|(v, noise)| *v < -noise) {
        Word::Back
    } else {
        Word::Stands
    })
}

/// The connections in which something flows, in the order of the model.
pub(crate) fn flows(
    plant: &Plant,
    status: &HashMap<String, Status>,
    value: impl Fn(&Id) -> Option<f64>,
) -> Vec<Flow> {
    let mut readings: HashMap<(&Id, Quantity), Vec<(f64, f64)>> = HashMap::new();
    for tag in &plant.tags {
        if let Tag::Measure(m) = tag
            && matches!(
                m.quantity,
                Quantity::Flow | Quantity::Power | Quantity::Current
            )
            && let Some(raw) = value(&m.id)
        {
            let noise = m.range.map_or(0.0, |(low, high)| (high - low) * NOISE);
            readings
                .entry((&m.owner, m.quantity))
                .or_default()
                .push((raw, noise));
        }
    }
    let kinds: HashMap<&Id, Kind> = plant.equipment.iter().map(|e| (&e.id, e.kind)).collect();
    let stores = |id: &Id| {
        matches!(
            kinds.get(id),
            Some(Kind::Tank | Kind::Accumulator | Kind::Cylinder)
        )
    };
    // no load ever goes to earth, so a busbar with such a switch still has one way out
    let earths = |id: &Id| kinds.get(id) == Some(&Kind::EarthingSwitch);
    let pipes: Vec<_> = (plant.connections.iter())
        .filter(|c| c.directed && c.medium != Some(Medium::Signal))
        .collect();
    let mut joints: HashMap<Place, Joint> = HashMap::new();
    for (i, pipe) in pipes.iter().enumerate() {
        joints
            .entry((&pipe.from, pipe.medium))
            .or_default()
            .out
            .push(i);
        joints
            .entry((&pipe.to, pipe.medium))
            .or_default()
            .into
            .push(i);
    }
    // what hangs on a header can take and give
    let attached: HashSet<&Id> = (plant.connections.iter())
        .filter(|c| !c.directed && !earths(&c.from) && !earths(&c.to))
        .flat_map(|c| [&c.from, &c.to])
        .collect();

    let mut shut = vec![false; pipes.len()];
    // something comes or goes against the arrow: what is beside it cannot be counted
    let mut back = vec![false; pipes.len()];
    for (&(id, medium), joint) in &mut joints {
        if stores(id) {
            continue;
        }
        let state = status.get(id.as_str());
        let word = match state {
            _ if earths(id) => Some(Word::Stands),
            Some(Status::Off) => Some(Word::Stands),
            _ => measured(&readings, id, medium),
        };
        let pumps = kinds.get(id) == Some(&Kind::Pump) && medium != Some(Medium::Power);
        match word {
            Some(Word::Stands) => joint.all().for_each(|i| shut[*i] = true),
            Some(Word::Back) => {
                joint.all().for_each(|i| back[*i] = true);
                continue;
            }
            Some(Word::Flows) => joint.flows = true,
            None => joint.flows = pumps && state == Some(&Status::On),
        }
        joint.passes = !attached.contains(id);
    }
    for joint in joints.values_mut() {
        let against = joint.all().any(|i| back[*i]);
        joint.passes &= !against;
    }

    // both loops only ever add, so they end, and in whatever order they come to the same
    loop {
        let before = shut.iter().filter(|s| **s).count();
        for joint in joints.values().filter(|j| j.passes) {
            for side in [&joint.into, &joint.out] {
                if !side.is_empty() && side.iter().all(|i| shut[*i]) {
                    joint.all().for_each(|i| shut[*i] = true);
                }
            }
        }
        if shut.iter().filter(|s| **s).count() == before {
            break;
        }
    }
    let mut flowing = vec![false; pipes.len()];
    loop {
        let mut news = false;
        for joint in joints.values() {
            if !joint.flows && !(joint.passes && joint.all().any(|i| flowing[*i])) {
                continue;
            }
            for side in [&joint.into, &joint.out] {
                let mut ways = side.iter().filter(|i| !shut[**i]);
                if let (Some(only), None) = (ways.next(), ways.next())
                    && !flowing[*only]
                    && !back[*only]
                {
                    flowing[*only] = true;
                    news = true;
                }
            }
        }
        if !news {
            break;
        }
    }
    (pipes.iter().zip(flowing))
        .filter(|(_, flows)| *flows)
        .map(|(pipe, _)| Flow {
            from: pipe.from.to_string(),
            to: pipe.to.to_string(),
            medium: pipe.medium,
        })
        .collect()
}
