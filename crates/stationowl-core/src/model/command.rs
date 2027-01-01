// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What can be commanded, where it is written and what must hold before (D-070, D-073). The model
//! only says it; nothing in this crate or in the collector can write to a device.

use super::{Address, Id, Kind, Limit, Op, Plant, SourceKind, State, Tag, words};

words!(
    /// What a person can ask an equipment to do.
    Order {
        Start = "start",
        Stop = "stop",
        Open = "open",
        Close = "close",
        Reset = "reset",
    }
);

/// Values of a state that tell a fault.
const FAULTS: [&str; 3] = ["fault", "tripped", "failed"];

impl Order {
    /// The orders that this kind of equipment can take.
    pub fn of(kind: Kind) -> &'static [Order] {
        match kind {
            kind if kind.runs() => &[Order::Start, Order::Stop, Order::Reset],
            Kind::Valve => &[Order::Open, Order::Close],
            Kind::Breaker => &[Order::Open, Order::Close, Order::Reset],
            // disconnectors and earthing switches are switched by whoever stands before them
            _ => &[],
        }
    }

    /// Whether a value of a state says that the order was carried out.
    fn shown_by(self, kind: Kind, value: &str) -> bool {
        let words: &[&str] = match (self, kind) {
            (Order::Start, _) => &["running", "on"],
            // one without sun or grid is on standby or ready too, though nobody stopped it
            (Order::Stop, Kind::Inverter) => &["stopped", "off"],
            (Order::Stop, _) => &["stopped", "off", "ready", "standby"],
            // an open breaker is off, an open valve is on
            (Order::Open, Kind::Breaker) => &["open", "off"],
            (Order::Close, Kind::Breaker) => &["closed", "on"],
            (Order::Open, _) => &["open", "on"],
            (Order::Close, _) => &["closed", "off"],
            (Order::Reset, _) => return !is_fault(value),
        };
        words.iter().any(|w| w.eq_ignore_ascii_case(value))
    }
}

fn is_fault(value: &str) -> bool {
    FAULTS.iter().any(|w| w.eq_ignore_ascii_case(value))
}

/// One order for one equipment and the place in a device that takes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub equipment: Id,
    pub order: Order,
    pub kind: SourceKind,
    pub device: String,
    pub station: u32,
    pub address: Address,
    /// What is written there; 0 or 1 for a coil.
    pub value: u16,
}

/// Holds a command back in this program. It never replaces an interlock in the PLC or the device.
#[derive(Clone, Debug, PartialEq)]
pub struct Condition {
    pub equipment: Id,
    pub order: Order,
    /// The command is let through only while `tag op limit` holds.
    pub tag: Id,
    pub op: Op,
    pub limit: Limit,
    /// Why, for the person who wanted the command.
    pub text: String,
}

/// The state that shows what became of a command.
#[derive(Clone, Debug, PartialEq)]
pub struct Effect<'a> {
    pub state: &'a State,
    /// Positions in its values that say that the order was carried out.
    pub values: Vec<usize>,
}

impl Command {
    /// `HPU/P1 start`
    pub fn name(&self) -> String {
        format!("{} {}", self.equipment, self.order)
    }

    /// Whether a source reads the very register that this writes: that shows the wish, not the
    /// machine.
    fn is_read_back(&self, plant: &Plant, state: &State) -> bool {
        plant.sources.iter().any(|s| {
            s.tag == state.id
                && (s.kind, &s.device) == (self.kind, &self.device)
                && s.register().is_some_and(|r| {
                    let (own, read) = (&self.address, &r.address);
                    r.station == self.station
                        && (&read.area, read.number) == (&own.area, own.number)
                })
        })
    }
}

impl Condition {
    /// Whether it lets the command through at this value. A value that cannot be true does not:
    /// no number, no value of the state, or outside the range by more than a twentieth of it.
    pub fn holds(&self, tag: &Tag, raw: f64) -> bool {
        let possible = match tag {
            Tag::Measure(m) => m.range.is_none_or(|(low, high)| {
                let edge = (high - low).abs() / 20.0;
                (low - edge..=high + edge).contains(&raw)
            }),
            Tag::State(s) => (0..s.values.len()).any(|i| i as f64 == raw),
        };
        raw.is_finite() && possible && self.limit.holds(self.op, tag, raw)
    }
}

impl Plant {
    /// The first state of the equipment that shows whether the command was carried out.
    pub fn effect_of(&self, command: &Command) -> Option<Effect<'_>> {
        let kind = self.equipment(&command.equipment)?.kind;
        let mut tags = self.tags.iter();
        tags.find_map(|tag| {
            let Tag::State(state) = tag else { return None };
            if state.owner != command.equipment {
                return None;
            }
            let shows = |v: &String| command.order.shown_by(kind, v);
            let values: Vec<usize> = (0..state.values.len())
                .filter(|i| shows(&state.values[*i]))
                .collect();
            // it must also have a value that says the opposite
            let tells = !values.is_empty() && values.len() < state.values.len();
            (tells && !command.is_read_back(self, state)).then_some(Effect { state, values })
        })
    }

    pub fn conditions_of<'a>(
        &'a self,
        command: &'a Command,
    ) -> impl Iterator<Item = &'a Condition> {
        self.conditions
            .iter()
            .filter(|c| (&c.equipment, c.order) == (&command.equipment, command.order))
    }
}
