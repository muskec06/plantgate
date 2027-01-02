// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Who took how much and when: quarters of an hour, put together by local time, shift and tariff.

use crate::tree::{Line, Tree};
use crate::{Amount, Millis, Origin, SLOT, slot};
use stationowl_core::lists::{Table, names};
use stationowl_core::model::calendar::{
    Clock, Period, clock_text, date, day_number, period_at, weekday,
};
use stationowl_core::model::{Id, Plant};
use std::collections::BTreeMap;

const MINUTE: Millis = 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Each {
    Hour,
    Day,
    Month,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Shift,
    Tariff,
}

/// How the time is divided; both give every shift of every day.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct By {
    pub time: Option<Each>,
    pub period: Option<Kind>,
}

impl By {
    /// `day`, `shift` or `day,shift`; nothing for a sum.
    pub fn parse(text: &str) -> Option<By> {
        let mut by = By::default();
        for word in text.split(',').filter(|w| !w.is_empty()) {
            let time = match word {
                "hour" => Some(Each::Hour),
                "day" => Some(Each::Day),
                "month" => Some(Each::Month),
                _ => None,
            };
            let period = match word {
                "shift" => Some(Kind::Shift),
                "tariff" => Some(Kind::Tariff),
                _ => None,
            };
            let fits = match (time, period) {
                (Some(_), _) => by.time.is_none(),
                (_, Some(_)) => by.period.is_none(),
                _ => false,
            };
            if !fits {
                return None;
            }
            by = By {
                time: time.or(by.time),
                period: period.or(by.period),
            };
        }
        Some(by)
    }
}

/// A part of the time.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// The beginning in local time: `2027-01`, `2027-01-02`, `2027-01-02T06:00`; empty for a sum.
    /// Where the clock is changed an hour has its distance from UTC, because one comes twice.
    pub time: String,
    /// The name of the shift or tariff; empty when there is none at this time.
    pub period: String,
}

/// Energy of a point in a group of time, or what is missing behind it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sum {
    /// kWh with the arrows, and against them.
    pub taken: f64,
    pub given: f64,
    /// kvarh, where it is measured.
    pub reactive: Option<f64>,
    /// The part of the time in which it was known, 0 to 1.
    pub known: f64,
    /// kWh that went through while nobody looked and that may belong to the time before; not in
    /// the others.
    pub unsure: f64,
    /// How often a counter began anew.
    pub restarts: u32,
}

/// What is asked.
#[derive(Clone, Copy, Debug)]
pub struct Query {
    pub from: Millis,
    pub to: Millis,
    /// When the amounts were written for the last time.
    pub until: Millis,
    pub by: By,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    /// What is really in it: nothing from before the first amount or after the last one.
    pub from: Millis,
    pub to: Millis,
    pub clock: Clock,
    pub groups: Vec<Group>,
    pub lines: Vec<(usize, Line)>,
    /// How long each group was, without what has not come yet.
    pub lengths: Vec<Millis>,
    /// For each group the sums of all lines.
    pub sums: Vec<Vec<Sum>>,
}

type Slots = BTreeMap<String, Vec<(Millis, Amount)>>;

/// `2027-01-02T06:00`
pub fn local_text(clock: Clock, time: Millis) -> String {
    let (day, minute) = clock.local(time);
    format!("{}T{}", day_text(day), clock_text(minute))
}

/// `2027-01-02`
pub fn day_text(day: i64) -> String {
    let (year, month, day) = date(day);
    format!("{year:04}-{month:02}-{day:02}")
}

/// A day, week, month or year of the calendar, and its neighbours; all as day numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub before: i64,
    pub from: i64,
    /// Also the end.
    pub after: i64,
}

impl Window {
    /// The one that holds a day; `span` is `day`, `week`, `month` or `year`.
    pub fn parse(span: &str, day: i64) -> Option<Window> {
        let (year, month, _) = date(day);
        // months go on counting over the years
        let month = |more: i64| {
            let n = year * 12 + month - 1 + more;
            day_number(n.div_euclid(12), n.rem_euclid(12) + 1, 1)
        };
        let (before, from, after) = match span {
            "day" => (day - 1, day, day + 1),
            "week" => {
                let monday = day - weekday(day) as i64;
                (monday - 7, monday, monday + 7)
            }
            "month" => (month(-1), month(0), month(1)),
            "year" => {
                let year = |more| day_number(year + more, 1, 1);
                (year(-1), year(0), year(1))
            }
            _ => return None,
        };
        Some(Window {
            before,
            from,
            after,
        })
    }
}

