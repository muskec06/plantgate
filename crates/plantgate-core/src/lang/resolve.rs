// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Statements → model: names get their full ids, lists are combined, defaults are filled in.
//!
//! 1. `expand` lists every statement with the unit it is in.
//! 2. `declare` creates what has a name.
//! 3. `connect_and_attach` looks names up and creates what refers to them.

use super::ast::{self, At, Link, Name, Statement};
use super::{Diagnostic, Span};
use crate::model::{
    Address, Alarm, Connection, Equipment, Id, Limit, Measure, Medium, Node, Plant, PlantUnit,
    Quantity, Source, State, Tag, Unit, ValueType,
};
use std::collections::HashMap;

/// A statement and where it stands.
struct Item<'a> {
    unit: Option<Id>,
    medium: Option<Medium>,
    statement: &'a Statement,
}

/// What a name stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Unit,
    Node,
    Equipment,
    Measure,
    State,
    Alarm,
}

impl Class {
    fn described(self) -> &'static str {
        match self {
            Class::Unit => "a unit",
            Class::Node => "a node",
            Class::Equipment => "an equipment",
            Class::Measure => "a measure",
            Class::State => "a state",
            Class::Alarm => "an alarm",
        }
    }
}

#[derive(Default)]
struct Resolver {
    plant: Plant,
    plant_line: Option<Span>,
    declared: HashMap<Id, (Class, Span)>,
    /// Index into `plant.tags`.
    tags: HashMap<Id, usize>,
    diagnostics: Vec<Diagnostic>,
}

pub fn resolve(statements: &[Statement]) -> (Plant, Vec<Diagnostic>) {
    let mut resolver = Resolver::default();
    let mut items = Vec::new();
    resolver.expand(statements, None, None, &mut items);
    for item in &items {
        resolver.declare(item);
    }
    for item in &items {
        resolver.connect_and_attach(item);
    }
    (resolver.plant, resolver.diagnostics)
}

