// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! How much is used up of the limits of a service since it was done last: from the figures of the
//! days that are over and from a counter of hours in the device. Nothing is filled in: each limit
//! says how much of the time was seen. No clock, no disk.

use stationowl_core::model::calendar::{Clock, date, day_number};
use stationowl_core::model::service::{Every, Interval, Service};
use stationowl_figures::{Figures, Millis, Of};
use std::collections::BTreeMap;

const HOUR: Millis = 3_600_000;
const DAY: Millis = 24 * HOUR;
/// A counter shows whole hours or less, and its clock and ours differ a little.
const SLACK: f64 = 2.0;
/// From here on nobody asks what was not seen.
const WHOLE: f64 = 0.995;

/// That a service was done.
#[derive(Clone, Debug, PartialEq)]
pub struct Done {
    /// Under which it was written down.
    pub number: usize,
    pub at: Millis,
    pub by: String,
    /// What the counter of hours showed, if somebody looked.
    pub hours: Option<f64>,
    pub note: String,
}

/// In the order in which somebody has to look at them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    Due,
    Soon,
    /// Nothing is known of at least one limit, and the others are not reached.
    Unknown,
    Ok,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            State::Due => "due",
            State::Soon => "soon",
            State::Unknown => "unknown",
            State::Ok => "ok",
        }
    }
}

/// One limit and how far it is used up.
#[derive(Clone, Debug, PartialEq)]
pub struct Used {
    pub every: Every,
    /// In hours, starts, closings or, by the calendar, in days.
    pub used: f64,
    /// In the same: what it may be.
    pub of: f64,
    /// The day on which a limit of the calendar is reached.
    pub day: Option<i64>,
    /// How much of the time was seen, 0 to 1. Less than all: it is at least so much.
    pub known: f64,
    /// How often a counter went back or further than time did: another device, or a reset.
    pub jumps: u32,
}

impl Used {
    /// 1 when the limit is reached.
    pub fn part(&self) -> f64 {
        self.used / self.of
    }

    pub fn is_whole(&self) -> bool {
        self.known >= WHOLE
    }
}

/// How a service stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Standing {
    /// Since when it is counted: since it was done, or since the first day on record.
    pub since: Option<Millis>,
    /// `None`: nobody has written down yet that it was done.
    pub done: Option<Done>,
    /// In the order of the plant.
    pub limits: Vec<Used>,
    pub state: State,
}

impl Standing {
    /// Of the limit that is reached first.
    pub fn part(&self) -> f64 {
        self.limits.iter().map(Used::part).fold(0.0, f64::max)
    }
}

/// By the id of a measure of hours: when it was read and what it was.
pub type Counters = BTreeMap<String, (Millis, f64)>;

/// `days` are the closed ones in order, `done` is the last time the service was done.
pub fn standing(
    service: &Service,
    clock: Clock,
    days: &[Figures],
    counters: &Counters,
    done: Option<&Done>,
    now: Millis,
) -> Standing {
    let first = days.first().map(|day| day.from);
    let Some(since) = done.map(|d| d.at).or(first) else {
        return Standing {
            since: None,
            done: None,
            limits: service.every.iter().map(nothing).collect(),
            state: State::Unknown,
        };
    };
    let limits: Vec<Used> = (service.every.iter())
        .map(|every| match &every.of {
            None => by_calendar(every, clock, since, now),
            Some(of) => match of.value {
                Some(value) => by_state(
                    every,
                    (of.tag.as_str(), value),
                    clock,
                    days,
                    done,
                    since,
                    now,
                ),
                None => by_counter(every, of.tag.as_str(), days, counters, done, since, now),
            },
        })
        .collect();
    let most = limits.iter().map(Used::part).fold(0.0, f64::max);
    let state = if most >= 1.0 {
        State::Due
    } else if most >= 1.0 - f64::from(service.soon) / 100.0 {
        State::Soon
    } else if limits.iter().any(|l| l.known <= 0.0) {
        State::Unknown
    } else {
        State::Ok
    };
    Standing {
        since: Some(since),
        done: done.cloned(),
        limits,
        state,
    }
}

fn nothing(every: &Every) -> Used {
    Used {
        every: every.clone(),
        used: 0.0,
        of: f64::from(every.amount),
        day: None,
        known: 0.0,
        jumps: 0,
    }
}

/// The day so many days, weeks, months or years after another one. The 31st and a month without
/// one give its last day.
pub fn later(day: i64, amount: u32, interval: Interval) -> i64 {
    let amount = i64::from(amount);
    let months = match interval {
        Interval::Days => return day + amount,
        Interval::Weeks => return day + 7 * amount,
        Interval::Years => 12 * amount,
        _ => amount,
    };
    let (year, month, of_month) = date(day);
    let month = year * 12 + month - 1 + months;
    let start = |month: i64| day_number(month.div_euclid(12), month.rem_euclid(12) + 1, 1);
    (start(month) + of_month - 1).min(start(month + 1) - 1)
}