/// The groups of all slots in time, and to which each slot belongs.
fn groups(
    plant: &Plant,
    clock: Clock,
    from: Millis,
    to: Millis,
    by: By,
) -> (Vec<Group>, Vec<usize>) {
    let periods: &[Period] = match by.period {
        None => &[],
        Some(Kind::Shift) => &plant.shifts,
        Some(Kind::Tariff) => &plant.tariffs,
    };
    // a period that there is none of stands last
    let mut found: BTreeMap<(Millis, usize), Vec<usize>> = BTreeMap::new();
    let count = ((to - from) / SLOT).max(0) as usize;
    for i in 0..count {
        let time = from + i as Millis * SLOT;
        let (day, minute) = clock.local(time);
        let (period, day_of) = match period_at(periods, day, minute) {
            Some((period, of)) if by.period == Some(Kind::Shift) => (period, of),
            Some((period, _)) => (period, day),
            None => (usize::MAX, day),
        };
        let begin = match by.time {
            None => 0,
            Some(Each::Hour) => time - Millis::from(minute % 60) * MINUTE,
            Some(Each::Day) => clock.start(day_of),
            Some(Each::Month) => {
                let (year, month, _) = date(day_of);
                clock.start(day_number(year, month, 1))
            }
        };
        found.entry((begin, period)).or_default().push(i);
    }
    let mut of = vec![0; count];
    let mut out = Vec::new();
    for ((begin, period), slots) in found {
        slots.iter().for_each(|i| of[*i] = out.len());
        let (day, _) = clock.local(begin);
        let time = match by.time {
            None => String::new(),
            Some(Each::Hour) if clock.summer => {
                let ahead = clock.ahead(begin) as u32;
                format!("{}+{}", local_text(clock, begin), clock_text(ahead))
            }
            Some(Each::Hour) => local_text(clock, begin),
            Some(Each::Day) => day_text(day),
            Some(Each::Month) => day_text(day)[..7].to_string(),
        };
        let period = periods
            .get(period)
            .map_or(String::new(), |p| p.name.clone());
        out.push(Group { time, period });
    }
    (out, of)
}

/// One tag in all groups: with the arrows, against them, unsure, seen, restarts.
#[derive(Clone, Copy, Debug, Default)]
struct Part {
    forward: f64,
    back: f64,
    unsure: f64,
    seen: Millis,
    restarts: u32,
}

/// What a report divides.
struct Time<'a> {
    from: Millis,
    of: &'a [usize],
    groups: usize,
}

impl Time<'_> {
    fn group(&self, time: Millis) -> Option<usize> {
        let i = usize::try_from((time - self.from).div_euclid(SLOT)).ok()?;
        self.of.get(i).copied()
    }

    fn parts(&self, slots: Option<&Vec<(Millis, Amount)>>) -> Vec<Part> {
        let mut out = vec![Part::default(); self.groups];
        for (time, amount) in slots.into_iter().flatten() {
            let Some(group) = self.group(*time) else {
                continue;
            };
            let part = &mut out[group];
            part.forward += amount.forward;
            part.back += amount.back;
            part.seen += amount.seen.min(SLOT);
            part.restarts += amount.restarts;
            if let Some(gap) = amount.gap {
                // in one group it does not matter when it was
                let mut before = *time;
                while before > slot(gap.since) && self.group(before) == Some(group) {
                    before -= SLOT;
                }
                match self.group(before) == Some(group) {
                    true => part.forward += gap.forward,
                    false => part.unsure += gap.forward,
                }
            }
        }
        out
    }
}

