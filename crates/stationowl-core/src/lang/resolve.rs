// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Statements → model: names get their full ids, lists are combined, defaults are filled in.
//!
//! 1. `expand` lists every statement with the unit it is in; a `use` puts the statements of its
//!    template there once per instance.
//! 2. `declare` creates what has a name.
//! 3. `set` lines change equipment and measures.
//! 4. `connect_and_attach` looks names up and creates what refers to them, alarms among it.
//! 5. `set` lines change alarms.

use super::ast::{self, At, Change, Link, Name, RowPoint, Shift, Statement, UnitBlock};
use super::parser::PARTS;
use super::{Diagnostic, Span};
use crate::model::calendar::{Period, quarter_text, week};
use crate::model::report::Report;
use crate::model::service::{Counted, Every, Interval, Service};
use crate::model::{
    Address, Alarm, Allowance, Command, Condition, Connection, Equipment, Id, Limit, Measure,
    Medium, Node, Op, Order, Plant, PlantUnit, Point, Quantity, Register, ScreenHint, Source,
    State, Tag, Topic, Unit, Value, ValueType,
};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

/// A statement and where it stands.
struct Item<'a> {
    unit: Option<Id>,
    medium: Option<Medium>,
    /// From the instances it is in.
    shift: Shift,
    /// Instead of the device in the statement, from the `use` that is furthest out.
    device: Option<&'a str>,
    statement: &'a Statement,
}

impl<'a> Item<'a> {
    /// The device of a source or of commands.
    fn device(&self) -> Option<&'a str> {
        let written = match self.statement {
            Statement::Source(block) => &block.device,
            Statement::Command(block) => &block.device,
            _ => return None,
        };
        Some(self.device.unwrap_or(written))
    }
}

/// Where the elements of a plant were written. An element of a template points into the template.
#[derive(Clone, Debug, Default)]
pub struct Origins {
    /// Units, nodes, equipment, tags and alarms.
    pub ids: HashMap<Id, Span>,
    /// The limit of each alarm, in the order of `Plant::alarms`.
    pub limits: Vec<Span>,
    /// In the order of `Plant::connections`.
    pub connections: Vec<Span>,
    /// In the order of `Plant::sources`.
    pub sources: Vec<Span>,
    /// In the order of `Plant::commands`.
    pub commands: Vec<Span>,
    /// The equipment and the limit, in the order of `Plant::conditions`.
    pub conditions: Vec<(Span, Span)>,
    /// Every line of a shift or, with `true`, of a tariff.
    pub periods: Vec<(bool, Span)>,
    /// In the order of `Plant::allowed`.
    pub allowed: Vec<Span>,
}

pub struct Resolved {
    pub plant: Plant,
    pub origins: Origins,
    pub diagnostics: Vec<Diagnostic>,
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
    Service,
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
            Class::Service => "a service",
        }
    }
}

#[derive(Default)]
struct Resolver<'a> {
    plant: Plant,
    origins: Origins,
    named: bool,
    templates: HashMap<&'a str, &'a UnitBlock>,
    used: HashSet<&'a str>,
    declared: HashMap<Id, Class>,
    /// Index into `plant.tags`.
    tags: HashMap<Id, usize>,
    diagnostics: Vec<Diagnostic>,
}

pub fn resolve(statements: &[Statement]) -> Resolved {
    let mut resolver = Resolver::default();
    for statement in statements {
        if let Statement::Template(template) = statement {
            let At { value, span } = &template.name;
            if resolver.templates.insert(value, template).is_some() {
                let message = format!("template {value} already exists");
                resolver.error(*span, "P1002", message);
            }
        }
    }
    let mut items = Vec::new();
    let top = Scope::default();
    resolver.expand(statements, &top, &mut items);
    for item in &items {
        resolver.declare(item);
    }
    // an outer unit has the last word over what a template says
    let mut sets: Vec<&Item> = (items.iter())
        .filter(|i| matches!(i.statement, Statement::Set(_)))
        .collect();
    sets.sort_by_key(|i| Reverse(i.unit.as_ref().map_or(0, |u| u.as_str().split('/').count())));
    for item in &sets {
        resolver.set(item, false);
    }
    for item in &items {
        resolver.connect_and_attach(item);
    }
    // what belongs to an equipment is known only now
    for item in &items {
        if let Statement::Service(line) = item.statement {
            resolver.service(item.unit.as_ref(), line);
        }
    }
    for item in &sets {
        resolver.set(item, true);
    }
    // last, because alarms can be named too
    for item in &items {
        if let Statement::Report(line) = item.statement {
            resolver.report(line);
        }
        if let Statement::Allow { rule, on, reason } = item.statement {
            resolver.allow(item.unit.as_ref(), rule, on, reason);
        }
    }
    for statement in statements {
        if let Statement::Template(template) = statement
            && !resolver.used.contains(template.name.value.as_str())
        {
            let message = format!("template {} is never used", template.name.value);
            let hint = "its lines are not checked until a 'use' names it";
            let warning = Diagnostic::warning(template.name.span, "P1015", message).hint(hint);
            resolver.diagnostics.push(warning);
        }
    }
    Resolved {
        plant: resolver.plant,
        origins: resolver.origins,
        diagnostics: resolver.diagnostics,
    }
}