impl Resolver {
    fn expand<'a>(
        &mut self,
        statements: &'a [Statement],
        unit: Option<&Id>,
        medium: Option<Medium>,
        items: &mut Vec<Item<'a>>,
    ) {
        for statement in statements {
            if let Statement::Unit(block) = statement {
                let id = join(unit, &block.name.value);
                self.add(&id, Class::Unit, block.name.span);
                self.plant.units.push(PlantUnit {
                    id: id.clone(),
                    label: block.label.clone(),
                });
                self.expand(&block.body, Some(&id), block.medium.or(medium), items);
            } else {
                items.push(Item {
                    unit: unit.cloned(),
                    medium,
                    statement,
                });
            }
        }
    }

    /// Records an id; a second use of it is an error.
    fn add(&mut self, id: &Id, class: Class, span: Span) -> bool {
        if self.declared.contains_key(id) {
            let mut diagnostic = Diagnostic::error(span, "P1002", format!("{id} already exists"));
            if class == Class::Alarm {
                diagnostic = diagnostic.hint("give this alarm its own name: name low_low");
            }
            self.diagnostics.push(diagnostic);
            return false;
        }
        self.declared.insert(id.clone(), (class, span));
        true
    }

    fn declare(&mut self, item: &Item) {
        let unit = item.unit.as_ref();
        match item.statement {
            Statement::Plant { label } => {
                if self.plant_line.is_some() {
                    let message = "the plant already has a name";
                    self.diagnostics
                        .push(Diagnostic::error(label.span, "P1002", message));
                }
                self.plant_line = Some(label.span);
                self.plant.label.clone_from(&label.value);
            }
            Statement::Node { names, label } => {
                for name in names {
                    let id = join(unit, &name.value);
                    if self.add(&id, Class::Node, name.span) {
                        let label = label.clone();
                        self.plant.nodes.push(Node { id, label });
                    }
                }
            }
            Statement::Equipment(line) => {
                let properties = line.properties.iter();
                let properties: Vec<_> = properties
                    .map(|(key, value)| (key.value.clone(), value.clone()))
                    .collect();
                for name in &line.names {
                    let id = join(unit, &name.value);
                    if self.add(&id, Class::Equipment, name.span) {
                        self.plant.equipment.push(Equipment {
                            id,
                            kind: line.kind,
                            label: line.label.clone(),
                            properties: properties.clone(),
                        });
                    }
                }
            }
            Statement::Measure(line) => {
                let (number_unit, range) = self.range(line.quantity, line.range.as_ref());
                for name in &line.names {
                    let id = join(unit, &name.value);
                    self.add_tag(
                        name.span,
                        Class::Measure,
                        Tag::Measure(Measure {
                            // the owner is looked up once every name is known
                            owner: id.clone(),
                            id,
                            label: line.label.clone(),
                            quantity: line.quantity,
                            unit: number_unit,
                            range,
                        }),
                    );
                }
            }
            Statement::State(line) => {
                for name in &line.names {
                    let id = join(unit, &name.value);
                    self.add_tag(
                        name.span,
                        Class::State,
                        Tag::State(State {
                            owner: id.clone(),
                            id,
                            label: line.label.clone(),
                            values: line.values.iter().map(|v| v.value.clone()).collect(),
                        }),
                    );
                }
            }
            _ => {}
        }
    }

    fn add_tag(&mut self, span: Span, class: Class, tag: Tag) {
        if self.add(tag.id(), class, span) {
            self.tags.insert(tag.id().clone(), self.plant.tags.len());
            self.plant.tags.push(tag);
        }
    }

    /// The unit and range of a measure; a value in % runs from 0 to 100 unless written.
    fn range(
        &mut self,
        quantity: Quantity,
        range: Option<&ast::Range>,
    ) -> (Unit, Option<(f64, f64)>) {
        let written = range.and_then(|r| r.unit.as_ref());
        if let Some(At { value, span }) = written
            && !quantity.units().contains(value)
        {
            let units: Vec<_> = quantity.units().iter().map(|u| u.word()).collect();
            let message = format!("{quantity} is not measured in {value}");
            self.diagnostics.push(
                Diagnostic::error(*span, "P1007", message)
                    .hint(format!("use {}", units.join(" or "))),
            );
        }
        let unit = written.map_or(quantity.default_unit(), |u| u.value);
        let range = match range {
            Some(range) => Some((range.low, range.high)),
            None => (unit == Unit::Percent).then_some((0.0, 100.0)),
        };
        (unit, range)
    }

    /// Looks a name up in the unit, then in the units around it, then in the plant.
    fn find(&mut self, unit: Option<&Id>, name: &Name) -> Option<(Id, Class)> {
        let mut scope = unit.cloned();
        loop {
            let id = join(scope.as_ref(), &name.value);
            if let Some((class, _)) = self.declared.get(&id) {
                return Some((id, *class));
            }
            match scope {
                Some(inner) => scope = inner.parent(),
                None => break,
            }
        }
        let message = match unit {
            Some(unit) => format!("no '{}' in {unit}", name.value),
            None => format!("no '{}' in the plant", name.value),
        };
        // names as they would be written from here
        let prefix = unit.map_or(String::new(), |u| format!("{u}/"));
        let mut known: Vec<&str> = (self.declared.iter())
            .filter(|(_, (class, _))| *class != Class::Alarm)
            .map(|(id, _)| id.as_str())
            .map(|id| id.strip_prefix(&prefix).unwrap_or(id))
            .collect();
        known.sort_unstable();
        // the right name in another unit beats a similar name in this one
        let ending = format!("/{}", name.value);
        let elsewhere = known.iter().find(|id| id.ends_with(&ending));
        let diagnostic = Diagnostic::error(name.span, "P1001", message);
        let diagnostic = match elsewhere {
            Some(id) => diagnostic.hint(format!("did you mean '{id}'?")),
            None => diagnostic.suggest(&name.value, known),
        };
        self.diagnostics.push(diagnostic);
        None
    }

    fn find_as(&mut self, unit: Option<&Id>, name: &Name, what: &str, ok: &[Class]) -> Option<Id> {
        let (id, class) = self.find(unit, name)?;
        if ok.contains(&class) {
            return Some(id);
        }
        let message = format!("{id} is {}, not {what}", class.described());
        self.diagnostics
            .push(Diagnostic::error(name.span, "P1003", message));
        None
    }

    fn connect_and_attach(&mut self, item: &Item) {
        let unit = item.unit.as_ref();
        match item.statement {
            Statement::Equipment(line) => {
                let medium = line.medium.or(item.medium);
                let mut links = Vec::new();
                for (link, names) in &line.links {
                    for name in names {
                        if let Some(id) = self.find_end(unit, name) {
                            links.push((*link, id));
                        }
                    }
                }
                for name in &line.names {
                    let own = join(unit, &name.value);
                    for (link, other) in &links {
                        let (from, to) = match link {
                            Link::From => (other, &own),
                            Link::To | Link::On => (&own, other),
                        };
                        self.link(from, to, *link != Link::On, medium);
                    }
                }
            }
            Statement::Connect { from, to, medium } => {
                let medium = medium.or(item.medium);
                let from: Vec<_> = from.iter().map(|n| self.find_end(unit, n)).collect();
                let to: Vec<_> = to.iter().map(|n| self.find_end(unit, n)).collect();
                for from in from.iter().flatten() {
                    for to in to.iter().flatten() {
                        self.link(from, to, true, medium);
                    }
                }
            }
            Statement::Measure(line) => self.own(unit, &line.names, &line.owners),
            Statement::State(line) => self.own(unit, &line.names, &line.owners),
            Statement::Alarm(line) => self.alarm(unit, line),
            Statement::Source(block) => self.source(unit, block),
            _ => {}
        }
    }

    fn find_end(&mut self, unit: Option<&Id>, name: &Name) -> Option<Id> {
        let ok = [Class::Equipment, Class::Node];
        self.find_as(unit, name, "an equipment or node", &ok)
    }

    fn link(&mut self, from: &Id, to: &Id, directed: bool, medium: Option<Medium>) {
        self.plant.connections.push(Connection {
            from: from.clone(),
            to: to.clone(),
            directed,
            medium,
        });
    }

    fn own(&mut self, unit: Option<&Id>, names: &[Name], owners: &[Name]) {
        let ok = [Class::Equipment, Class::Node, Class::Unit];
        let what = "an equipment, node or unit";
        let found: Vec<_> = (owners.iter())
            .map(|owner| self.find_as(unit, owner, what, &ok))
            .collect();
        for (i, name) in names.iter().enumerate() {
            let owner = match found.len() {
                0 => unit.cloned(),
                1 => found[0].clone(),
                _ => found[i].clone(),
            };
            let index = self.tags.get(&join(unit, &name.value)).copied();
            if let (Some(index), Some(new)) = (index, owner) {
                match &mut self.plant.tags[index] {
                    Tag::Measure(m) => m.owner = new,
                    Tag::State(s) => s.owner = new,
                }
            }
        }
    }

    fn find_tag(&mut self, unit: Option<&Id>, name: &Name) -> Option<(Id, usize)> {
        let ok = [Class::Measure, Class::State];
        let id = self.find_as(unit, name, "a measure or state", &ok)?;
        let index = self.tags[&id];
        Some((id, index))
    }

    fn alarm(&mut self, unit: Option<&Id>, line: &ast::AlarmLine) {
        for name in &line.tags {
            let Some((tag, index)) = self.find_tag(unit, name) else {
                continue;
            };
            let limit = match (&self.plant.tags[index], &line.limit) {
                (Tag::Measure(m), ast::Limit::Number(amount)) => Limit::Number(
                    amount.number,
                    amount.unit.as_ref().map_or(m.unit, |u| u.value),
                ),
                (Tag::State(_), ast::Limit::State(value)) => Limit::State(value.value.clone()),
                (Tag::Measure(m), ast::Limit::State(value)) => {
                    let message = format!("{tag} is a measure; its limit is a number");
                    let hint = format!("write the limit in {}", m.unit);
                    self.diagnostics
                        .push(Diagnostic::error(value.span, "P1004", message).hint(hint));
                    continue;
                }
                (Tag::State(s), ast::Limit::Number(amount)) => {
                    let message = format!("{tag} is a state; its limit is one of its values");
                    let hint = format!("one of: {}", s.values.join(", "));
                    self.diagnostics
                        .push(Diagnostic::error(amount.span, "P1004", message).hint(hint));
                    continue;
                }
            };
            let short = match &line.name {
                Some(name) => name.value.clone(),
                None => Alarm::default_name(line.op, &limit),
            };
            let id = join(Some(&tag), &short);
            if self.add(&id, Class::Alarm, name.span) {
                self.plant.alarms.push(Alarm {
                    id,
                    tag,
                    op: line.op,
                    limit,
                    priority: line.priority,
                    text: line.text.clone(),
                    delay: line.delay,
                    deadband: line.deadband.as_ref().map(|d| d.number),
                });
            }
        }
    }

    fn source(&mut self, unit: Option<&Id>, block: &ast::SourceBlock) {
        for row in &block.rows {
            let mut address = Address {
                area: row.area.clone(),
                number: row.number.value,
                bit: row.bit,
            };
            for name in &row.names {
                if let Some((tag, _)) = self.find_tag(unit, name) {
                    self.plant.sources.push(Source {
                        tag,
                        kind: block.kind,
                        device: block.device.clone(),
                        station: block.station,
                        address: address.clone(),
                        value_type: row.value_type,
                        scale: row.scale,
                        offset: row.offset,
                    });
                }
                match address.bit {
                    Some(15) => (address.bit, address.number) = (Some(0), address.number + 1),
                    Some(bit) => address.bit = Some(bit + 1),
                    None => address.number += registers(row.value_type),
                }
            }
        }
    }
}

/// How many addresses one value takes.
fn registers(value_type: ValueType) -> u32 {
    match value_type {
        ValueType::U32 | ValueType::I32 | ValueType::F32 => 2,
        ValueType::U16 | ValueType::I16 | ValueType::Bool => 1,
    }
}

/// The parser only lets valid names through, so joining them cannot fail.
fn join(unit: Option<&Id>, name: &str) -> Id {
    Id::join(unit, name).expect("the parser checked the name")
}