/// Puts the amounts together. `slots` are those of each tag, by its id.
pub fn report(plant: &Plant, tree: &Tree, slots: &Slots, query: &Query) -> Report {
    let clock = plant.clock.unwrap_or_default();
    let first = (slots.values().filter_map(|s| s.first()).map(|(t, _)| *t)).min();
    let last = query.to.min(query.until);
    // without any amount there is no time that was counted
    let from = first.map_or(last, |first| slot(query.from.max(first)));
    let to = slot(last + SLOT - 1).max(from);
    let to = if first.is_some() { to } else { from };
    let (groups, of) = groups(plant, clock, from, to, query.by);
    let time = Time {
        from,
        of: &of,
        groups: groups.len(),
    };
    // how long each group was, without what has not come yet
    let mut lengths = vec![0; groups.len()];
    for (i, group) in of.iter().enumerate() {
        let begin = from + i as Millis * SLOT;
        lengths[*group] += (begin + SLOT).min(last) - begin;
    }
    let of_tag = |tag: &Option<Id>| {
        let tag = tag.as_ref()?;
        Some(time.parts(slots.get(tag.as_str())))
    };
    let points: Vec<Vec<Sum>> = (tree.points.iter())
        .map(|point| {
            let taken = of_tag(&point.taken);
            let given = of_tag(&point.given);
            let reactive = of_tag(&point.reactive);
            let sum = |group: usize| {
                let of = |parts: &Option<Vec<Part>>| parts.as_ref().map(|parts| parts[group]);
                let (taken, given) = (of(&taken), of(&given));
                let all = [taken, given].into_iter().flatten();
                let seen = all.clone().map(|p| p.seen).min().unwrap_or(0);
                Sum {
                    taken: taken.map_or(0.0, |p| p.forward),
                    given: given.map_or(0.0, |p| p.forward) + taken.map_or(0.0, |p| p.back),
                    reactive: of(&reactive).map(|p| p.forward),
                    known: match lengths[group] {
                        0 => 0.0,
                        length => (seen as f64 / length as f64).min(1.0),
                    },
                    unsure: all.clone().map(|p| p.unsure).sum(),
                    restarts: all.map(|p| p.restarts).sum(),
                }
            };
            (0..groups.len()).map(sum).collect()
        })
        .collect();
    let lines = tree.lines();
    let sums = (0..groups.len()).map(|group| {
        let one = |line: &Line| match line {
            Line::Point(i) => points[*i][group],
            Line::Rest(zone) => {
                let zone = &tree.zones[*zone];
                let net = |i: &usize| points[*i][group].taken - points[*i][group].given;
                let all = zone.into.iter().chain(&zone.out);
                let all = all.map(|i| &points[*i][group]);
                Sum {
                    taken: zone.into.iter().map(net).sum::<f64>()
                        - zone.out.iter().map(net).sum::<f64>(),
                    given: 0.0,
                    reactive: None,
                    // as good as the worst of them
                    known: all.clone().map(|s| s.known).fold(1.0, f64::min),
                    unsure: all.clone().map(|s| s.unsure).sum(),
                    restarts: all.map(|s| s.restarts).sum(),
                }
            }
        };
        lines.iter().map(|(_, line)| one(line)).collect()
    });
    Report {
        from,
        to: last.max(from),
        clock,
        sums: sums.collect(),
        lengths,
        groups,
        lines,
    }
}

fn kilo(value: f64) -> String {
    // never "-0.0"
    format!("{:.1}", (value * 10.0).round() / 10.0 + 0.0)
}

impl Report {
    /// Only what is or stands in one of these; everything without any.
    pub fn only(mut self, tree: &Tree, ids: &[&str]) -> Report {
        let fits = |line: &Line| match line {
            Line::Rest(_) => false,
            Line::Point(i) => ids.iter().any(|id| {
                let rest = tree.points[*i].id.as_str().strip_prefix(id);
                rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            }),
        };
        if !ids.is_empty() {
            let keep: Vec<bool> = self.lines.iter().map(|(_, line)| fits(line)).collect();
            let least = self.lines.iter().zip(&keep).filter(|(_, keep)| **keep);
            let least = least.map(|((depth, _), _)| *depth).min().unwrap_or(0);
            for sums in &mut self.sums {
                let mut keep = keep.iter();
                sums.retain(|_| keep.next() == Some(&true));
            }
            let mut keep = keep.iter();
            self.lines.retain(|_| keep.next() == Some(&true));
            self.lines.iter_mut().for_each(|(depth, _)| *depth -= least);
        }
        self
    }

    /// What a line is called: the id of its point, or of those that feed a rest.
    pub fn name(tree: &Tree, line: Line) -> String {
        match line {
            Line::Point(i) => tree.points[i].id.to_string(),
            Line::Rest(zone) => format!("after {}", feeders(tree, Some(zone))),
        }
    }

    /// The ids of what feeds a line.
    pub fn fed_by(tree: &Tree, line: Line) -> String {
        feeders(
            tree,
            match line {
                Line::Point(i) => tree.points[i].above,
                Line::Rest(zone) => Some(zone),
            },
        )
    }

    /// For a person: levels are moved to the right, and what is unsure is said in words.
    pub fn table(&self, plant: &Plant, tree: &Tree) -> Table {
        let (time, period) = (self.has(|g| &g.time), self.has(|g| &g.period));
        let given = self.sums.iter().flatten().any(|s| s.given != 0.0);
        let reactive = self.sums.iter().flatten().any(|s| s.reactive.is_some());
        let mut columns = Vec::new();
        for (there, name) in [
            (time, "time"),
            (period, "period"),
            (true, "where"),
            (true, "label"),
            (true, "kWh"),
            (given, "given"),
            (reactive, "kvarh"),
            (true, "notes"),
        ] {
            if there {
                columns.push(name.to_string());
            }
        }
        let rows = self.rows(|group, (depth, line), sum| {
            let mut row = Vec::new();
            if time {
                row.push(group.time.clone());
            }
            if period {
                row.push(or_dash(&group.period));
            }
            row.push(match line {
                Line::Point(i) => format!("{}{}", "  ".repeat(depth), tree.points[i].id),
                Line::Rest(_) => format!("{}(not measured)", "  ".repeat(depth)),
            });
            row.push(label(plant, tree, line));
            row.push(kilo(sum.taken));
            if given {
                row.push(kilo(sum.given));
            }
            if reactive {
                row.push(sum.reactive.map_or(String::new(), kilo));
            }
            row.push(notes(tree, line, sum));
            row
        });
        Table { columns, rows }
    }

