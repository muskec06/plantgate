// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The semantic plant model (docs/PROJECT.md §3). There is no geometry here (D-005).
//!
//! The lists are flat and in declaration order; nesting is in the ids (`GEN/HPU/P1` belongs to
//! unit `GEN/HPU`). Names in one unit share one namespace, whatever they name.

mod builder;
pub mod calendar;
mod command;
pub mod diff;
mod id;
mod print;
mod quantity;
pub mod report;
pub mod service;

pub use builder::{Builder, UnitBuilder};
pub use command::{Command, Condition, Effect, Order};
pub use id::{BadId, Id, is_name};
pub(crate) use quantity::words;
pub use quantity::{Quantity, Unit};

use std::collections::{BTreeMap, BTreeSet};

words!(
    /// Equipment kinds.
    Kind {
        Tank = "tank",
        Pump = "pump",
        Valve = "valve",
        Motor = "motor",
        Accumulator = "accumulator",
        Cylinder = "cylinder",
        Filter = "filter",
        Cooler = "cooler",
        HeatExchanger = "heat-exchanger",
        Generator = "generator",
        Breaker = "breaker",
        Inverter = "inverter",
        Transformer = "transformer",
        /// Opens without load and shows that it is open.
        Disconnector = "disconnector",
        EarthingSwitch = "earthing-switch",
        /// Frequency converter of a motor.
        Drive = "drive",
        Meter = "meter",
        Generic = "generic",
    }
);

impl Kind {
    /// With its article: `an inverter`.
    pub fn one(self) -> String {
        let word = self.word();
        let article = if word.starts_with(['a', 'e', 'i']) {
            "an"
        } else {
            "a"
        };
        format!("{article} {word}")
    }

    /// What is started and stopped.
    pub fn runs(self) -> bool {
        matches!(
            self,
            Kind::Pump | Kind::Motor | Kind::Generator | Kind::Inverter | Kind::Drive
        )
    }

    /// What is opened and closed for a current.
    pub fn is_switch(self) -> bool {
        matches!(
            self,
            Kind::Breaker | Kind::Disconnector | Kind::EarthingSwitch
        )
    }

    /// Whatever is connected to it without a medium is connected by a cable. A motor is not in it:
    /// what it has without a medium may be the air of a fan.
    pub fn is_electrical(self) -> bool {
        self.is_switch()
            || matches!(
                self,
                Kind::Inverter | Kind::Generator | Kind::Transformer | Kind::Drive
            )
    }
}

words!(
    /// What flows through a connection.
    Medium {
        Oil = "oil",
        Water = "water",
        Air = "air",
        Power = "power",
        Signal = "signal",
    }
);

words!(
    /// Alarm priority, lowest first.
    Priority {
        Low = "low",
        Medium = "medium",
        High = "high",
        Urgent = "urgent",
    }
);

words!(
    /// Comparison of an alarm condition.
    Op {
        Lt = "<",
        Le = "<=",
        Gt = ">",
        Ge = ">=",
        Eq = "==",
        Ne = "!=",
    }
);

words!(
    /// Protocol of a source.
    SourceKind {
        ModbusTcp = "modbus tcp",
        ModbusRtu = "modbus rtu",
        Mqtt = "mqtt",
        MqttTls = "mqtt tls",
    }
);

words!(
    /// How the bytes of a value in two registers follow each other; `a` is the highest. The letters
    /// are those of device manuals. In four registers `cdab` turns the words round, `badc` the
    /// bytes of each word, `dcba` both.
    WordOrder {
        Abcd = "abcd",
        Cdab = "cdab",
        Badc = "badc",
        Dcba = "dcba",
    }
);

words!(
    /// How a value is encoded at its source.
    ValueType {
        U16 = "u16",
        I16 = "i16",
        U32 = "u32",
        I32 = "i32",
        U64 = "u64",
        I64 = "i64",
        F32 = "f32",
        F64 = "f64",
        Bool = "bool",
    }
);

words!(
    /// Where an element belongs on its screen: in the first or the last column, or at the upper
    /// or lower end of its column.
    Place {
        Left = "left",
        Right = "right",
        Top = "top",
        Bottom = "bottom",
    }
);

