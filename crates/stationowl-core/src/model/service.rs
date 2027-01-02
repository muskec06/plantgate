// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What has to be done on an equipment after some use or time:
//! `service GREASE "Grease the bearings" on D every 2000 h or 5000 starts or 6 months`.

use super::print::Label;
use super::{Id, words};
use std::fmt::{self, Display, Formatter};

words!(
    /// What is counted between two services.
    Interval {
        Hours = "h",
        Starts = "starts",
        /// Of a switch.
        Closings = "closings",
        Days = "days",
        Weeks = "weeks",
        Months = "months",
        Years = "years",
    }
);

impl Interval {
    /// Also `1 month`.
    pub fn read(word: &str) -> Option<Interval> {
        Interval::from_word(word).or_else(|| {
            let many = format!("{word}s");
            Interval::from_word(&many).filter(|i| *i != Interval::Hours)
        })
    }

    /// By the calendar; the others need something that counts.
    pub fn is_time(self) -> bool {
        self.values().is_empty()
    }

    /// The values of a state that tell of it, the best one first.
    fn values(self) -> &'static [&'static str] {
        match self {
            Interval::Hours | Interval::Starts => &["running", "on"],
            Interval::Closings => &["closed"],
            _ => &[],
        }
    }

    pub fn most(self) -> u32 {
        match self {
            Interval::Hours | Interval::Starts | Interval::Closings => 1_000_000,
            Interval::Days => 36_500,
            Interval::Weeks => 5_200,
            Interval::Months => 1_200,
            Interval::Years => 100,
        }
    }

    /// Which of the values of a state tells of it, by its position.
    pub fn value(self, values: &[String]) -> Option<usize> {
        let mut names = self.values().iter();
        names.find_map(|name| values.iter().position(|v| v == name))
    }
}

/// What tells of hours, starts or closings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counted {
    /// A measure of hours, or a state.
    pub tag: Id,
    /// Of a state: the position of the value that counts.
    pub value: Option<usize>,
}

/// `2000 h`. The service is due when one of its limits is reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Every {
    pub amount: u32,
    pub interval: Interval,
    /// `None` for an interval of the calendar.
    pub of: Option<Counted>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service {
    /// The id of the equipment plus the name of the service: `UTIL/D2/D/GREASE`.
    pub id: Id,
    pub equipment: Id,
    pub text: String,
    /// One to three: of hours, of starts or closings, of the calendar.
    pub every: Vec<Every>,
    /// It is told when this many percent of a limit are left.
    pub soon: u32,
}

impl Service {
    /// Without another word in the plant.
    pub const SOON: u32 = 10;
}

impl Display for Every {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let word = self.interval.word();
        let word = match self.amount {
            1 => word.trim_end_matches('s'),
            _ => word,
        };
        write!(f, "{} {word}", self.amount)?;
        match &self.of {
            Some(of) => write!(f, " of {}", of.tag),
            None => Ok(()),
        }
    }
}

/// Without the name and the text.
pub(crate) fn limits(service: &Service) -> String {
    let all: Vec<String> = service.every.iter().map(Every::to_string).collect();
    format!("every {}", all.join(" or "))
}

impl Display for Service {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let limits = limits(self);
        write!(f, "service {}{} {limits}", self.id, Label(&self.text))?;
        match self.soon {
            Service::SOON => Ok(()),
            soon => write!(f, " soon {soon} %"),
        }
    }
}
