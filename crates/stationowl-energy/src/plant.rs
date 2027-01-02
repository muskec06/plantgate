// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Which tags of a plant tell of energy.

use crate::{Limits, Meter, Millis};
use stationowl_core::model::{Id, Measure, Plant, Quantity, Tag, Unit, Value};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Counter,
    /// Added up from a power, because nothing counts there.
    Power,
}

/// A tag from which an energy follows.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub tag: Id,
    pub owner: Id,
    pub origin: Origin,
    /// kvarh, not kWh.
    pub reactive: bool,
    /// A counter of what goes against the arrows; its `forward` is that.
    pub given: bool,
    /// The value of the tag times this is in kW, kvar, kWh or kvarh.
    pub factor: f64,
    pub limits: Limits,
}

impl Source {
    pub fn meter(&self, longest: Millis) -> Meter {
        match self.origin {
            Origin::Counter => Meter::counter(self.limits, longest),
            Origin::Power => Meter::power(longest),
        }
    }
}

fn factor(unit: Unit) -> f64 {
    match unit {
        Unit::Megawatt
        | Unit::MegavoltAmpereReactive
        | Unit::MegavoltAmpere
        | Unit::MegawattHour
        | Unit::MegavarHour => 1000.0,
        _ => 1.0,
    }
}

/// In the order of the plant. Where an equipment has a counter its power is not added up as well.
pub fn sources(plant: &Plant) -> Vec<Source> {
    let measures = || {
        plant.tags.iter().filter_map(|tag| match tag {
            Tag::Measure(m) => Some(m),
            Tag::State(_) => None,
        })
    };
    let mut counts: Vec<(&Id, bool)> = Vec::new();
    let mut most: HashMap<(&Id, bool), f64> = HashMap::new();
    for m in measures() {
        match kind(m) {
            Some((Origin::Counter, reactive)) => counts.push((&m.owner, reactive)),
            Some((Origin::Power, reactive)) => {
                if let Some((low, high)) = m.range {
                    let highest = most.entry((&m.owner, reactive)).or_default();
                    *highest = highest.max(low.abs().max(high.abs()) * factor(m.unit));
                }
            }
            None => {}
        }
    }
    // without a measured power what stands on the plate is a help
    for equipment in &plant.equipment {
        if let Some((_, Value::Number(value, unit))) =
            (equipment.properties.iter()).find(|(key, _)| key == "rated")
        {
            for reactive in [false, true] {
                let rated = value * unit.map_or(1.0, factor);
                most.entry((&equipment.id, reactive)).or_insert(rated);
            }
        }
    }
    let scales: HashMap<&Id, f64> = (plant.sources.iter().map(|s| (&s.tag, s.scale))).collect();
    let found = measures().filter_map(|m| {
        let (origin, reactive) = kind(m)?;
        let place = (&m.owner, reactive);
        if origin == Origin::Power && counts.contains(&place) {
            return None;
        }
        let factor = factor(m.unit);
        Some(Source {
            tag: m.id.clone(),
            owner: m.owner.clone(),
            origin,
            reactive,
            given: m.given,
            factor,
            limits: Limits {
                most: most.get(&place).copied(),
                step: scales.get(&m.id).map_or(0.0, |s| s.abs()) * factor,
            },
        })
    });
    found.collect()
}

fn kind(measure: &Measure) -> Option<(Origin, bool)> {
    match measure.quantity {
        Quantity::Energy => Some((Origin::Counter, false)),
        Quantity::ReactiveEnergy => Some((Origin::Counter, true)),
        Quantity::Power => Some((Origin::Power, false)),
        Quantity::ReactivePower => Some((Origin::Power, true)),
        _ => None,
    }
}
