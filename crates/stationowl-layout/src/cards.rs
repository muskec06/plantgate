// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The few measures of a screen that are shown large beside it (D-088).

use crate::Scene;
use stationowl_core::model::{Id, Plant, Priority, Quantity, Tag};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

/// As many as one look takes in.
const MOST: usize = 4;

/// The tags of the cards, in the order of the plant. First what has an alarm, by its priority:
/// there the author has said what matters. Then one of each other quantity, power and flow first. Counters and the
/// values of repeated units stay out, unless the screen has nothing else.
pub fn cards(plant: &Plant, scene: &Scene) -> Vec<Id> {
    let mut alarmed: HashMap<&Id, Priority> = HashMap::new();
    for alarm in &plant.alarms {
        let worst = alarmed.entry(&alarm.tag).or_insert(alarm.priority);
        *worst = alarm.priority.max(*worst);
    }
    let shown: HashSet<&str> = scene.values.iter().map(|v| v.tag.as_str()).collect();
    let equal: HashSet<&str> = (plant.units.iter())
        .filter(|unit| unit.template.is_some())
        .map(|unit| unit.id.as_str())
        .collect();
    let repeated = |id: &Id| {
        let id = id.as_str();
        id.match_indices('/')
            .any(|(at, _)| equal.contains(&id[..at]))
    };
    let mut all: Vec<_> = (plant.tags.iter().enumerate())
        .filter_map(|(at, tag)| match tag {
            Tag::Measure(m) if shown.contains(m.id.as_str()) => Some((at, m)),
            _ => None,
        })
        .filter(|(_, m)| {
            !matches!(
                m.quantity,
                Quantity::Hours | Quantity::Energy | Quantity::ReactiveEnergy
            )
        })
        .collect();
    if all.iter().any(|(_, m)| !repeated(&m.id)) {
        all.retain(|(_, m)| !repeated(&m.id));
    }
    // what the plant is there for: its power or its flow
    let yields = |q: Quantity| matches!(q, Quantity::Power | Quantity::Flow);
    all.sort_by_key(|(at, m)| (Reverse(alarmed.get(&m.id)), !yields(m.quantity), *at));
    let mut seen: HashSet<Quantity> = HashSet::new();
    all.retain(|(_, m)| seen.insert(m.quantity) || alarmed.contains_key(&m.id));
    all.truncate(MOST);
    all.sort_by_key(|(at, _)| *at);
    all.into_iter().map(|(_, m)| m.id.clone()).collect()
}
