// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What a screen shows at one moment, taken from the raw values of the tags.

use crate::flow::{Flow, flows};
use crate::volts::{Voltages, voltages};
use stationowl_core::model::{Id, Kind, Plant, Priority, Quantity, Tag};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Running, open, or a closed breaker: something passes.
    On,
    Off,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// With the unit.
    pub text: String,
    /// The highest priority of the conditions that hold.
    pub alarm: Option<Priority>,
    /// Nobody has acknowledged it yet; false where nobody keeps count.
    pub new: bool,
}

/// By model id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub values: HashMap<String, Shown>,
    pub status: HashMap<String, Status>,
    /// Filled part of a tank, 0 to 1.
    pub levels: HashMap<String, f64>,
    /// The highest priority among the values of a piece of equipment.
    pub alarms: BTreeMap<String, (Priority, bool)>,
    pub flows: Vec<Flow>,
    pub voltages: Voltages,
    /// How far a measure is in its range, 0 to 1.
    pub filled: HashMap<String, f64>,
}

impl Live {
    /// `value` gives the raw value of a tag, or nothing when there is none.
    pub fn new(plant: &Plant, value: impl Fn(&Id) -> Option<f64>) -> Live {
        let mut live = Live::default();
        let mut alarms: HashMap<&Id, Vec<_>> = HashMap::new();
        for alarm in &plant.alarms {
            alarms.entry(&alarm.tag).or_default().push(alarm);
        }
        let kinds: HashMap<&Id, Kind> = plant.equipment.iter().map(|e| (&e.id, e.kind)).collect();
        for tag in &plant.tags {
            let Some(raw) = value(tag.id()) else { continue };
            let own = alarms.get(tag.id()).into_iter().flatten();
            let alarm = own.filter(|a| a.is_met(tag, raw)).map(|a| a.priority).max();
            let kind = kinds.get(tag.owner()).copied();
            let owner = tag.owner().to_string();
            let mut text = tag.show(raw);
            match tag {
                Tag::State(_) => {
                    if let Some(status) = kind.and_then(|kind| status(kind, &text)) {
                        live.status.insert(owner, status);
                    }
                }
                Tag::Measure(m) => {
                    if (m.quantity, kind) == (Quantity::Level, Some(Kind::Tank))
                        && let Some((low, high)) = m.range
                    {
                        live.levels.insert(owner, (raw - low) / (high - low));
                    }
                    if let Some((low, high)) = m.range {
                        let part = (raw - low) / (high - low);
                        live.filled.insert(m.id.to_string(), part.clamp(0.0, 1.0));
                    }
                    text = format!("{text} {}", m.unit);
                }
            }
            live.values.insert(
                tag.id().to_string(),
                Shown {
                    text,
                    alarm,
                    new: false,
                },
            );
        }
        live.flows = flows(plant, &live.status, &value);
        live.voltages = voltages(plant, &live, &value);
        live.mark_equipment(plant);
        live
    }

    /// Takes the alarms of the equipment from those of its values; needed again by whoever has
    /// changed `values`.
    pub fn mark_equipment(&mut self, plant: &Plant) {
        self.alarms.clear();
        for tag in &plant.tags {
            let shown = self.values.get(tag.id().as_str());
            if let Some((shown, priority)) = shown.and_then(|s| Some((s, s.alarm?))) {
                let own = self.alarms.entry(tag.owner().to_string());
                let worst = own.or_insert((priority, false));
                *worst = (priority.max(worst.0), shown.new || worst.1);
            }
        }
    }

    /// The same values as they are written in another language: the names of states, and the
    /// comma of a number.
    pub fn in_language(mut self, plant: &Plant, language: &str) -> Live {
        for tag in &plant.tags {
            if let Some(shown) = self.values.get_mut(tag.id().as_str()) {
                match tag {
                    Tag::State(_) => shown.text = plant.translate(language, &shown.text),
                    Tag::Measure(_) if COMMA.contains(&language) => {
                        shown.text = shown.text.replacen('.', ",", 1);
                    }
                    Tag::Measure(_) => {}
                }
            }
        }
        self
    }
}

/// Languages that write 0,5.
const COMMA: &[&str] = &[
    "bg", "cs", "da", "de", "el", "es", "fi", "fr", "hr", "hu", "id", "it", "nb", "nl", "pl", "pt",
    "ro", "ru", "sk", "sl", "sr", "sv", "tr", "uk", "vi",
];

/// What the name of a state says about the equipment; `None` when it says nothing.
pub(crate) fn status(kind: Kind, state: &str) -> Option<Status> {
    match (kind, state) {
        (Kind::EarthingSwitch, "earthed") => Some(Status::On),
        (kind, "closed") if kind.is_switch() => Some(Status::On),
        (kind, "open") if kind.is_switch() => Some(Status::Off),
        // where it stands is what nobody knows then
        (Kind::Disconnector | Kind::EarthingSwitch, "fault" | "tripped") => None,
        (_, "running" | "open" | "on") => Some(Status::On),
        (_, "stopped" | "closed" | "off" | "standby" | "fault" | "tripped") => Some(Status::Off),
        _ => None,
    }
}
