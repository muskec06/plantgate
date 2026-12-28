// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Checks on the resolved plant: what is well written but cannot be right.

use super::resolve::registers;
use super::{Diagnostic, Origins, Span};
use crate::model::{Id, Limit, Plant, SourceKind, Tag};
use std::collections::{HashMap, HashSet};

pub fn check(plant: &Plant, origins: &Origins, out: &mut Vec<Diagnostic>) {
    unconnected(plant, origins, out);
    limits(plant, origins, out);
    sources(plant, origins, out);
}

fn unconnected(plant: &Plant, origins: &Origins, out: &mut Vec<Diagnostic>) {
    let ends = plant.connections.iter().flat_map(|c| [&c.from, &c.to]);
    let connected: HashSet<&Id> = ends.collect();
    let equipment = plant.equipment.iter().map(|e| &e.id);
    let nodes = plant.nodes.iter().map(|n| &n.id);
    for id in equipment.chain(nodes).filter(|id| !connected.contains(id)) {
        let message = format!("nothing connects to {id}");
        out.push(
            Diagnostic::warning(place(origins, id), "P1006", message)
                .hint("add from, to or on, or a connect line"),
        );
    }
}

fn limits(plant: &Plant, origins: &Origins, out: &mut Vec<Diagnostic>) {
    let mut ranges = HashMap::new();
    for tag in &plant.tags {
        if let Tag::Measure(measure) = tag {
            ranges.insert(&measure.id, (measure.range, measure.unit));
        }
    }
    for (alarm, span) in plant.alarms.iter().zip(&origins.limits) {
        if let Limit::Number(limit, _) = alarm.limit
            && let Some((Some((low, high)), unit)) = ranges.get(&alarm.tag)
            && !(*low..=*high).contains(&limit)
        {
            let tag = &alarm.tag;
            let message =
                format!("limit {limit} is outside the range {low}..{high} {unit} of {tag}");
            out.push(Diagnostic::error(*span, "P1009", message));
        }
    }
}

fn sources(plant: &Plant, origins: &Origins, out: &mut Vec<Diagnostic>) {
    if plant.sources.is_empty() {
        return;
    }
    // One place on a device. A word and single bits of it may be different tags.
    type Place<'a> = (SourceKind, &'a str, u32, &'a str, u32, Option<u8>);
    let mut places: HashMap<Place, &Id> = HashMap::new();
    let mut fed: HashSet<&Id> = HashSet::new();
    for (source, span) in plant.sources.iter().zip(&origins.sources) {
        let tag = &source.tag;
        if !fed.insert(tag) {
            let message = format!("{tag} already has a source");
            out.push(Diagnostic::error(*span, "P1012", message));
            continue;
        }
        let address = &source.address;
        for number in address.number..address.number + registers(source.value_type) {
            let device = source.device.as_str();
            let area = address.area.as_str();
            let place = (
                source.kind,
                device,
                source.station,
                area,
                number,
                address.bit,
            );
            if let Some(other) = places.insert(place, tag) {
                let message = format!("{tag} and {other} both read {area} {number}");
                let hint = format!("on {device} station {}", source.station);
                out.push(Diagnostic::error(*span, "P1011", message).hint(hint));
                break;
            }
        }
    }
    for id in plant
        .tags
        .iter()
        .map(Tag::id)
        .filter(|id| !fed.contains(id))
    {
        let message = format!("{id} has no source");
        out.push(
            Diagnostic::warning(place(origins, id), "P1010", message)
                .hint("other values of this plant have one; it will stay empty"),
        );
    }
}

fn place(origins: &Origins, id: &Id) -> Span {
    origins.ids.get(id).copied().unwrap_or_default()
}