/// Where statements are being expanded.
#[derive(Clone, Default)]
struct Scope<'a> {
    unit: Option<Id>,
    medium: Option<Medium>,
    shift: Shift,
    /// Templates being expanded, to catch one that contains itself.
    open: Vec<&'a str>,
}

impl<'a> Resolver<'a> {
    fn error(&mut self, span: Span, code: &'static str, message: impl Into<String>) {
        self.diagnostics
            .push(Diagnostic::error(span, code, message));
    }

    fn expand(
        &mut self,
        statements: &'a [Statement],
        scope: &Scope<'a>,
        items: &mut Vec<Item<'a>>,
    ) {
        for statement in statements {
            match statement {
                Statement::Unit(block) => {
                    let mut inner = scope.clone();
                    inner.medium = block.medium.or(scope.medium);
                    let name = &block.name;
                    self.enter(
                        &mut inner,
                        &name.value,
                        name.span,
                        &block.label,
                        (None, block.screen),
                    );
                    self.expand(&block.body, &inner, items);
                }
                Statement::Use(block) => self.instances(block, scope, items),
                Statement::Template(_) => {}
                _ => items.push(Item {
                    unit: scope.unit.clone(),
                    medium: scope.medium,
                    shift: scope.shift,
                    device: None,
                    statement,
                }),
            }
        }
    }

    /// Creates a unit and moves the scope into it. `made`: its template and its screen hint.
    fn enter(
        &mut self,
        scope: &mut Scope,
        name: &str,
        span: Span,
        label: &str,
        made: (Option<&str>, Option<ScreenHint>),
    ) {
        let id = join(scope.unit.as_ref(), name);
        self.add(&id, Class::Unit, span);
        self.plant.units.push(PlantUnit {
            id: id.clone(),
            label: label.to_string(),
            template: made.0.map(str::to_string),
            screen: made.1,
        });
        scope.unit = Some(id);
    }

    fn instances(
        &mut self,
        block: &'a ast::UseBlock,
        scope: &Scope<'a>,
        items: &mut Vec<Item<'a>>,
    ) {
        let At { value: name, span } = &block.template;
        let Some(template) = self.templates.get(name.as_str()).copied() else {
            let mut known: Vec<_> = self.templates.keys().copied().collect();
            known.sort_unstable();
            let message = format!("no template '{name}'");
            self.diagnostics
                .push(Diagnostic::error(*span, "P1001", message).suggest(name, known));
            return;
        };
        self.used.insert(name);
        if scope.open.contains(&name.as_str()) {
            self.error(*span, "P1014", format!("template {name} contains itself"));
            return;
        }
        let base = block.name.as_ref().unwrap_or(&block.template);
        let label = if block.label.is_empty() {
            &template.label
        } else {
            &block.label
        };
        let made = (Some(name.as_str()), block.screen.or(template.screen));
        let count = block.count.unwrap_or(1);
        let width = count.to_string().len();
        for index in 0..count {
            let mut inner = scope.clone();
            inner.open.push(name);
            inner.medium = template.medium.or(scope.medium);
            inner.shift.station += block.offset.station + index * block.step.station;
            inner.shift.address += block.offset.address + index * block.step.address;
            let number = index + 1;
            if block.count.is_none() {
                self.enter(&mut inner, &base.value, base.span, label, made);
            } else {
                let label = if label.is_empty() {
                    String::new()
                } else {
                    format!("{label} {number}")
                };
                let name = format!("{}{number:0width$}", base.value);
                self.enter(&mut inner, &name, base.span, &label, made);
            }
            let start = items.len();
            self.expand(&template.body, &inner, items);
            let device = match &block.device {
                Some(new) => match self.one_device(template, new.span, &items[start..]) {
                    Some(old) => Some((old, new.value.as_str())),
                    None => return,
                },
                None => None,
            };
            self.expand(&block.body, &inner, items);
            if let Some((old, new)) = device {
                for item in &mut items[start..] {
                    if item.device() == Some(old) {
                        item.device = Some(new);
                    }
                }
            }
        }
    }

