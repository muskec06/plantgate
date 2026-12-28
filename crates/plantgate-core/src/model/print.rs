// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The resolved model as text, one element per line. Golden tests compare it.

use super::{Alarm, Limit, Plant, Source, Tag, Value};
use std::fmt::{self, Display, Formatter};

/// ` "label"`, or nothing for an empty label.
struct Label<'a>(&'a str);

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
            }
            Tag::State(s) => write!(f, "state {} {}", s.id, s.values.join("|"))?,
        }
        write!(f, " on {}{}", self.owner(), Label(self.label()))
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
        let address = &self.address;
        write!(f, " station {}", self.station)?;
        write!(f, " {} {}", address.area, address.number)?;
        if let Some(bit) = address.bit {
            write!(f, " bit {bit}")?;
        }
        write!(f, " {}", self.value_type)?;
        write!(f, " scale {} offset {}", self.scale, self.offset)
    }
}

impl Display for Plant {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "plant{}", Label(&self.label))?;
        for unit in &self.units {
            writeln!(f, "unit {}{}", unit.id, Label(&unit.label))?;
        }
        for node in &self.nodes {
            writeln!(f, "node {}{}", node.id, Label(&node.label))?;
        }
        for e in &self.equipment {
            write!(f, "{} {}{}", e.kind, e.id, Label(&e.label))?;
            for (key, value) in &e.properties {
                write!(f, " {key} {value}")?;
            }
            writeln!(f)?;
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
        for source in &self.sources {
            writeln!(f, "{source}")?;
        }
        Ok(())
    }
}
