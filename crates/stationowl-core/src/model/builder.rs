// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Assembles a plant in a few lines of Rust, for tests and generated plants. Names are relative
//! to the unit they are used in; a name with a `/` is a full path.

use super::{
    Address, Alarm, Connection, Equipment, Hints, Id, Kind, Limit, Measure, Medium, Node, Op,
    Plant, PlantUnit, Point, Priority, Quantity, Register, Source, SourceKind, State, Tag, Unit,
    Value, ValueType, WordOrder,
};
use std::collections::HashSet;

/// Builds a [`Plant`]; mistakes are kept and reported by [`Builder::build`].
#[derive(Debug, Default)]
pub struct Builder {
    plant: Plant,
    errors: Vec<String>,
}

impl Builder {
    pub fn new(label: &str) -> Builder {
        Builder {
            plant: Plant {
                label: label.to_string(),
                ..Plant::default()
            },
            errors: Vec::new(),
        }
    }

    /// Adds a top-level unit and fills it.
    pub fn unit(mut self, name: &str, label: &str, fill: impl FnOnce(&mut UnitBuilder)) -> Self {
        self.add_unit(None, name, label, None, fill);
        self
    }

    /// The plant, or every bad name, duplicate id and dangling reference.
    pub fn build(mut self) -> Result<Plant, Vec<String>> {
        let plant = &self.plant;
        let mut points = HashSet::new();
        points.extend(plant.nodes.iter().map(|n| &n.id));
        points.extend(plant.equipment.iter().map(|e| &e.id));
        let mut owners = points.clone();
        owners.extend(plant.units.iter().map(|u| &u.id));
        let tags: HashSet<&Id> = plant.tags.iter().map(Tag::id).collect();

        let mut seen = HashSet::new();
        let ids = (plant.units.iter().map(|u| &u.id))
            .chain(plant.nodes.iter().map(|n| &n.id))
            .chain(plant.equipment.iter().map(|e| &e.id))
            .chain(plant.tags.iter().map(Tag::id))
            .chain(plant.alarms.iter().map(|a| &a.id));
        for id in ids {
            if !seen.insert(id) {
                self.errors.push(format!("duplicate id {id}"));
            }
        }
        let ends = plant.connections.iter().flat_map(|c| [&c.from, &c.to]);
        let unknown = (ends.filter(|id| !points.contains(id)))
            .chain((plant.tags.iter().map(Tag::owner)).filter(|id| !owners.contains(id)))
            .chain((plant.alarms.iter().map(|a| &a.tag)).filter(|id| !tags.contains(id)))
            .chain((plant.sources.iter().map(|s| &s.tag)).filter(|id| !tags.contains(id)));
        for id in unknown {
            self.errors.push(format!("unknown id {id}"));
        }
        if self.errors.is_empty() {
            Ok(self.plant)
        } else {
            Err(self.errors)
        }
    }

    fn add_unit(
        &mut self,
        parent: Option<&Id>,
        name: &str,
        label: &str,
        medium: Option<Medium>,
        fill: impl FnOnce(&mut UnitBuilder),
    ) {
        match Id::join(parent, name) {
            Ok(id) => {
                self.plant.units.push(PlantUnit {
                    id: id.clone(),
                    label: label.to_string(),
                    template: None,
                    screen: None,
                });
                fill(&mut UnitBuilder {
                    builder: self,
                    id,
                    medium,
                });
            }
            Err(e) => self.errors.push(e.to_string()),
        }
    }
}

/// Fills one unit.
#[derive(Debug)]
pub struct UnitBuilder<'a> {
    builder: &'a mut Builder,
    id: Id,
    medium: Option<Medium>,
}