words!(
    /// Whether a nested unit is drawn where it belongs or on a screen of its own.
    ScreenHint {
        Own = "own",
        Inline = "inline",
    }
);

/// What the author wants to be different on the screen, without coordinates (D-005).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hints {
    pub place: Option<Place>,
    /// Elements of one column that have a number stand in the order of their numbers.
    pub order: Option<u32>,
}

/// A whole plant.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plant {
    pub label: String,
    pub units: Vec<PlantUnit>,
    pub nodes: Vec<Node>,
    pub equipment: Vec<Equipment>,
    pub connections: Vec<Connection>,
    pub tags: Vec<Tag>,
    pub alarms: Vec<Alarm>,
    /// Empty for a plant that has no field addresses yet.
    pub sources: Vec<Source>,
    pub commands: Vec<Command>,
    pub conditions: Vec<Condition>,
    /// By language code: a label, alarm text or state value and what it is in that language.
    pub texts: BTreeMap<String, BTreeMap<String, String>>,
    /// Findings of a review that are meant to be so.
    pub allowed: Vec<Allowance>,
    /// Without one days are those of UTC.
    pub clock: Option<calendar::Clock>,
    /// No two of them at one time.
    pub shifts: Vec<calendar::Period>,
    pub tariffs: Vec<calendar::Period>,
    pub reports: Vec<report::Report>,
    pub services: Vec<service::Service>,
}

/// `allow R1004 on PT2 "only for diagnosis"`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Allowance {
    pub rule: String,
    /// This and everything in it; `None` for the whole plant.
    pub at: Option<Id>,
    pub reason: String,
}

impl Plant {
    /// A text in another language, or as it is. The number of an instance stays: `Inverter 7`.
    pub fn translate(&self, language: &str, text: &str) -> String {
        let Some(texts) = self.texts.get(language) else {
            return text.to_string();
        };
        if let Some(other) = texts.get(text) {
            return other.clone();
        }
        let numbered = text.rsplit_once(' ').and_then(|(label, number)| {
            let digits = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
            let other = texts.get(label).filter(|_| digits)?;
            Some(format!("{other} {number}"))
        });
        numbered.unwrap_or_else(|| text.to_string())
    }

    /// Whether a text has its own words in a language; they may be the same ones.
    pub fn is_translated(&self, language: &str, text: &str) -> bool {
        let texts = self.texts.get(language);
        texts.is_some_and(|t| t.contains_key(text)) || self.translate(language, text) != text
    }

    /// Every text there is to translate, once.
    pub fn labels(&self) -> BTreeSet<&str> {
        let mut out = BTreeSet::from([self.label.as_str()]);
        out.extend(self.units.iter().map(|u| u.label.as_str()));
        out.extend(self.nodes.iter().map(|n| n.label.as_str()));
        out.extend(self.equipment.iter().map(|e| e.label.as_str()));
        out.extend(self.alarms.iter().map(|a| a.text.as_str()));
        out.extend(self.conditions.iter().map(|c| c.text.as_str()));
        let periods = self.shifts.iter().chain(&self.tariffs);
        out.extend(periods.map(|p| p.label.as_str()));
        out.extend(self.reports.iter().map(|r| r.label.as_str()));
        out.extend(self.services.iter().map(|s| s.text.as_str()));
        for tag in &self.tags {
            out.insert(tag.label());
            if let Tag::State(state) = tag {
                out.extend(state.values.iter().map(String::as_str));
            }
        }
        out.remove("");
        out
    }

