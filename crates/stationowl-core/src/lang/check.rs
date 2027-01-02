// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Checks on the resolved plant: what is well written but cannot be right.

use super::resolve::registers;
use super::{Diagnostic, Origins, Span};
use crate::model::calendar::{quarter_text, week};
use crate::model::{Id, Limit, Op, Order, Plant, Point, SourceKind, Tag, ValueType};
use std::collections::{HashMap, HashSet};

pub fn check(plant: &Plant, origins: &Origins, out: &mut Vec<Diagnostic>) {
    calendar(plant, origins, out);
    unconnected(plant, origins, out);
    limits(plant, origins, out);
    sources(plant, origins, out);
    encodings(plant, origins, out);
    commands(plant, origins, out);
    conditions(plant, origins, out);
}

fn calendar(plant: &Plant, origins: &Origins, out: &mut Vec<Diagnostic>) {
    let Some((_, first)) = origins.periods.first() else {
        return;
    };
    if plant.clock.is_none() {
        let message = "shifts and tariffs need the local time";
        out.push(Diagnostic::error(*first, "P1029", message).hint("time utc +03:00"));
    }
    // without a shift nobody works; without a tariff something is missing
    let all = week(plant.tariffs.iter().flat_map(|t| &t.hours));
    if let Some(quarter) = all.iter().position(|n| *n == 0)
        && let Some((_, span)) = origins.periods.iter().find(|(tariff, _)| *tariff)
    {
        let message = format!("there is no tariff at {}", quarter_text(quarter));
        out.push(
            Diagnostic::warning(*span, "P1030", message)
                .hint("add the hours to a tariff: a second line with its name"),
        );
    }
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
    let alarms = plant.alarms.iter().map(|a| (&a.tag, &a.limit));
    let alarms = alarms.zip(origins.limits.iter().copied());
    let conditions = plant.conditions.iter().map(|c| (&c.tag, &c.limit));
    let conditions = conditions.zip(origins.conditions.iter().map(|(_, limit)| *limit));
    for ((tag, limit), span) in alarms.chain(conditions) {
        if let Limit::Number(limit, _) = limit
            && let Some((Some((low, high)), unit)) = ranges.get(tag)
            && !(*low..=*high).contains(limit)
        {
            let message =
                format!("limit {limit} is outside the range {low}..{high} {unit} of {tag}");
            out.push(Diagnostic::error(span, "P1009", message));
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
    let mut topics: HashMap<(&str, &str, Option<&str>), &Id> = HashMap::new();
    type Shape<'a> = (&'a str, Option<&'a str>, &'a Id);
    let mut shapes: HashMap<&str, Vec<Shape>> = HashMap::new();
    let mut hidden: HashSet<&str> = HashSet::new();
    let mut brokers: HashMap<&str, (SourceKind, bool)> = HashMap::new();
    let mut fed: HashSet<&Id> = HashSet::new();
    for (source, span) in plant.sources.iter().zip(&origins.sources) {
        let tag = &source.tag;
        if !fed.insert(tag) {
            let message = format!("{tag} already has a source");
            out.push(Diagnostic::error(*span, "P1012", message));
            continue;
        }
        let device = source.device.as_str();
        let register = match &source.point {
            Point::Register(register) => register,
            Point::Topic(topic) => {
                // the message must not repeat it, for it ends up in logs
                if device.contains('@') && hidden.insert(device) {
                    let message = "a user or password in the address of a broker";
                    out.push(
                        Diagnostic::error(*span, "P1026", message)
                            .hint("write host:port only; user and password stand in variables, see docs/LANGUAGE.md"),
                    );
                }
                let (kind, told) = brokers.entry(device).or_insert((source.kind, false));
                if *kind != source.kind && !std::mem::replace(told, true) {
                    // the other way round a password would go without TLS after all
                    let message = format!(
                        "{tag} comes over '{}', others from there over '{kind}'",
                        source.kind
                    );
                    out.push(
                        Diagnostic::error(*span, "P1027", message)
                            .hint("write 'mqtt tls' for all values of this broker"),
                    );
                }
                let place = (device, topic.name.as_str(), topic.field.as_deref());
                if let Some(other) = topics.insert(place, tag) {
                    let message = format!("{tag} and {other} both read {}", topic.place());
                    out.push(
                        Diagnostic::error(*span, "P1011", message)
                            .hint("a field, or {unit} or {tag} in the topic, tells them apart"),
                    );
                }
                let parts = shapes.entry(place.1).or_default();
                let (field, other) = (topic.field.as_deref(), parts.iter());
                let mut other = other.filter(|(broker, ..)| *broker == device);
                if let Some((_, before, other)) = other.find(|p| within(p.1, field)) {
                    let long = field.max(*before).unwrap_or_default();
                    let message =
                        format!("{tag} and {other} cannot both be told by {}", topic.name);
                    out.push(Diagnostic::error(*span, "P1011", message).hint(format!(
                        "where the payload has a field '{long}' there is no value around it"
                    )));
                }
                parts.push((device, field, tag));
                continue;
            }
        };
        let address = &register.address;
        for number in address.number..address.number + registers(register.value_type) {
            let area = address.area.as_str();
            let place = (
                source.kind,
                device,
                register.station,
                area,
                number,
                address.bit,
            );
            if let Some(other) = places.insert(place, tag) {
                let message = format!("{tag} and {other} both read {area} {number}");
                let hint = format!("on {device} station {}", register.station);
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

/// Whether one of two different fields of a payload lies in the other one: `value` cannot be a
/// number when there is a `value.bar`. No field is the whole payload.
fn within(a: Option<&str>, b: Option<&str>) -> bool {
    let inside = |outer: Option<&str>, inner: Option<&str>| match (outer, inner) {
        (None, Some(_)) => true,
        (Some(outer), Some(inner)) => {
            (inner.strip_prefix(outer)).is_some_and(|rest| rest.starts_with('.'))
        }
        _ => false,
    };
    inside(a, b) || inside(b, a)
}

/// A value whose range does not fit its registers would stop moving at their limit.
fn encodings(plant: &Plant, origins: &Origins, out: &mut Vec<Diagnostic>) {
    let tags: HashMap<&Id, &Tag> = plant.tags.iter().map(|t| (t.id(), t)).collect();
    for (source, span) in plant.sources.iter().zip(&origins.sources) {
        let range = match tags.get(&source.tag) {
            Some(Tag::Measure(m)) => m.range,
            Some(Tag::State(s)) => Some((0.0, s.values.len() as f64 - 1.0)),
            None => None,
        };
        let Some(register) = source.register() else {
            continue;
        };
        let limits = match register.value_type {
            ValueType::U16 => (0.0, f64::from(u16::MAX)),
            ValueType::I16 => (f64::from(i16::MIN), f64::from(i16::MAX)),
            ValueType::U32 => (0.0, f64::from(u32::MAX)),
            ValueType::I32 => (f64::from(i32::MIN), f64::from(i32::MAX)),
            ValueType::U64 => (0.0, u64::MAX as f64),
            ValueType::I64 => (i64::MIN as f64, i64::MAX as f64),
            ValueType::F32 | ValueType::F64 => continue,
            ValueType::Bool => (0.0, 1.0),
        };
        let Some((low, high)) = range else {
            continue;
        };
        let value = |raw: f64| raw * source.scale + source.offset;
        let (a, b) = (value(limits.0), value(limits.1));
        let (least, most) = (a.min(b), a.max(b));
        // a range may end where the registers end; do not fail on the last bit of a float
        let slack = source.scale.abs() / 2.0;
        if low < least - slack || high > most + slack {
            let kind = register.value_type;
            let message = format!(
                "{} runs from {low} to {high}, but this {kind} holds {least} to {most}",
                source.tag
            );
            out.push(
                Diagnostic::warning(*span, "P1018", message)
                    .hint("change the type, the scale or the range"),
            );
        }
    }
}

/// One place for one command, and a state that tells whether it was carried out.
fn commands(plant: &Plant, origins: &Origins, out: &mut Vec<Diagnostic>) {
    let mut known: HashSet<(&Id, Order)> = HashSet::new();
    let mut places: HashMap<String, String> = HashMap::new();
    for (command, span) in plant.commands.iter().zip(&origins.commands) {
        let name = command.name();
        if !known.insert((&command.equipment, command.order)) {
            let message = format!("{name} already has a place");
            out.push(Diagnostic::error(*span, "P1002", message));
            continue;
        }
        if let Some(other) = places.insert(command.place(), name.clone()) {
            let message = format!("{name} and {other} both write {}", command.place());
            out.push(
                Diagnostic::error(*span, "P1011", message)
                    .hint("one command would do both; correct the address or the value"),
            );
        }
        if plant.effect_of(command).is_none() {
            let message = format!("no state shows what becomes of {name}");
            let hint = format!(
                "a state on {} that is read from another place than the command is written to",
                command.equipment
            );
            out.push(Diagnostic::warning(*span, "P1022", message).hint(hint));
        }
    }
}

fn conditions(plant: &Plant, origins: &Origins, out: &mut Vec<Diagnostic>) {
    let commands: HashSet<(&Id, Order)> = (plant.commands.iter())
        .map(|c| (&c.equipment, c.order))
        .collect();
    let mut known: HashSet<(&Id, Order, &Id, Op)> = HashSet::new();
    for (condition, (span, _)) in plant.conditions.iter().zip(&origins.conditions) {
        let (equipment, order) = (&condition.equipment, condition.order);
        if !known.insert((equipment, order, &condition.tag, condition.op)) {
            let (tag, op) = (&condition.tag, condition.op);
            let message = format!("{equipment} {order} already has a limit for {tag} {op}");
            out.push(Diagnostic::error(*span, "P1002", message).hint("keep the stricter one"));
        }
        if !commands.contains(&(equipment, order)) {
            let message = format!("there is no command {equipment} {order} to hold back");
            out.push(
                Diagnostic::warning(*span, "P1023", message)
                    .hint("give it a place in a 'command' block"),
            );
        }
    }
}

fn place(origins: &Origins, id: &Id) -> Span {
    origins.ids.get(id).copied().unwrap_or_default()
}
