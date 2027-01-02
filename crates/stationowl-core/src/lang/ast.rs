// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What was written, before names are looked up and lists are combined.

use super::Span;
use crate::model::calendar::{Clock, Hours};
use crate::model::report::Each;
use crate::model::service::Interval;
use crate::model::{
    Hints, Kind, Medium, Op, Order, Priority, Quantity, ScreenHint, SourceKind, Topic, Unit, Value,
    ValueType, WordOrder,
};

/// Something with its place in the source.
#[derive(Clone, Debug, PartialEq)]
pub struct At<T> {
    pub value: T,
    pub span: Span,
}

/// A written name or path; ranges are already expanded, so `A1..A4` is four names at one place.
pub type Name = At<String>;

#[derive(Clone, Debug, PartialEq)]
pub enum Statement {
    Plant {
        label: At<String>,
    },
    Unit(UnitBlock),
    Template(UnitBlock),
    Use(UseBlock),
    Set(SetLine),
    Node {
        names: Vec<Name>,
        label: String,
        hints: Hints,
    },
    Equipment(EquipmentLine),
    Connect {
        from: Vec<Name>,
        to: Vec<Name>,
        medium: Option<Medium>,
    },
    Measure(MeasureLine),
    State(StateLine),
    Alarm(AlarmLine),
    Source(SourceBlock),
    Command(CommandBlock),
    Condition(ConditionLine),
    /// `time utc +03:00`
    Time(At<Clock>),
    /// `shift NIGHT "Night" 22:00..06:00 mon..fri`
    Period(PeriodLine),
    /// `report DAILY "Daily report" each day of LV values LV/U12`
    Report(ReportLine),
    /// `service GREASE "Grease the bearings" on D every 2000 h or 6 months`
    Service(ServiceLine),
    /// `allow R1004 on PT2 "only for diagnosis"`
    Allow {
        rule: Name,
        on: Vec<Name>,
        reason: String,
    },
    /// `"Main pump" tr "Ana pompa"`, wherever it was written.
    Text(Translation),
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeriodLine {
    /// Or a shift.
    pub tariff: bool,
    pub name: Name,
    pub label: String,
    pub hours: Hours,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReportLine {
    pub name: Name,
    pub label: String,
    pub each: Each,
    pub of: Vec<Name>,
    pub values: Vec<Name>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ServiceLine {
    pub name: Name,
    pub text: String,
    pub on: Vec<Name>,
    pub every: Vec<EveryLimit>,
    pub soon: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EveryLimit {
    pub amount: u32,
    pub interval: Interval,
    /// What runs, when it is not the equipment itself: `of P1`.
    pub of: Option<Name>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Translation {
    pub of: String,
    pub language: Name,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UnitBlock {
    pub name: Name,
    pub label: String,
    /// Medium of the connections written in this unit, unless they name one.
    pub medium: Option<Medium>,
    pub screen: Option<ScreenHint>,
    pub body: Vec<Statement>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EquipmentLine {
    pub kind: Kind,
    pub names: Vec<Name>,
    pub label: String,
    pub properties: Vec<(Name, Value)>,
    pub links: Vec<(Link, Vec<Name>)>,
    pub medium: Option<Medium>,
    pub hints: Hints,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    From,
    To,
    On,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MeasureLine {
    pub quantity: Quantity,
    pub names: Vec<Name>,
    pub label: String,
    /// Empty: the unit. One: owner of all. Otherwise one per name.
    pub owners: Vec<Name>,
    pub range: Option<Range>,
    pub given: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Range {
    pub low: f64,
    pub high: f64,
    pub unit: Option<At<Unit>>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StateLine {
    pub names: Vec<Name>,
    pub label: String,
    pub owners: Vec<Name>,
    pub values: Vec<Name>,
}

/// A number with an optional unit.
#[derive(Clone, Debug, PartialEq)]
pub struct Amount {
    pub number: f64,
    pub unit: Option<At<Unit>>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Limit {
    Number(Amount),
    State(Name),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AlarmLine {
    pub tags: Vec<Name>,
    pub op: Op,
    pub limit: Limit,
    pub name: Option<Name>,
    pub priority: Priority,
    pub text: String,
    pub delay: Option<f64>,
    pub deadband: Option<Amount>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceBlock {
    pub kind: SourceKind,
    pub device: String,
    pub station: u32,
    pub rows: Vec<SourceRow>,
}

/// Several names in one row take consecutive addresses (or bits).
#[derive(Clone, Debug, PartialEq)]
pub struct SourceRow {
    pub names: Vec<Name>,
    pub point: RowPoint,
    pub scale: f64,
    pub offset: f64,
    /// Raw numbers that are no value.
    pub absent: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RowPoint {
    Register {
        area: String,
        number: At<u32>,
        bit: Option<u8>,
        value_type: ValueType,
        order: WordOrder,
    },
    /// The name and the field may hold `{unit}`, `{tag}` and `{number}`.
    Topic(At<Topic>),
}

/// `command modbus tcp "10.0.0.5:502"` and its rows
#[derive(Clone, Debug, PartialEq)]
pub struct CommandBlock {
    pub kind: SourceKind,
    pub device: String,
    pub station: u32,
    pub rows: Vec<CommandRow>,
}

/// `P1, P2 start coil 0`: several names take consecutive addresses and the same value.
#[derive(Clone, Debug, PartialEq)]
pub struct CommandRow {
    pub names: Vec<Name>,
    pub order: At<Order>,
    pub area: String,
    pub number: At<u32>,
    pub value: u16,
}

/// `condition P1, P2 start needs LT1 > 20 % "The tank is too empty"`
#[derive(Clone, Debug, PartialEq)]
pub struct ConditionLine {
    pub names: Vec<Name>,
    pub orders: Vec<Order>,
    pub tag: Name,
    pub op: Op,
    pub limit: Limit,
    pub text: String,
}

/// `use inverter x 35 as INV step station 1`
#[derive(Clone, Debug, PartialEq)]
pub struct UseBlock {
    pub template: Name,
    /// The unit's name, or what comes before the number when there is a count.
    pub name: Option<Name>,
    pub count: Option<u32>,
    pub label: String,
    /// Instead of what the template says.
    pub screen: Option<ScreenHint>,
    /// Added to every source of the first instance.
    pub offset: Shift,
    /// Added once more for every further instance.
    pub step: Shift,
    /// Instead of the one device that the template names.
    pub device: Option<At<String>>,
    /// What only these instances have or change, as if it stood at the end of the template.
    pub body: Vec<Statement>,
}

/// How far sources move from what the template says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shift {
    pub station: u32,
    pub address: u32,
}

/// `set PT1 range 0..250 bar`
#[derive(Clone, Debug, PartialEq)]
pub struct SetLine {
    pub targets: Vec<Name>,
    pub changes: Vec<At<Change>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Range(Range),
    Limit(Limit),
    Priority(Priority),
    Delay(f64),
    Deadband(Amount),
    Every(Vec<EveryLimit>),
    Soon(u32),
    Property(String, Value),
}
