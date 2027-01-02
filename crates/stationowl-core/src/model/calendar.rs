// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Local time where the plant stands, its shifts and its tariffs. Times are milliseconds since 1970
//! in UTC; a day is its number since 1970-01-01, in local time.

use super::words;
use std::fmt::{self, Display, Formatter};

const MINUTE: i64 = 60_000;
const DAY: i64 = 1440 * MINUTE;
/// Periods begin and end at quarters of an hour.
pub const QUARTER: u32 = 15;
/// Quarters in a week.
const WEEK: usize = 7 * 96;

words!(
    /// In the order of the week.
    Weekday {
        Monday = "mon",
        Tuesday = "tue",
        Wednesday = "wed",
        Thursday = "thu",
        Friday = "fri",
        Saturday = "sat",
        Sunday = "sun",
    }
);

/// How far local time is from UTC.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clock {
    /// Minutes, in winter.
    pub offset: i32,
    /// One hour more from the last Sunday of March to the last Sunday of October, 01:00 UTC, as
    /// in the EU.
    pub summer: bool,
}

/// From one time of the day to another, on some days of the week. One that goes past midnight
/// belongs to the day on which it begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hours {
    /// Minutes of the day, in quarters of an hour.
    pub from: u32,
    /// Above 1440 on the next day.
    pub to: u32,
    /// From Monday.
    pub days: [bool; 7],
}

/// A shift or a tariff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Period {
    pub name: String,
    pub label: String,
    pub hours: Vec<Hours>,
}

/// The day of the month on which the last Sunday of a month with 31 days falls, as a day number.
fn last_sunday(year: i64, month: i64) -> i64 {
    let last = day_number(year, month, 31);
    last - (weekday(last) as i64 + 1) % 7
}

/// Days since 1970-01-01 in the Gregorian calendar.
pub fn day_number(year: i64, month: i64, day: i64) -> i64 {
    // years that begin in March, so that leap days come last
    let (year, month) = match month > 2 {
        true => (year, month - 3),
        false => (year - 1, month + 9),
    };
    let leaps = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    year * 365 + leaps + (153 * month + 2) / 5 + day - 1 - 719_468
}

/// Year, month and day of a day number.
pub fn date(day: i64) -> (i64, i64, i64) {
    // in eras of 400 years from 0000-03-01
    let shifted = day + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (year + era * 400 + i64::from(month <= 2), month, day)
}

/// 0 is Monday.
pub fn weekday(day: i64) -> usize {
    // 1970-01-01 was a Thursday
    (day + 3).rem_euclid(7) as usize
}

impl Clock {
    /// Minutes that local time is ahead of UTC.
    pub fn ahead(self, time: i64) -> i64 {
        let offset = i64::from(self.offset);
        if !self.summer {
            return offset;
        }
        let (year, ..) = date(time.div_euclid(DAY));
        let change = |month| last_sunday(year, month) * DAY + 60 * MINUTE;
        match (change(3)..change(10)).contains(&time) {
            true => offset + 60,
            false => offset,
        }
    }

    /// The day and the minute in it.
    pub fn local(self, time: i64) -> (i64, u32) {
        let local = time + self.ahead(time) * MINUTE;
        let minute = local.rem_euclid(DAY) / MINUTE;
        (local.div_euclid(DAY), minute as u32)
    }

    /// The moment at which a clock there shows this time, given as if it were UTC. Of an hour that
    /// comes twice the first one.
    pub fn moment(self, local: i64) -> i64 {
        let winter = local - i64::from(self.offset) * MINUTE;
        let summer = winter - 60 * MINUTE;
        match summer + self.ahead(summer) * MINUTE == local {
            true => summer,
            false => winter,
        }
    }

    /// When a day begins. The clock is never changed at midnight , for that is asked of `summer`.
    pub fn start(self, day: i64) -> i64 {
        self.moment(day * DAY)
    }
}

/// Which of some periods a local time is in, by its place in the list, and the day to which that
/// period belongs: the day before for the morning of a night shift.
pub fn period_at(periods: &[Period], day: i64, minute: u32) -> Option<(usize, i64)> {
    periods.iter().enumerate().find_map(|(i, period)| {
        let on = |hours: &Hours, day: i64, minute: u32| {
            hours.days[weekday(day)] && (hours.from..hours.to).contains(&minute)
        };
        let any = |day, minute| period.hours.iter().any(|h| on(h, day, minute));
        if any(day, minute) {
            Some((i, day))
        } else if any(day - 1, minute + 1440) {
            Some((i, day - 1))
        } else {
            None
        }
    })
}

/// For each quarter of a week from Monday 00:00 how many of these hours hold it.
pub fn week<'a>(hours: impl IntoIterator<Item = &'a Hours>) -> Vec<u32> {
    let mut out = vec![0; WEEK];
    for hours in hours {
        for day in (0..7).filter(|d| hours.days[*d]) {
            for quarter in hours.from / QUARTER..hours.to / QUARTER {
                out[(day * 96 + quarter as usize) % WEEK] += 1;
            }
        }
    }
    out
}

/// `06:00`
pub fn clock_text(minute: u32) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// A quarter of a week, such as `mon 06:00`.
pub fn quarter_text(quarter: usize) -> String {
    let day = Weekday::ALL[quarter / 96 % 7];
    format!("{day} {}", clock_text(quarter as u32 % 96 * QUARTER))
}

impl Display for Clock {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let sign = if self.offset < 0 { '-' } else { '+' };
        write!(f, "utc {sign}{}", clock_text(self.offset.unsigned_abs()))?;
        f.write_str(if self.summer { " summer eu" } else { "" })
    }
}

impl Display for Hours {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let to = if self.to > 1440 {
            self.to - 1440
        } else {
            self.to
        };
        write!(f, "{}..{}", clock_text(self.from), clock_text(to))?;
        if self.days != [true; 7] {
            let mut runs: Vec<(usize, usize)> = Vec::new();
            for day in (0..7).filter(|d| self.days[*d]) {
                match runs.last_mut() {
                    Some((_, last)) if *last + 1 == day => *last = day,
                    _ => runs.push((day, day)),
                }
            }
            let word = |day: usize| Weekday::ALL[day].word();
            let runs: Vec<_> = (runs.iter())
                .map(|&(first, last)| match first == last {
                    true => word(first).to_string(),
                    false => format!("{}..{}", word(first), word(last)),
                })
                .collect();
            write!(f, " {}", runs.join(", "))?;
        }
        Ok(())
    }
}

impl Period {
    /// `06:00..14:00 mon..fri; 08:00..12:00 sat`
    pub fn times(&self) -> String {
        let hours: Vec<_> = self.hours.iter().map(Hours::to_string).collect();
        hours.join("; ")
    }
}