    /// The same plant with its texts in another language, for whatever shows it: ids stay. What
    /// has no translation stays as it is. The states are translated too, so a simulator or a
    /// collector takes the original.
    pub fn in_language(&self, language: &str) -> Plant {
        let mut plant = self.clone();
        let change = |text: &mut String| *text = self.translate(language, text);
        change(&mut plant.label);
        plant.units.iter_mut().for_each(|u| change(&mut u.label));
        plant.nodes.iter_mut().for_each(|n| change(&mut n.label));
        plant
            .equipment
            .iter_mut()
            .for_each(|e| change(&mut e.label));
        let periods = plant.shifts.iter_mut().chain(&mut plant.tariffs);
        periods.for_each(|p| change(&mut p.label));
        plant.reports.iter_mut().for_each(|r| change(&mut r.label));
        plant.services.iter_mut().for_each(|s| change(&mut s.text));
        for tag in &mut plant.tags {
            match tag {
                Tag::Measure(m) => change(&mut m.label),
                Tag::State(s) => {
                    change(&mut s.label);
                    s.values.iter_mut().for_each(change);
                }
            }
        }
        for alarm in &mut plant.alarms {
            change(&mut alarm.text);
            if let Limit::State(value) = &mut alarm.limit {
                change(value);
            }
        }
        for condition in &mut plant.conditions {
            change(&mut condition.text);
            if let Limit::State(value) = &mut condition.limit {
                change(value);
            }
        }
        plant
    }
}

/// A part of the plant that owns equipment, measures and further units.
/// (`Unit` alone is the unit of a number.)
#[derive(Clone, Debug, PartialEq)]
pub struct PlantUnit {
    pub id: Id,
    pub label: String,
    /// The template it was made from; units of one template in one place are drawn as a group.
    pub template: Option<String>,
    /// `None`: decided by the size of the unit around it.
    pub screen: Option<ScreenHint>,
}

/// A named junction such as a pressure header.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: Id,
    pub label: String,
    pub hints: Hints,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Equipment {
    pub id: Id,
    pub kind: Kind,
    pub label: String,
    /// Free key/value facts in written order: `volume 800 l`, `mode duty-standby`.
    pub properties: Vec<(String, Value)>,
    pub hints: Hints,
}

impl Equipment {
    /// The name of its photo, a file in the folder `photos` beside the plant.
    pub fn photo(&self) -> Option<&str> {
        let photo = self.properties.iter().find(|(key, _)| key == "photo");
        match photo {
            Some((_, Value::Text(name))) if is_photo(name) => Some(name),
            _ => None,
        }
    }
}

/// Whether this names a picture file and no way to one: letters, digits and `.`, `-`, `_`, not
/// beginning with a dot.
pub fn is_photo(name: &str) -> bool {
    let fits = |b: u8| b.is_ascii_alphanumeric() || b".-_".contains(&b);
    let ending = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    let known = ending.is_some_and(|e| ["png", "jpg", "jpeg", "webp"].contains(&e.as_str()));
    known && name.len() <= 100 && !name.starts_with('.') && name.bytes().all(fits)
}

/// A property value.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f64, Option<Unit>),
    Word(String),
    Text(String),
}

/// A line between two pieces of equipment or nodes.
#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    pub from: Id,
    pub to: Id,
    /// False for `on <node>`: attached, with no flow direction.
    pub directed: bool,
    /// `None` when the model does not say.
    pub medium: Option<Medium>,
}

/// A live value: every tag is a measure or a state.
#[derive(Clone, Debug, PartialEq)]
pub enum Tag {
    Measure(Measure),
    State(State),
}

/// An analog value.
#[derive(Clone, Debug, PartialEq)]
pub struct Measure {
    pub id: Id,
    pub label: String,
    /// The equipment, node or unit it belongs to.
    pub owner: Id,
    pub quantity: Quantity,
    pub unit: Unit,
    /// Lowest and highest value, in `unit`.
    pub range: Option<(f64, f64)>,
    /// A counter of what is given: of the energy that goes against the arrows.
    pub given: bool,
}

