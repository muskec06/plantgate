// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The resolved model as text, one element per line. Golden tests compare it.

use super::{
    Alarm, Command, Condition, Hints, Id, Limit, Measure, Plant, Point, Source, Tag, Value,
};
use std::fmt::{self, Display, Formatter};

/// ` "label"`, or nothing for an empty label.
pub(super) struct Label<'a>(pub &'a str);

impl Display for Label<'_> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            Ok(())
        } else {
            write!(f, " \"{}\"", self.0)
        }
    }
}

impl Display for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Value::Number(n, Some(unit)) => write!(f, "{n} {unit}"),
            Value::Number(n, None) => write!(f, "{n}"),
            Value::Word(w) => f.write_str(w),
            Value::Text(t) => write!(f, "\"{t}\""),
        }
    }
}

impl Display for Limit {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Limit::Number(n, unit) => write!(f, "{n} {unit}"),
            Limit::State(s) => f.write_str(s),
        }
    }
}

impl Display for Tag {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Tag::Measure(m) => {
                write!(f, "{} {}", m.quantity, m.id)?;
                match m.range {
                    Some((low, high)) => write!(f, " {low}..{high} {}", m.unit)?,
                    None => write!(f, " {}", m.unit)?,
                }
                f.write_str(if m.given { " given" } else { "" })?;
            }
            Tag::State(s) => write!(f, "state {} {}", s.id, s.values.join("|"))?,
        }
        write!(f, " on {}{}", self.owner(), Label(self.label()))
    }
}

impl Measure {
    /// Decimals worth reading, from the width of the range.
    pub fn digits(&self) -> usize {
        match self.range.map_or(10.0, |(low, high)| high - low) {
            100.0.. => 1,
            10.0.. => 2,
            _ => 3,
        }
    }
}

impl Tag {
    /// A raw value for people: rounded to what the range makes worth reading, or the state's name.
    /// The unit is not in it.
    pub fn show(&self, raw: f64) -> String {
        match self {
            Tag::Measure(m) => {
                let digits = m.digits();
                let text = format!("{raw:.digits$}");
                // a small negative number must not read as "-0.0"
                if text
                    .trim_start_matches('-')
                    .bytes()
                    .all(|b| matches!(b, b'0' | b'.'))
                {
                    return text.trim_start_matches('-').to_string();
                }
                text
            }
            Tag::State(s) => match s.values.get(raw as usize) {
                Some(value) if raw >= 0.0 && raw.fract() == 0.0 => value.clone(),
                _ => format!("{raw}"),
            },
        }
    }
}

impl Display for Alarm {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "alarm {} {} {}", self.id, self.op, self.limit)?;
        write!(f, " priority {}", self.priority)?;
        if let Some(seconds) = self.delay {
            write!(f, " delay {seconds} s")?;
        }
        if let Some(deadband) = self.deadband {
            write!(f, " deadband {deadband}")?;
        }
        write!(f, "{}", Label(&self.text))
    }
}

impl Display for Source {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "source {} {} {}", self.tag, self.kind, self.device)?;
        match &self.point {
            Point::Register(r) => write!(f, " station {} {}", r.station, r.address.place())?,
            Point::Topic(t) => {
                write!(f, " topic{}", Label(&t.name))?;
                if let Some(field) = &t.field {
                    write!(f, " field{}", Label(field))?;
                }
            }
        }
        write!(f, " {}", self.meaning())
    }
}

impl Command {
    /// Where it is written and what: `modbus tcp 10.0.0.5:502/1 coil 0 = 1`.
    pub fn place(&self) -> String {
        let address = &self.address;
        format!(
            "{} {}/{} {} {} = {}",
            self.kind, self.device, self.station, address.area, address.number, self.value
        )
    }
}

impl Condition {
    /// `HPU/PT1 > 120 bar`
    pub fn needs(&self) -> String {
        format!("{} {} {}", self.tag, self.op, self.limit)
    }
}

impl Display for Command {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "command {} {}", self.name(), self.place())
    }
}

impl Display for Condition {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let (equipment, order) = (&self.equipment, self.order);
        write!(f, "condition {equipment} {order} needs {}", self.needs())?;
        write!(f, "{}", Label(&self.text))
    }
}

impl Display for Hints {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if let Some(place) = self.place {
            write!(f, " place {place}")?;
        }
        if let Some(order) = self.order {
            write!(f, " order {order}")?;
        }
        Ok(())
    }
}

impl Display for Plant {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "plant{}", Label(&self.label))?;
        if let Some(clock) = self.clock {
            writeln!(f, "time {clock}")?;
        }
        for (kind, periods) in [("shift", &self.shifts), ("tariff", &self.tariffs)] {
            for one in periods {
                writeln!(
                    f,
                    "{kind} {}{} {}",
                    one.name,
                    Label(&one.label),
                    one.times()
                )?;
            }
        }
        for report in &self.reports {
            writeln!(f, "{report}")?;
        }
        for unit in &self.units {
            write!(f, "unit {}{}", unit.id, Label(&unit.label))?;
            match unit.screen {
                Some(screen) => writeln!(f, " screen {screen}")?,
                None => writeln!(f)?,
            }
        }
        for node in &self.nodes {
            writeln!(f, "node {}{}{}", node.id, Label(&node.label), node.hints)?;
        }
        for e in &self.equipment {
            write!(f, "{} {}{}", e.kind, e.id, Label(&e.label))?;
            for (key, value) in &e.properties {
                write!(f, " {key} {value}")?;
            }
            writeln!(f, "{}", e.hints)?;
        }
        for c in &self.connections {
            let arrow = if c.directed { "->" } else { "--" };
            write!(f, "connection {} {arrow} {}", c.from, c.to)?;
            match c.medium {
                Some(medium) => writeln!(f, " {medium}")?,
                None => writeln!(f)?,
            }
        }
        for tag in &self.tags {
            writeln!(f, "{tag}")?;
        }
        for alarm in &self.alarms {
            writeln!(f, "{alarm}")?;
        }
        for service in &self.services {
            writeln!(f, "{service}")?;
        }
        for source in &self.sources {
            writeln!(f, "{source}")?;
        }
        for command in &self.commands {
            writeln!(f, "{command}")?;
        }
        for condition in &self.conditions {
            writeln!(f, "{condition}")?;
        }
        for one in &self.allowed {
            let at = one.at.as_ref().map_or("the plant", Id::as_str);
            writeln!(f, "allow {} on {at} \"{}\"", one.rule, one.reason)?;
        }
        for (language, texts) in &self.texts {
            for (text, other) in texts {
                writeln!(f, "text \"{text}\" {language} \"{other}\"")?;
            }
        }
        Ok(())
    }
}