    /// The device that `use … device` replaces.
    fn one_device(
        &mut self,
        template: &UnitBlock,
        span: Span,
        items: &[Item<'a>],
    ) -> Option<&'a str> {
        let mut devices: Vec<_> = items.iter().filter_map(Item::device).collect();
        devices.sort_unstable();
        devices.dedup();
        if let [one] = devices[..] {
            return Some(one);
        }
        let name = &template.name.value;
        let (message, hint) = if devices.is_empty() {
            let message = format!("template {name} has no source, so it has no device to replace");
            (message, "write a source below this 'use'")
        } else {
            let message = format!("template {name} has {} devices", devices.len());
            (
                message,
                "leave to the template only what is read from one device",
            )
        };
        self.diagnostics
            .push(Diagnostic::error(span, "P1024", message).hint(hint));
        None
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
        self.declared.insert(id.clone(), class);
        self.origins.ids.insert(id.clone(), span);
        true
    }

    fn allow(&mut self, unit: Option<&Id>, rule: &Name, on: &[Name], reason: &str) {
        let known = super::CODES.iter().map(|c| c.code);
        if !(rule.value.starts_with('R') && known.clone().any(|c| c == rule.value)) {
            let message = format!("there is no rule '{}'", rule.value);
            let rules = known.filter(|c| c.starts_with('R'));
            let diagnostic = Diagnostic::error(rule.span, "P1020", message);
            self.diagnostics
                .push(diagnostic.suggest(&rule.value, rules));
            return;
        }
        let places: Vec<Option<Id>> = if on.is_empty() {
            vec![unit.cloned()]
        } else {
            let find = |name| self.find(unit, name).map(|(id, _)| Some(id));
            on.iter().filter_map(find).collect()
        };
        for at in places {
            self.plant.allowed.push(Allowance {
                rule: rule.value.clone(),
                at,
                reason: reason.to_string(),
            });
            self.origins.allowed.push(rule.span);
        }
    }

    fn text(&mut self, one: &ast::Translation) {
        let language = &one.language.value;
        let texts = self.plant.texts.entry(language.clone()).or_default();
        let old = texts.entry(one.of.clone()).or_insert(one.text.clone());
        if *old != one.text {
            let message = format!("\"{}\" is already \"{old}\" in '{language}'", one.of);
            let diagnostic = Diagnostic::error(one.language.span, "P1019", message)
                .hint("a text is translated once and holds wherever it is used");
            self.diagnostics.push(diagnostic);
        }
    }

    /// A second line with the same name adds its hours.
    fn period(&mut self, line: &ast::PeriodLine) {
        let (kind, periods) = match line.tariff {
            true => ("tariff", &mut self.plant.tariffs),
            false => ("shift", &mut self.plant.shifts),
        };
        let (name, span) = (&line.name.value, line.name.span);
        let taken = week(periods.iter().flat_map(|p| &p.hours));
        let mut both = week([&line.hours]).into_iter().zip(&taken);
        let mut wrong = None;
        if let Some(quarter) = both.position(|(new, old)| new > 0 && *old > 0) {
            let message = format!("a {kind} is there already at {}", quarter_text(quarter));
            wrong = Some(("P1028", message, "every quarter of an hour has one at most"));
        }
        let old = periods.iter_mut().find(|p| p.name == *name);
        let label = &line.label;
        match old {
            Some(old) => {
                if !label.is_empty() && !old.label.is_empty() && *label != old.label {
                    let message = format!("{name} is already \"{}\"", old.label);
                    wrong = Some(("P1002", message, "write the text once"));
                }
                if old.label.is_empty() {
                    old.label.clone_from(label);
                }
                old.hours.push(line.hours);
            }
            None => periods.push(Period {
                name: name.clone(),
                label: label.clone(),
                hours: vec![line.hours],
            }),
        }
        if let Some((code, message, hint)) = wrong {
            let diagnostic = Diagnostic::error(span, code, message).hint(hint);
            self.diagnostics.push(diagnostic);
        }
        self.origins.periods.push((line.tariff, span));
    }

    fn report(&mut self, line: &ast::ReportLine) {
        let At { value: name, span } = &line.name;
        if self.plant.reports.iter().any(|r| r.name == *name) {
            self.error(*span, "P1002", format!("report {name} already exists"));
            return;
        }
        let mut all = |names: &[Name], what, class| {
            let mut out: Vec<Id> = Vec::new();
            for name in names {
                let Some(id) = self.find_as(None, name, what, &[class]) else {
                    continue;
                };
                if out.contains(&id) {
                    self.error(name.span, "P1002", format!("{id} is there already"));
                } else {
                    out.push(id);
                }
            }
            out
        };
        let of = all(&line.of, "a unit", Class::Unit);
        let values = all(&line.values, "a measure", Class::Measure);
        self.plant.reports.push(Report {
            name: name.clone(),
            label: line.label.clone(),
            each: line.each,
            of,
            values,
        });
    }