impl UnitBuilder<'_> {
    /// The id of a name here. A bad name is recorded; the unit's own id stands in for it.
    fn id(&mut self, name: &str) -> Id {
        let id = if name.contains('/') {
            Id::parse(name)
        } else {
            Id::join(Some(&self.id), name)
        };
        id.unwrap_or_else(|e| {
            self.builder.errors.push(e.to_string());
            self.id.clone()
        })
    }

    /// Medium of the connections added after this call.
    pub fn medium(&mut self, medium: Medium) {
        self.medium = Some(medium);
    }

    pub fn unit(&mut self, name: &str, label: &str, fill: impl FnOnce(&mut UnitBuilder)) {
        let (id, medium) = (self.id.clone(), self.medium);
        self.builder.add_unit(Some(&id), name, label, medium, fill);
    }

    pub fn node(&mut self, name: &str) {
        let id = self.id(name);
        self.builder.plant.nodes.push(Node {
            id,
            label: String::new(),
            hints: Hints::default(),
        });
    }

    pub fn equipment(&mut self, kind: Kind, name: &str) -> EquipmentBuilder<'_> {
        let id = self.id(name);
        self.builder.plant.equipment.push(Equipment {
            id: id.clone(),
            kind,
            label: String::new(),
            properties: Vec::new(),
            hints: Hints::default(),
        });
        let (builder, medium) = (&mut *self.builder, self.medium);
        EquipmentBuilder {
            unit: UnitBuilder {
                builder,
                id: self.id.clone(),
                medium,
            },
            id,
        }
    }

    /// Connects two existing elements, in the direction of flow.
    pub fn connect(&mut self, from: &str, to: &str) {
        let (from, to) = (self.id(from), self.id(to));
        self.link(from, to, true);
    }

    fn link(&mut self, from: Id, to: Id, directed: bool) {
        let medium = self.medium;
        self.builder.plant.connections.push(Connection {
            from,
            to,
            directed,
            medium,
        });
    }

    /// A measure in the default unit of its quantity.
    pub fn measure(&mut self, quantity: Quantity, name: &str, owner: &str, range: (f64, f64)) {
        self.measure_in(quantity, quantity.default_unit(), name, owner, range);
    }

    pub fn measure_in(
        &mut self,
        quantity: Quantity,
        unit: Unit,
        name: &str,
        owner: &str,
        range: (f64, f64),
    ) {
        let (id, owner) = (self.id(name), self.id(owner));
        self.builder.plant.tags.push(Tag::Measure(Measure {
            id,
            label: String::new(),
            owner,
            quantity,
            unit,
            range: Some(range),
            given: false,
        }));
    }

    pub fn state(&mut self, name: &str, owner: &str, values: &[&str]) {
        let (id, owner) = (self.id(name), self.id(owner));
        self.builder.plant.tags.push(Tag::State(State {
            id,
            label: String::new(),
            owner,
            values: values.iter().map(|v| v.to_string()).collect(),
        }));
    }

    /// An alarm on a measure (limit in the measure's unit) that was added before.
    pub fn alarm(&mut self, tag: &str, op: Op, limit: f64, priority: Priority, text: &str) {
        let id = self.id(tag);
        match self.builder.plant.tag(&id) {
            Some(Tag::Measure(m)) => {
                let limit = Limit::Number(limit, m.unit);
                self.push_alarm(id, op, limit, priority, text);
            }
            _ => self
                .builder
                .errors
                .push(format!("alarm on unknown measure {id}")),
        }
    }

    /// An alarm while a state has the given value.
    pub fn state_alarm(&mut self, tag: &str, value: &str, priority: Priority, text: &str) {
        let id = self.id(tag);
        self.push_alarm(id, Op::Eq, Limit::State(value.to_string()), priority, text);
    }

    fn push_alarm(&mut self, tag: Id, op: Op, limit: Limit, priority: Priority, text: &str) {
        match Id::join(Some(&tag), &Alarm::default_name(op, &limit)) {
            Ok(id) => self.builder.plant.alarms.push(Alarm {
                id,
                tag,
                op,
                limit,
                priority,
                text: text.to_string(),
                delay: None,
                deadband: None,
            }),
            Err(e) => self.builder.errors.push(e.to_string()),
        }
    }

    /// A Modbus TCP source of an existing tag.
    pub fn modbus(
        &mut self,
        tag: &str,
        (device, station): (&str, u32),
        (area, number): (&str, u32),
        value_type: ValueType,
        scale: f64,
    ) {
        let tag = self.id(tag);
        self.builder.plant.sources.push(Source {
            tag,
            kind: SourceKind::ModbusTcp,
            device: device.to_string(),
            point: Point::Register(Register {
                station,
                address: Address {
                    area: area.to_string(),
                    number,
                    bit: None,
                },
                value_type,
                order: WordOrder::Abcd,
            }),
            scale,
            offset: 0.0,
            absent: Vec::new(),
        });
    }
}

/// Adds connections and properties to the equipment just created.
#[derive(Debug)]
pub struct EquipmentBuilder<'a> {
    unit: UnitBuilder<'a>,
    id: Id,
}

impl EquipmentBuilder<'_> {
    fn last(&mut self) -> &mut Equipment {
        let all = &mut self.unit.builder.plant.equipment;
        all.last_mut().expect("equipment() pushed one")
    }

    pub fn label(mut self, label: &str) -> Self {
        self.last().label = label.to_string();
        self
    }

    pub fn property(mut self, key: &str, value: Value) -> Self {
        self.last().properties.push((key.to_string(), value));
        self
    }

    pub fn from(mut self, name: &str) -> Self {
        let other = self.unit.id(name);
        self.unit.link(other, self.id.clone(), true);
        self
    }

    pub fn to(mut self, name: &str) -> Self {
        let other = self.unit.id(name);
        self.unit.link(self.id.clone(), other, true);
        self
    }

    /// Attaches without a direction.
    pub fn on(mut self, name: &str) -> Self {
        let other = self.unit.id(name);
        self.unit.link(self.id.clone(), other, false);
        self
    }
}