/// A discrete value: one of a few names. The raw value is the position in `values`, from 0.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub id: Id,
    pub label: String,
    pub owner: Id,
    pub values: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Alarm {
    /// The tag's id plus the alarm's name, `HPU/PT1/low`. It does not contain the limit, so
    /// history survives a changed limit.
    pub id: Id,
    pub tag: Id,
    pub op: Op,
    pub limit: Limit,
    pub priority: Priority,
    pub text: String,
    /// Seconds the condition must hold.
    pub delay: Option<f64>,
    /// In the unit of the measure.
    pub deadband: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Limit {
    Number(f64, Unit),
    State(String),
}

/// Where a tag's value comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub tag: Id,
    pub kind: SourceKind,
    /// Network address or port of the device: `10.0.0.5:502`; with MQTT of the broker.
    pub device: String,
    pub point: Point,
    /// value = raw * scale + offset
    pub scale: f64,
    pub offset: f64,
    /// Raw numbers with which the device says that it has no value: -32768 for a sensor that is
    /// not connected.
    pub absent: Vec<f64>,
}

/// Where a value is at its device.
#[derive(Clone, Debug, PartialEq)]
pub enum Point {
    /// Modbus: somebody has to ask for it.
    Register(Register),
    /// MQTT: it comes when the device says it.
    Topic(Topic),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Register {
    /// Station number on the device (the Modbus unit id).
    pub station: u32,
    pub address: Address,
    pub value_type: ValueType,
    /// `Abcd` where the value has one register or one bit.
    pub order: WordOrder,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Topic {
    pub name: String,
    /// The way to the value in a JSON payload, `value.bar`; without it the payload is the value.
    pub field: Option<String>,
    /// Seconds after which a value that did not come again is no value any more.
    pub stale: f64,
    /// Whether a message that the broker has kept counts, though nobody knows its age (D-101).
    pub retained: bool,
}

/// An address inside a device. `area` is a word of the protocol (`input`, `holding`, …).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Address {
    pub area: String,
    pub number: u32,
    pub bit: Option<u8>,
}

impl Address {
    /// `input 100`, `holding 10 bit 3`
    pub fn place(&self) -> String {
        let bit = self.bit.map_or(String::new(), |b| format!(" bit {b}"));
        format!("{} {}{bit}", self.area, self.number)
    }
}

impl Topic {
    /// `station/pump1`, `station/pump1 value.bar`
    pub fn place(&self) -> String {
        let field = self.field.as_ref();
        let field = field.map_or(String::new(), |f| format!(" {f}"));
        format!("{}{field}", self.name)
    }
}

impl Source {
    pub fn register(&self) -> Option<&Register> {
        match &self.point {
            Point::Register(register) => Some(register),
            Point::Topic(_) => None,
        }
    }

    pub fn topic(&self) -> Option<&Topic> {
        match &self.point {
            Point::Topic(topic) => Some(topic),
            Point::Register(_) => None,
        }
    }

    /// The value for what the device sends; none where it sends no number, or one that says that
    /// there is no value.
    pub fn value(&self, raw: f64) -> Option<f64> {
        let value = raw * self.scale + self.offset;
        (value.is_finite() && !self.absent.contains(&raw)).then_some(value)
    }

    /// How its value is read there: `u16 scale 0.1 offset 0`, `stale 60 s scale 1 offset 0`.
    pub fn meaning(&self) -> String {
        let kind = match &self.point {
            Point::Register(r) => r.encoding(),
            Point::Topic(t) => {
                let kept = if t.retained { " retained" } else { "" };
                format!("stale {} s{kept}", t.stale)
            }
        };
        let absent: Vec<String> = self.absent.iter().map(f64::to_string).collect();
        let absent = match absent.len() {
            0 => String::new(),
            _ => format!(" absent {}", absent.join(", ")),
        };
        format!("{kind} scale {} offset {}{absent}", self.scale, self.offset)
    }

    /// The device and the place in it: `modbus tcp 10.0.0.5:502 / 1 / input 100`.
    pub fn place(&self) -> String {
        let (kind, device) = (self.kind, &self.device);
        match &self.point {
            Point::Register(r) => {
                format!("{kind} {device} / {} / {}", r.station, r.address.place())
            }
            Point::Topic(t) => format!("{kind} {device} / {}", t.place()),
        }
    }
}

impl Register {
    /// The type, and the order where it is not the usual one: `u32`, `f32 order cdab`.
    pub fn encoding(&self) -> String {
        match self.order {
            WordOrder::Abcd => self.value_type.to_string(),
            order => format!("{} order {order}", self.value_type),
        }
    }
}

impl Tag {
    pub fn id(&self) -> &Id {
        match self {
            Tag::Measure(m) => &m.id,
            Tag::State(s) => &s.id,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Tag::Measure(m) => &m.label,
            Tag::State(s) => &s.label,
        }
    }