    fn service(&mut self, unit: Option<&Id>, line: &ast::ServiceLine) {
        for name in &line.on {
            let Some(equipment) = self.find_as(unit, name, "an equipment", &[Class::Equipment])
            else {
                continue;
            };
            let Some(every) = self.every(unit, &line.every, &equipment, name.span) else {
                // a wrong `of` is told once and not for every equipment
                match line.every.iter().any(|limit| limit.of.is_some()) {
                    true => return,
                    false => continue,
                }
            };
            let id = join(Some(&equipment), &line.name.value);
            if self.add(&id, Class::Service, name.span) {
                self.plant.services.push(Service {
                    id,
                    equipment,
                    text: line.text.clone(),
                    every,
                    soon: line.soon.unwrap_or(Service::SOON),
                });
            }
        }
    }

    /// The limits of a service and what counts for each of them.
    fn every(
        &mut self,
        unit: Option<&Id>,
        limits: &[ast::EveryLimit],
        equipment: &Id,
        span: Span,
    ) -> Option<Vec<Every>> {
        let mut out = Vec::new();
        for limit in limits {
            let of = match (&limit.of, limit.interval.is_time()) {
                (_, true) => None,
                (None, _) => Some(self.counted(limit.interval, equipment, span)?),
                (Some(name), _) => {
                    let ok = [Class::Equipment, Class::Measure, Class::State];
                    let of = self.find_as(unit, name, "something that runs", &ok)?;
                    Some(self.counted(limit.interval, &of, name.span)?)
                }
            };
            out.push(Every {
                amount: limit.amount,
                interval: limit.interval,
                of,
            });
        }
        Some(out)
    }

    /// What tells of the hours, starts or closings of an equipment, or whether this tag does.
    /// A counter of hours in the device comes first: it counts also while nobody looks.
    fn counted(&mut self, interval: Interval, of: &Id, span: Span) -> Option<Counted> {
        let own = |tag: &&Tag| tag.id() == of || tag.owner() == of;
        let tags = self.plant.tags.iter().filter(own);
        let (mut counters, mut states) = (Vec::new(), Vec::new());
        for tag in tags {
            let id = tag.id().clone();
            match tag {
                Tag::Measure(m) if interval == Interval::Hours && m.quantity == Quantity::Hours => {
                    counters.push(Counted {
                        tag: id,
                        value: None,
                    });
                }
                Tag::State(s) => states.extend(interval.value(&s.values).map(|value| Counted {
                    tag: id,
                    value: Some(value),
                })),
                Tag::Measure(_) => {}
            }
        }
        let mut found = if counters.is_empty() {
            states
        } else {
            counters
        };
        let (code, message, hint) = match found.len() {
            1 => return found.pop(),
            0 => {
                let (what, hint) = match interval {
                    Interval::Closings => ("how often {} closes", "a state on it with 'closed'"),
                    Interval::Starts => (
                        "how often {} starts",
                        "a state on it with 'running' or 'on'; or name what runs: 100 starts of P1",
                    ),
                    _ => (
                        "how long {} runs",
                        "a measure of hours on it, or a state with 'running' or 'on'; \
                         or name what runs: 2000 h of P1",
                    ),
                };
                let what = what.replace("{}", of.as_str());
                ("P1031", format!("nothing tells {what}"), hint.to_string())
            }
            _ => {
                let names: Vec<&str> = found.iter().map(|c| c.tag.as_str()).collect();
                let message = format!("{} count this for {of}", names.join(" and "));
                let hint = format!("name one: {interval} of {}", names[0]);
                ("P1032", message, hint)
            }
        };
        self.diagnostics
            .push(Diagnostic::error(span, code, message).hint(hint));
        None
    }

