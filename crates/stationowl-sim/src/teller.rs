// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What the devices of a plant tell their broker, as texts; whoever has a broker publishes them.

use crate::Simulation;
use stationowl_core::json::Json;
use stationowl_core::model::{Plant, Source, SourceKind, Tag};

/// One topic and the values in its payload.
#[derive(Clone, Debug)]
pub struct Told {
    pub topic: String,
    /// The broker keeps the last message for those who come later.
    pub retained: bool,
    /// Seconds between two messages: at most one, and three within the time after which the
    /// shortest of its values is old.
    pub every: f64,
    /// With the names of the values of a state.
    values: Vec<(Source, Option<Vec<String>>)>,
}

/// Everything that one broker hears.
#[derive(Clone, Debug)]
pub struct Teller {
    /// As written in the plant: `10.0.3.5:1883`.
    pub broker: String,
    /// With TLS or without.
    pub kind: SourceKind,
    pub topics: Vec<Told>,
}

impl Teller {
    /// The brokers of a plant and their topics in the order they are first written.
    pub fn all(plant: &Plant) -> Vec<Teller> {
        let mut out: Vec<Teller> = Vec::new();
        let names: std::collections::HashMap<_, _> = (plant.tags.iter())
            .filter_map(|tag| match tag {
                Tag::State(state) => Some((&state.id, &state.values)),
                Tag::Measure(_) => None,
            })
            .collect();
        let mut places = std::collections::HashMap::new();
        for source in &plant.sources {
            let Some(topic) = source.topic() else {
                continue;
            };
            let at = out.iter().position(|t| t.broker == source.device);
            let at = at.unwrap_or_else(|| {
                out.push(Teller {
                    broker: source.device.clone(),
                    kind: source.kind,
                    topics: Vec::new(),
                });
                out.len() - 1
            });
            let topics = &mut out[at].topics;
            let place = *places.entry((at, &topic.name)).or_insert_with(|| {
                topics.push(Told {
                    topic: topic.name.clone(),
                    retained: false,
                    every: 1.0,
                    values: Vec::new(),
                });
                topics.len() - 1
            });
            let told = &mut topics[place];
            told.retained |= topic.retained;
            told.every = told.every.min(topic.stale / 3.0);
            let names = names.get(&source.tag).map(|names| (*names).clone());
            told.values.push((source.clone(), names));
        }
        out
    }

    /// How many values it tells.
    pub fn values(&self) -> usize {
        self.topics.iter().map(|t| t.values.len()).sum()
    }
}

impl Told {
    /// The message of this moment: a number or a word, or an object with the fields of the rows.
    pub fn payload(&self, simulation: &Simulation) -> String {
        let mut whole = Json::Object(Vec::new());
        for (source, names) in &self.values {
            let value = simulation.value(&source.tag).unwrap_or(f64::NAN);
            let raw = (value - source.offset) / source.scale;
            let word = names.as_ref().and_then(|names| names.get(value as usize));
            let json = match word {
                Some(word) => Json::text(word),
                // more digits than any sensor has
                None if raw.is_finite() => Json::Number(format!("{}", (raw * 1e6).round() / 1e6)),
                None => Json::Null,
            };
            match source.topic().and_then(|t| t.field.as_deref()) {
                Some(path) => put(&mut whole, path, json),
                None => {
                    return match json {
                        Json::Text(word) => word,
                        json => json.to_string(),
                    };
                }
            }
        }
        whole.to_string()
    }
}

/// `value.bar` becomes an object in an object.
fn put(json: &mut Json, path: &str, value: Json) {
    let Json::Object(fields) = json else {
        // two rows contradict each other; the language lets no such plant through
        return;
    };
    let Some((first, rest)) = path.split_once('.') else {
        fields.push((path.to_string(), value));
        return;
    };
    let at = fields.iter().position(|(key, _)| key == first);
    let at = at.unwrap_or_else(|| {
        fields.push((first.to_string(), Json::Object(Vec::new())));
        fields.len() - 1
    });
    put(&mut fields[at].1, rest, value);
}