/// Reached when the day begins.
fn by_calendar(every: &Every, clock: Clock, since: Millis, now: Millis) -> Used {
    let begun = clock.local(since).0;
    let day = later(begun, every.amount, every.interval);
    // whole days, so that it is reached on a day and not at a time of it
    let used = (clock.local(now).0 - begun).max(0);
    Used {
        used: used as f64,
        of: (day - begun) as f64,
        day: Some(day),
        known: 1.0,
        ..nothing(every)
    }
}

/// The day on which it was done belongs to the time before.
fn by_state(
    every: &Every,
    (tag, value): (&str, usize),
    clock: Clock,
    days: &[Figures],
    done: Option<&Done>,
    since: Millis,
    now: Millis,
) -> Used {
    let begin = match done {
        Some(_) => clock.start(clock.local(since).0 + 1),
        None => since,
    };
    let (mut time, mut came, mut seen) = (0, 0, 0);
    for day in days.iter().filter(|day| day.from >= begin) {
        if let Some(Of::State(state)) = day.tags.get(tag) {
            let (there, often) = state
                .values
                .get(&(value as i64))
                .copied()
                .unwrap_or_default();
            time += there;
            came += u64::from(often);
            seen += state.seen();
        }
    }
    // yesterday may not be closed yet; a day before it that is missing was not seen
    let today = clock.start(clock.local(now).0);
    let end = match days.last() {
        Some(day) if today - day.to <= DAY + HOUR => day.to,
        _ => today,
    };
    let used = match every.interval {
        Interval::Hours => time as f64 / HOUR as f64,
        _ => came as f64,
    };
    Used {
        used,
        known: part(seen, end - begin),
        ..nothing(every)
    }
}

/// Of a time that has not begun yet everything is known.
fn part(seen: Millis, length: Millis) -> f64 {
    match length {
        ..=0 => 1.0,
        _ => (seen as f64 / length as f64).clamp(0.0, 1.0),
    }
}

fn by_counter(
    every: &Every,
    tag: &str,
    days: &[Figures],
    counters: &Counters,
    done: Option<&Done>,
    since: Millis,
    now: Millis,
) -> Used {
    let mut points: Vec<(Millis, f64)> = Vec::new();
    let mut heard = since;
    for day in days {
        if let Some(Of::Measure(of)) = day.tags.get(tag) {
            points.extend(
                [of.lowest, of.highest]
                    .into_iter()
                    .flatten()
                    .map(|v| (v.time, v.value)),
            );
            // a counter of a machine that stands still is known, and does not move
            if of.seen > 0 {
                heard = heard.max(day.to);
            }
        }
    }
    if let Some(now) = counters.get(tag) {
        points.push(*now);
        heard = heard.max(now.0);
    }
    points.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let after = points.partition_point(|(time, _)| *time <= since);
    let begin = match done.and_then(|d| d.hours) {
        Some(hours) => Some((since, hours)),
        // what it was when it was read for the last time before, or else for the first time after
        None => after
            .checked_sub(1)
            .and_then(|i| points.get(i))
            .or(points.first())
            .copied(),
    };
    let Some(begin) = begin else {
        return nothing(every);
    };
    let (used, jumps) = climb(begin, &points[after..]);
    Used {
        used,
        // before it was read for the first time nobody knows what it did
        known: part(heard - since.max(begin.0), now.max(heard) - since),
        jumps,
        ..nothing(every)
    }
}

/// How far a counter went up, and how often it went in a way in which no counter of hours goes.
fn climb(begin: (Millis, f64), points: &[(Millis, f64)]) -> (f64, u32) {
    let fits = |(then, old): (Millis, f64), (time, new): (Millis, f64)| {
        (0.0..=(time - then) as f64 / HOUR as f64 + SLACK).contains(&(new - old))
    };
    let (mut sum, mut jumps, mut last) = (0.0, 0, begin);
    // where it was before it jumped: one wrong reading is no new device
    let mut before: Option<(Millis, f64)> = None;
    for point in points.iter().copied() {
        if fits(last, point) {
            sum += point.1 - last.1;
        } else if let Some(old) = before.filter(|old| fits(*old, point)) {
            sum += point.1 - old.1;
            jumps -= 1;
            before = None;
        } else {
            jumps += 1;
            before = Some(last);
        }
        last = point;
    }
    (sum, jumps)
}

/// What is due comes first, then what will be next.
pub fn order(a: &Standing, b: &Standing) -> std::cmp::Ordering {
    (a.state.cmp(&b.state)).then(b.part().total_cmp(&a.part()))
}