    fn declare(&mut self, item: &Item) {
        let unit = item.unit.as_ref();
        match item.statement {
            Statement::Plant { label } => {
                if std::mem::replace(&mut self.named, true) {
                    self.error(label.span, "P1002", "the plant already has a name");
                }
                self.plant.label.clone_from(&label.value);
            }
            Statement::Text(text) => self.text(text),
            Statement::Time(clock) => {
                if self.plant.clock.replace(clock.value).is_some() {
                    self.error(clock.span, "P1002", "the plant already has a time");
                }
            }
            Statement::Period(line) => self.period(line),
            Statement::Node {
                names,
                label,
                hints,
            } => {
                for name in names {
                    let id = join(unit, &name.value);
                    if self.add(&id, Class::Node, name.span) {
                        let label = label.clone();
                        let hints = *hints;
                        self.plant.nodes.push(Node { id, label, hints });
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
                            hints: line.hints,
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
                            given: line.given,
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
            // kVA at a power: it is the word before it that is wrong
            let other = Quantity::ALL.iter().find(|q| q.units().contains(value));
            // many things are measured in %
            let other = other.filter(|_| *value != Unit::Percent);
            let other = other.map_or(String::new(), |q| format!("; {value} belongs to {q}"));
            let message = format!("{quantity} is not measured in {value}");
            self.diagnostics.push(
                Diagnostic::error(*span, "P1007", message)
                    .hint(format!("use {}{other}", units.join(" or "))),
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
            if let Some(class) = self.declared.get(&id) {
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
            .filter(|(_, class)| !matches!(class, Class::Alarm | Class::Service))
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
        self.error(name.span, "P1003", message);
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
                            links.push((*link, id, name.span));
                        }
                    }
                }
                for name in &line.names {
                    let own = join(unit, &name.value);
                    self.control(unit, line, &own);
                    for (link, other, span) in &links {
                        let (from, to) = match link {
                            Link::From => (other, &own),
                            Link::To | Link::On => (&own, other),
                        };
                        self.link(from, to, *link != Link::On, medium, *span);
                    }
                }
            }
            Statement::Connect { from, to, medium } => {
                let medium = medium.or(item.medium);
                let mut ends = |names: &[Name]| -> Vec<(Id, Span)> {
                    let end = |n: &Name| Some((self.find_end(unit, n)?, n.span));
                    names.iter().filter_map(end).collect()
                };
                let (from, to) = (ends(from), ends(to));
                for (from, _) in &from {
                    for (to, span) in &to {
                        self.link(from, to, true, medium, *span);
                    }
                }
            }
            Statement::Measure(line) => self.own(unit, &line.names, &line.owners),
            Statement::State(line) => self.own(unit, &line.names, &line.owners),
            Statement::Alarm(line) => self.alarm(unit, line),
            Statement::Source(block) => self.source(item, block),
            Statement::Command(block) => self.command(item, block),
            Statement::Condition(line) => self.condition(unit, line),
            _ => {}
        }
    }

    /// `control PT1 start 130 bar stop 160 bar`: the measure gets its full id, and the two
    /// numbers must be there, differ, and be in its unit.
    fn control(&mut self, unit: Option<&Id>, line: &ast::EquipmentLine, own: &Id) {
        let written = line
            .properties
            .iter()
            .find(|(key, _)| key.value == "control");
        let Some((key, _)) = written else {
            return;
        };
        let Some(at) = self.plant.equipment.iter().position(|e| e.id == *own) else {
            return;
        };
        // from the plant and not from the line, because a `set` may have changed them
        let property = |key: &str| {
            let properties = &self.plant.equipment[at].properties;
            properties
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
        };
        let (control, start, stop) = (property("control"), property("start"), property("stop"));
        let hint = "control PT1 start 130 bar stop 160 bar";
        let Some(Value::Word(measure)) = control else {
            let message = format!("{own}: 'control' names a measure");
            self.diagnostics
                .push(Diagnostic::error(key.span, "P1017", message).hint(hint));
            return;
        };
        if !measure.split('/').all(crate::model::is_name) {
            self.error(
                key.span,
                "P1017",
                format!("{own}: '{measure}' is not a measure"),
            );
            return;
        }
        let name = At {
            value: measure,
            span: key.span,
        };
        let Some(id) = self.find_as(unit, &name, "a measure", &[Class::Measure]) else {
            return;
        };
        let (Some(Value::Number(start, start_unit)), Some(Value::Number(stop, stop_unit))) =
            (start, stop)
        else {
            let message = format!("{own}: 'control' needs a number at 'start' and at 'stop'");
            self.diagnostics
                .push(Diagnostic::error(key.span, "P1017", message).hint(hint));
            return;
        };
        if start == stop {
            let message = format!("{own}: 'start' and 'stop' are the same");
            self.error(key.span, "P1017", message);
        }
        if let Tag::Measure(m) = &self.plant.tags[self.tags[&id]] {
            let wrong = [start_unit, stop_unit]
                .into_iter()
                .flatten()
                .find(|u| *u != m.unit);
            if let Some(wrong) = wrong {
                let message = format!("{id} is in {}, not {wrong}", m.unit);
                self.error(key.span, "P1008", message);
            }
        }
        let properties = &mut self.plant.equipment[at].properties;
        if let Some((_, value)) = properties.iter_mut().find(|(k, _)| k == "control") {
            *value = Value::Word(id.to_string());
        }
    }

    fn find_end(&mut self, unit: Option<&Id>, name: &Name) -> Option<Id> {
        let ok = [Class::Equipment, Class::Node];
        self.find_as(unit, name, "an equipment or node", &ok)
    }

    fn link(&mut self, from: &Id, to: &Id, directed: bool, medium: Option<Medium>, span: Span) {
        if from == to {
            self.error(span, "P1005", format!("{from} is connected to itself"));
            return;
        }
        self.origins.connections.push(span);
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

    /// The limit of an alarm on a tag, if it fits the tag.
    fn limit(&mut self, index: usize, limit: &ast::Limit) -> Option<(Limit, Span)> {
        let (span, problem, hint) = match (&self.plant.tags[index], limit) {
            (Tag::Measure(m), ast::Limit::Number(amount)) => {
                let unit = m.unit;
                self.same_unit(index, amount);
                return Some((Limit::Number(amount.number, unit), amount.span));
            }
            (Tag::State(s), ast::Limit::State(value)) if s.values.contains(&value.value) => {
                return Some((Limit::State(value.value.clone()), value.span));
            }
            (Tag::Measure(m), ast::Limit::State(value)) => (
                value.span,
                format!("{} is a measure; its limit is a number", m.id),
                format!("write the limit in {}", m.unit),
            ),
            (Tag::State(s), ast::Limit::Number(ast::Amount { span, .. }))
            | (Tag::State(s), ast::Limit::State(At { span, .. })) => (
                *span,
                format!("the limit of a state is one of its values ({})", s.id),
                format!("one of: {}", s.values.join(", ")),
            ),
        };
        self.diagnostics
            .push(Diagnostic::error(span, "P1004", problem).hint(hint));
        None
    }

    /// A limit or deadband must be written in the unit of its measure (D-018).
    fn same_unit(&mut self, index: usize, amount: &ast::Amount) {
        if let (Tag::Measure(m), Some(written)) = (&self.plant.tags[index], &amount.unit)
            && m.unit != written.value
        {
            let message = format!("{} is in {}, not {}", m.id, m.unit, written.value);
            self.error(written.span, "P1008", message);
        }
    }

    /// `PT1 < 120 bar`: the tag, its index and the limit, if they fit together.
    fn comparison(
        &mut self,
        unit: Option<&Id>,
        name: &Name,
        op: Op,
        limit: &ast::Limit,
    ) -> Option<(Id, usize, Limit, Span)> {
        let (tag, index) = self.find_tag(unit, name)?;
        let (limit, span) = self.limit(index, limit)?;
        if matches!(limit, Limit::State(_)) && !matches!(op, Op::Eq | Op::Ne) {
            let message = format!("{tag} is a state; '{op}' needs a measure");
            self.diagnostics
                .push(Diagnostic::error(name.span, "P1004", message).hint("use == or !="));
            return None;
        }
        Some((tag, index, limit, span))
    }

    /// The equipment, if its kind can take the order.
    fn commanded(&mut self, unit: Option<&Id>, name: &Name, order: Order) -> Option<Id> {
        let id = self.find_as(unit, name, "an equipment", &[Class::Equipment])?;
        let kind = self.plant.equipment(&id)?.kind;
        let known = Order::of(kind);
        if known.contains(&order) {
            return Some(id);
        }
        let message = format!("{id} is {}; it has no command '{order}'", kind.one());
        let words: Vec<_> = known.iter().map(|o| o.word()).collect();
        let hint = match words.as_slice() {
            [] => format!("{} cannot be commanded", kind.one()),
            words => format!("{} has {}", kind.one(), words.join(", ")),
        };
        self.diagnostics
            .push(Diagnostic::error(name.span, "P1021", message).hint(hint));
        None
    }

    fn command(&mut self, item: &Item, block: &ast::CommandBlock) {
        let station = block.station + item.shift.station;
        for row in &block.rows {
            let first = row.number.value + item.shift.address;
            let last = first + row.names.len() as u32 - 1;
            if last > 65_535 || station > 255 {
                let at = format!("station {station}, address {last}");
                self.no_address(row.number.span, &format!("this command is at {at}"));
                continue;
            }
            for (number, name) in (first..).zip(&row.names) {
                let order = row.order.value;
                let Some(equipment) = self.commanded(item.unit.as_ref(), name, order) else {
                    continue;
                };
                self.origins.commands.push(name.span);
                self.plant.commands.push(Command {
                    equipment,
                    order,
                    kind: block.kind,
                    device: item.device.unwrap_or(&block.device).to_string(),
                    station,
                    address: Address {
                        area: row.area.clone(),
                        number,
                        bit: None,
                    },
                    value: row.value,
                });
            }
        }
    }

    fn no_address(&mut self, span: Span, what: &str) {
        let message = format!("{what}; that does not exist");
        self.diagnostics.push(
            Diagnostic::error(span, "P1013", message)
                .hint("a station is at most 255, an address at most 65535"),
        );
    }

    fn condition(&mut self, unit: Option<&Id>, line: &ast::ConditionLine) {
        let compared = self.comparison(unit, &line.tag, line.op, &line.limit);
        let Some((tag, _, limit, limit_span)) = compared else {
            return;
        };
        for name in &line.names {
            for order in &line.orders {
                let Some(equipment) = self.commanded(unit, name, *order) else {
                    continue;
                };
                self.origins.conditions.push((name.span, limit_span));
                self.plant.conditions.push(Condition {
                    equipment,
                    order: *order,
                    tag: tag.clone(),
                    op: line.op,
                    limit: limit.clone(),
                    text: line.text.clone(),
                });
            }
        }
    }

    fn alarm(&mut self, unit: Option<&Id>, line: &ast::AlarmLine) {
        for name in &line.tags {
            let compared = self.comparison(unit, name, line.op, &line.limit);
            let Some((tag, index, limit, limit_span)) = compared else {
                continue;
            };
            if let Some(deadband) = &line.deadband {
                self.same_unit(index, deadband);
            }
            let short = match &line.name {
                Some(name) => name.value.clone(),
                None => Alarm::default_name(line.op, &limit),
            };
            let id = join(Some(&tag), &short);
            if self.add(&id, Class::Alarm, name.span) {
                self.origins.limits.push(limit_span);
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

    /// Applies a `set` line: to equipment and measures, or, once they exist, to alarms.
    fn set(&mut self, item: &Item, alarms: bool) {
        let Statement::Set(line) = item.statement else {
            return;
        };
        for name in &line.targets {
            let id = join(item.unit.as_ref(), &name.value);
            match self.declared.get(&id).copied() {
                None if alarms => {
                    // only below this unit: a `set` must not reach out of it by accident
                    let prefix = item
                        .unit
                        .as_ref()
                        .map_or(String::new(), |u| format!("{u}/"));
                    let known = self
                        .declared
                        .keys()
                        .filter_map(|k| k.as_str().strip_prefix(&prefix));
                    let mut known: Vec<&str> = known.collect();
                    known.sort_unstable();
                    let message = format!("nothing to set: no {id}");
                    let diagnostic = Diagnostic::error(name.span, "P1001", message);
                    let diagnostic = diagnostic.suggest(&name.value, known);
                    self.diagnostics.push(diagnostic);
                }
                Some(class) if matches!(class, Class::Alarm | Class::Service) == alarms => {
                    for change in &line.changes {
                        self.change(item.unit.as_ref(), &id, class, change);
                    }
                }
                _ => {}
            }
        }
    }

    fn change(&mut self, unit: Option<&Id>, id: &Id, class: Class, change: &At<Change>) {
        let span = change.span;
        match (class, &change.value) {
            (Class::Equipment, Change::Property(key, value)) => {
                let equipment = self.plant.equipment.iter_mut().find(|e| e.id == *id);
                let properties = equipment.map(|e| &mut e.properties);
                let Some(properties) = properties else { return };
                match properties.iter_mut().find(|(k, _)| k == key) {
                    Some((_, slot)) => slot.clone_from(value),
                    // each instance of a template has its own, so the template often has none
                    None if key == "photo" => properties.push((key.clone(), value.clone())),
                    None => self.error(span, "P1016", format!("{id} has no property '{key}'")),
                }
            }
            (Class::Measure, Change::Range(range)) => {
                let index = self.tags[id];
                let Tag::Measure(measure) = &self.plant.tags[index] else {
                    return;
                };
                let quantity = measure.quantity;
                let (unit, range) = self.range(quantity, Some(range));
                if let Tag::Measure(measure) = &mut self.plant.tags[index] {
                    (measure.unit, measure.range) = (unit, range);
                }
            }
            (Class::Alarm, value) => self.change_alarm(id, value, span),
            (Class::Service, Change::Every(limits)) => {
                let at = self.plant.services.iter().position(|s| s.id == *id);
                let Some(at) = at else { return };
                let equipment = self.plant.services[at].equipment.clone();
                if let Some(every) = self.every(unit, limits, &equipment, span) {
                    self.plant.services[at].every = every;
                }
            }
            (Class::Service, Change::Soon(soon)) => {
                let service = self.plant.services.iter_mut().find(|s| s.id == *id);
                if let Some(service) = service {
                    service.soon = *soon;
                }
            }
            _ => {
                let message = format!("{id} is {}; this cannot be set on it", class.described());
                let hint = "equipment has properties, a measure has a range, \
                            an alarm (PT1/low) has limit, priority, delay and deadband, \
                            a service (P1/GREASE) has every and soon";
                self.diagnostics
                    .push(Diagnostic::error(span, "P1016", message).hint(hint));
            }
        }
    }

    fn change_alarm(&mut self, id: &Id, change: &Change, span: Span) {
        let Some(at) = self.plant.alarms.iter().position(|a| a.id == *id) else {
            return;
        };
        let index = self.tags[&self.plant.alarms[at].tag];
        match change {
            Change::Limit(limit) => {
                if let Some((limit, span)) = self.limit(index, limit) {
                    self.plant.alarms[at].limit = limit;
                    self.origins.limits[at] = span;
                }
            }
            Change::Deadband(amount) => {
                self.same_unit(index, amount);
                self.plant.alarms[at].deadband = Some(amount.number);
            }
            Change::Priority(priority) => self.plant.alarms[at].priority = *priority,
            Change::Delay(seconds) => self.plant.alarms[at].delay = Some(*seconds),
            Change::Range(_) | Change::Property(..) | Change::Every(_) | Change::Soon(_) => {
                let message = format!("{id} is an alarm; it has no such value");
                self.diagnostics.push(
                    Diagnostic::error(span, "P1016", message)
                        .hint("an alarm has limit, priority, delay and deadband"),
                );
            }
        }
    }

    fn source(&mut self, item: &Item, block: &ast::SourceBlock) {
        for row in &block.rows {
            match &row.point {
                RowPoint::Topic(topic) => self.topics(item, block, row, topic),
                RowPoint::Register {
                    area,
                    number,
                    bit,
                    value_type,
                    order,
                } => {
                    let address = Address {
                        area: area.clone(),
                        number: number.value + item.shift.address,
                        bit: *bit,
                    };
                    let first = Register {
                        station: block.station + item.shift.station,
                        address,
                        value_type: *value_type,
                        order: *order,
                    };
                    self.registers(item, block, row, first, number.span);
                }
            }
        }
    }

    /// The names of a row take one address after the other.
    fn registers(
        &mut self,
        item: &Item,
        block: &ast::SourceBlock,
        row: &ast::SourceRow,
        mut next: Register,
        span: Span,
    ) {
        for name in &row.names {
            if let Some((tag, _)) = self.find_tag(item.unit.as_ref(), name) {
                let last = next.address.number + registers(next.value_type) - 1;
                if last > 65_535 || next.station > 255 {
                    let at = format!("station {}, address {last}", next.station);
                    self.no_address(span, &format!("{tag} is at {at}"));
                    break;
                }
                let point = Point::Register(next.clone());
                self.add_source(tag, name.span, item, block, row, point);
            }
            let address = &mut next.address;
            match address.bit {
                Some(15) => (address.bit, address.number) = (Some(0), address.number + 1),
                Some(bit) => address.bit = Some(bit + 1),
                None => address.number += registers(next.value_type),
            }
        }
    }

    /// Each name of a row gets the topic with its own names in the braces.
    fn topics(
        &mut self,
        item: &Item,
        block: &ast::SourceBlock,
        row: &ast::SourceRow,
        topic: &At<Topic>,
    ) {
        for name in &row.names {
            let Some((tag, _)) = self.find_tag(item.unit.as_ref(), name) else {
                continue;
            };
            let unit = tag.parent();
            let unit = unit.as_ref().map(Id::name);
            // `INV07` is number 7
            let number = unit.and_then(|unit| {
                let letters = unit.trim_end_matches(|c: char| c.is_ascii_digit());
                let number = unit[letters.len()..].trim_start_matches('0');
                let some = letters.len() < unit.len();
                some.then_some(if number.is_empty() { "0" } else { number })
            });
            let mut missing = None;
            let mut fill = |text: &str| {
                let mut text = text.to_string();
                for (part, own) in PARTS.iter().zip([unit, Some(tag.name()), number]) {
                    match own {
                        Some(own) => text = text.replace(part, own),
                        None if text.contains(part) => missing = Some(part),
                        None => {}
                    }
                }
                text
            };
            let filled = Topic {
                name: fill(&topic.value.name),
                field: topic.value.field.as_deref().map(&mut fill),
                ..topic.value
            };
            if let Some(part) = missing {
                let message = format!("{tag} has nothing to put in for {part}");
                self.diagnostics.push(
                    Diagnostic::error(topic.span, "P1025", message)
                        .hint("{number} is 7 in a unit INV07; {unit} is its whole name"),
                );
                break;
            }
            if filled.name.len() > LONGEST_TOPIC {
                let message = format!("the topic of {tag} has {} bytes", filled.name.len());
                self.diagnostics.push(
                    Diagnostic::error(topic.span, "P0014", message)
                        .hint(format!("at most {LONGEST_TOPIC} are read")),
                );
                break;
            }
            self.add_source(tag, name.span, item, block, row, Point::Topic(filled));
        }
    }

    fn add_source(
        &mut self,
        tag: Id,
        span: Span,
        item: &Item,
        block: &ast::SourceBlock,
        row: &ast::SourceRow,
        point: Point,
    ) {
        self.origins.sources.push(span);
        self.plant.sources.push(Source {
            tag,
            kind: block.kind,
            device: item.device.unwrap_or(&block.device).to_string(),
            point,
            scale: row.scale,
            offset: row.offset,
            absent: row.absent.clone(),
        });
    }
}

/// In bytes; `stationowl-mqtt` listens to nothing longer.
const LONGEST_TOPIC: usize = 1024;

/// How many addresses one value takes.
pub(super) fn registers(value_type: ValueType) -> u32 {
    match value_type {
        ValueType::U64 | ValueType::I64 | ValueType::F64 => 4,
        ValueType::U32 | ValueType::I32 | ValueType::F32 => 2,
        ValueType::U16 | ValueType::I16 | ValueType::Bool => 1,
    }
}

/// The parser only lets valid names through, so joining them cannot fail.
fn join(unit: Option<&Id>, name: &str) -> Id {
    Id::join(unit, name).expect("the parser checked the name")
}