    pub fn owner(&self) -> &Id {
        match self {
            Tag::Measure(m) => &m.owner,
            Tag::State(s) => &s.owner,
        }
    }
}

impl Limit {
    /// Whether `raw op limit` holds for a value of the tag.
    pub fn holds(&self, op: Op, tag: &Tag, raw: f64) -> bool {
        let limit = match (self, tag) {
            (Limit::Number(limit, _), _) => *limit,
            (Limit::State(name), Tag::State(state)) => {
                match state.values.iter().position(|v| v == name) {
                    Some(index) => index as f64,
                    None => return false,
                }
            }
            (Limit::State(_), Tag::Measure(_)) => return false,
        };
        match op {
            Op::Lt => raw < limit,
            Op::Le => raw <= limit,
            Op::Gt => raw > limit,
            Op::Ge => raw >= limit,
            Op::Eq => raw == limit,
            Op::Ne => raw != limit,
        }
    }
}

impl Alarm {
    /// Whether the condition holds for a raw value of its tag. Delay and deadband are the
    /// business of whoever watches it over time.
    pub fn is_met(&self, tag: &Tag, raw: f64) -> bool {
        self.limit.holds(self.op, tag, raw)
    }

    /// The name an alarm gets when none is written: `low` and `high` for the two directions,
    /// `fault` and `not_fault` for a state.
    pub fn default_name(op: Op, limit: &Limit) -> String {
        match (op, limit) {
            (Op::Lt | Op::Le, _) => "low".to_string(),
            (Op::Gt | Op::Ge, _) => "high".to_string(),
            (Op::Eq, Limit::State(value)) => value.clone(),
            (Op::Ne, Limit::State(value)) => format!("not_{value}"),
            (Op::Eq, Limit::Number(..)) => "equal".to_string(),
            (Op::Ne, Limit::Number(..)) => "not_equal".to_string(),
        }
    }
}

/// Queries. Every answer is in declaration order, which is the stable order of all outputs.
impl Plant {
    pub fn unit(&self, id: &Id) -> Option<&PlantUnit> {
        self.units.iter().find(|u| u.id == *id)
    }

    pub fn equipment(&self, id: &Id) -> Option<&Equipment> {
        self.equipment.iter().find(|e| e.id == *id)
    }

    pub fn tag(&self, id: &Id) -> Option<&Tag> {
        self.tags.iter().find(|t| t.id() == id)
    }

    /// Equipment directly in a unit, without that of nested units.
    pub fn equipment_of<'a>(&'a self, unit: &'a Id) -> impl Iterator<Item = &'a Equipment> {
        self.equipment
            .iter()
            .filter(move |e| e.id.parent().as_ref() == Some(unit))
    }

    pub fn equipment_by_kind(&self, kind: Kind) -> impl Iterator<Item = &Equipment> {
        self.equipment.iter().filter(move |e| e.kind == kind)
    }

    /// Connections that start or end at an equipment or node.
    pub fn connections_of<'a>(&'a self, id: &'a Id) -> impl Iterator<Item = &'a Connection> {
        self.connections
            .iter()
            .filter(move |c| c.from == *id || c.to == *id)
    }

    /// Tags owned by an equipment, node or unit.
    pub fn tags_of<'a>(&'a self, owner: &'a Id) -> impl Iterator<Item = &'a Tag> {
        self.tags.iter().filter(move |t| t.owner() == owner)
    }

    /// Alarms on a tag, or on any tag owned by an equipment, node or unit.
    pub fn alarms_of<'a>(&'a self, id: &'a Id) -> impl Iterator<Item = &'a Alarm> {
        self.alarms
            .iter()
            .filter(move |a| a.tag == *id || self.tag(&a.tag).is_some_and(|t| t.owner() == id))
    }
}