    /// For a program: every row stands for itself.
    pub fn csv(&self, plant: &Plant, tree: &Tree) -> Table {
        let columns = [
            "time", "period", "where", "label", "after", "origin", "kWh", "given", "kvarh",
            "known", "unsure", "restarts",
        ];
        let rows = self.rows(|group, (_, line), sum| {
            let (id, origin) = match line {
                Line::Point(i) => (tree.points[i].id.to_string(), origin(tree.points[i].origin)),
                Line::Rest(_) => (String::new(), "rest"),
            };
            vec![
                group.time.clone(),
                group.period.clone(),
                id,
                label(plant, tree, line),
                Report::fed_by(tree, line),
                origin.to_string(),
                format!("{:.3}", sum.taken + 0.0),
                format!("{:.3}", sum.given),
                sum.reactive.map_or(String::new(), |v| format!("{v:.3}")),
                format!("{:.3}", sum.known),
                format!("{:.3}", sum.unsure),
                sum.restarts.to_string(),
            ]
        });
        Table {
            columns: names(&columns),
            rows,
        }
    }

    fn has(&self, field: impl Fn(&Group) -> &String) -> bool {
        self.groups.iter().any(|g| !field(g).is_empty())
    }

    fn rows(&self, row: impl Fn(&Group, (usize, Line), &Sum) -> Vec<String>) -> Vec<Vec<String>> {
        let groups = self.groups.iter().zip(&self.sums);
        let rows = groups.flat_map(|(group, sums)| {
            let lines = self.lines.iter().zip(sums);
            lines.map(|(line, sum)| row(group, *line, sum))
        });
        rows.collect()
    }

    /// `2027-01-01T00:00 to 2027-01-02T07:38, utc +03:00`
    pub fn span(&self) -> String {
        let text = |time| local_text(self.clock, time);
        format!("{} to {}, {}", text(self.from), text(self.to), self.clock)
    }
}

/// `counter`, or `power` where nothing counts.
pub fn origin(origin: Origin) -> &'static str {
    match origin {
        Origin::Counter => "counter",
        Origin::Power => "power",
    }
}

fn or_dash(text: &str) -> String {
    if text.is_empty() { "-" } else { text }.to_string()
}

fn feeders(tree: &Tree, zone: Option<usize>) -> String {
    let into = zone.map_or(&[][..], |zone| &tree.zones[zone].into[..]);
    let ids: Vec<&str> = into.iter().map(|i| tree.points[*i].id.as_str()).collect();
    ids.join(" ")
}

/// The text of an equipment, or, where a template gives all the same, that of its unit before it.
pub fn label(plant: &Plant, tree: &Tree, line: Line) -> String {
    let Line::Point(i) = line else {
        return String::new();
    };
    let id = &tree.points[i].id;
    let unit = id.as_str().rsplit_once('/').map(|(unit, _)| unit);
    let unit = plant.units.iter().find(|u| Some(u.id.as_str()) == unit);
    let equipment = plant.equipment.iter().find(|e| e.id == *id);
    let unit = unit.map_or("", |u| &u.label);
    let own = equipment.map_or("", |e| &e.label);
    match equipment.is_some_and(|e| {
        plant
            .equipment
            .iter()
            .any(|o| o.id != e.id && o.label == own)
    }) {
        true if !unit.is_empty() => unit.to_string(),
        _ if own.is_empty() => unit.to_string(),
        _ => own.to_string(),
    }
}

fn notes(tree: &Tree, line: Line, sum: &Sum) -> String {
    let mut out = Vec::new();
    if let Line::Point(i) = line
        && tree.points[i].origin == Origin::Power
    {
        out.push("from power".to_string());
    }
    // less than half a percent is the beginning and the end of a scan
    if sum.known < 0.995 {
        let missing = (100.0 - sum.known * 100.0).round();
        out.push(format!("{missing} % of the time not seen"));
    }
    if sum.unsure > 0.0 {
        let text = "more while not seen, partly before this time";
        out.push(format!("{} {text}", kilo(sum.unsure)));
    }
    if sum.restarts > 0 {
        out.push(format!("counter began anew {} x", sum.restarts));
    }
    out.join("; ")
}
