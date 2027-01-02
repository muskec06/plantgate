// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Which reports the server writes: `report DAILY "Daily report" each day of LV values LV/U12`.

use super::Id;
use super::print::Label;
use std::fmt::{self, Display, Formatter};

/// How long a report is. Days and months are those of the local time of the plant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Each {
    Day,
    Month,
}

impl Each {
    pub const ALL: &[Each] = &[Each::Day, Each::Month];

    pub fn word(self) -> &'static str {
        match self {
            Each::Day => "day",
            Each::Month => "month",
        }
    }

    pub fn from_word(word: &str) -> Option<Each> {
        Each::ALL.iter().copied().find(|each| each.word() == word)
    }
}

impl Display for Each {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.word())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub name: String,
    pub label: String,
    pub each: Each,
    /// These units and everything in them; the whole plant when there is none.
    pub of: Vec<Id>,
    /// Measures of which it tells the lowest, the mean and the highest value.
    pub values: Vec<Id>,
}

impl Report {
    /// Whether it tells of something with this id.
    pub fn holds(&self, id: &str) -> bool {
        let inside = |unit: &Id| {
            let rest = id.strip_prefix(unit.as_str());
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        };
        self.of.is_empty() || self.of.iter().any(inside)
    }
}

/// Without the name and the label.
pub(crate) fn clauses(report: &Report) -> String {
    let list = |word: &str, ids: &[Id]| {
        let ids: Vec<&str> = ids.iter().map(Id::as_str).collect();
        match ids.is_empty() {
            true => String::new(),
            false => format!(" {word} {}", ids.join(", ")),
        }
    };
    let (of, values) = (list("of", &report.of), list("values", &report.values));
    format!("each {}{of}{values}", report.each)
}

impl Display for Report {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let clauses = clauses(self);
        write!(f, "report {}{} {clauses}", self.name, Label(&self.label))
    }
}
