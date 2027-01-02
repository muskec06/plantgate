// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! One report of the plant for one day or month, out of the days that are closed (D-126) and the
//! amounts of energy.

use crate::alarms::place;
use crate::days::{self, Name};
use crate::energy::{self, Question, Trouble, window};
use crate::services::{self, Upkeep, What};
use crate::{LAST, Millis};
use stationowl_core::lists::{Table, names};
use stationowl_core::model::calendar::{Clock, clock_text};
use stationowl_core::model::report::{Each, Report};
use stationowl_core::model::service::Interval;
use stationowl_core::model::{Plant, Tag};
use stationowl_energy::report::{Window, day_text, local_text};
use stationowl_energy::tree::Tree;
use stationowl_figures::{Alarm, Figures, Of, Outage, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const MINUTE: Millis = 60_000;
/// Less than half a percent is the beginning and the end of a scan.
const WHOLE: f64 = 0.995;

/// A report with its figures.
#[derive(Debug)]
pub struct Sheet {
    pub report: Report,
    pub clock: Clock,
    pub window: Window,
    /// Whether the one that follows can be asked for, and the one before.
    pub after: bool,
    pub before: bool,
    /// From the first closed day in it to the end of the last one.
    pub from: Millis,
    pub to: Millis,
    /// Whether that is all of it: no day is still to come.
    pub whole: bool,
    /// The part of the time in which the server looked, 0 to 1.
    pub known: f64,
    /// In the order in which somebody should look at them.
    pub notable: Vec<Notable>,
    pub energy: Option<(Tree, stationowl_energy::report::Report)>,
    /// The most frequent first.
    pub alarms: Vec<Told<Alarm>>,
    pub machines: Vec<Machine>,
    /// The one that was away for longest first.
    pub devices: Vec<(String, Outage)>,
    pub values: Vec<Measured>,
    /// What became due, then what was done.
    pub services: Vec<Upkeep>,
    /// How many services were due at the end.
    pub due: usize,
}

/// An alarm with its text and priority.
#[derive(Clone, Debug, PartialEq)]
pub struct Told<T> {
    pub id: String,
    pub label: String,
    pub priority: String,
    pub of: T,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    /// Of the state that tells it.
    pub id: String,
    pub label: String,
    pub ran: Millis,
    pub starts: u32,
    /// The part of the time in which the state was known.
    pub known: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    pub id: String,
    pub label: String,
    pub unit: String,
    pub digits: usize,
    pub lowest: Option<Value>,
    pub mean: Option<f64>,
    pub highest: Option<Value>,
    pub known: f64,
}

/// What stands out.
#[derive(Clone, Debug, PartialEq)]
pub enum Notable {
    /// So much of the time nobody looked.
    Unseen(f64),
    /// The alarm that came most often, when it came more than once.
    Often(String, u32),
    /// The alarm that was on for longest.
    Long(String, Millis),
    /// So many alarms were on at the end.
    Open(usize),
    /// The device that did not answer for longest.
    Away(String, Millis),
    /// So many services were due at the end.
    Due(usize),
}

/// Which day or month: the one that holds a date, or the last one that is over.
pub fn sheet(
    folder: &Path,
    plant: &Plant,
    language: &str,
    name: &str,
    at: Option<&str>,
    now: Millis,
) -> Result<Sheet, Trouble> {
    let wrong = |text: String| Trouble::Question(text);
    let Some(report) = plant.reports.iter().find(|r| r.name == name) else {
        let all: Vec<&str> = plant.reports.iter().map(|r| r.name.as_str()).collect();
        let all = match all.is_empty() {
            true => "it has none".to_string(),
            false => format!("it has {}", all.join(", ")),
        };
        return Err(wrong(format!("the plant has no report '{name}'; {all}")));
    };
    let clock = plant.clock.unwrap_or_default();
    let span = days::span(folder).map_err(Trouble::Disk)?;
    let Some((first, last)) = span else {
        return Err(wrong(
            "no day is closed yet: that happens twelve minutes after midnight".to_string(),
        ));
    };
    let each = match report.each {
        Each::Day => "day",
        Each::Month => "month",
    };
    let latest = last_over(each, plant, clock, first, last)?;
    let window = match at {
        None => latest,
        Some(at) => window(plant, each, Some(at), now)?,
    };
    let (begin, end) = (clock.start(window.from), clock.start(window.after));
    let kept = days::read(folder, begin, end.min(LAST)).map_err(Trouble::Disk)?;
    let mut all = kept.days.into_iter();
    let Some(mut figures) = all.next() else {
        let there = |time| day_text(clock.local(time).0);
        return Err(wrong(format!(
            "nothing is kept of {}; closed days: {} to {}",
            day_text(window.from),
            there(first),
            there(last - 1)
        )));
    };
    all.for_each(|next| figures.add(&next));

    let told = plant.in_language(language);
    let own = told.reports.iter().find(|r| r.name == name);
    let report = own.unwrap_or(report).clone();
    let say = |text: &str| plant.translate(language, text);
    let span = (figures.from, figures.to);
    let (services, due) =
        services::between(folder, &told, span, |id| report.holds(id)).map_err(Trouble::Disk)?;
    let mut out = Sheet {
        services,
        due,
        clock,
        window,
        before: first < begin,
        after: last > end,
        from: figures.from,
        to: figures.to,
        whole: figures.to >= end,
        known: figures.known(figures.seen),
        notable: Vec::new(),
        energy: amounts(folder, &told, &report, &figures, now)?,
        alarms: alarms(&report, &figures, |id| match kept.names.get(id) {
            Some(Name::Alarm(text, priority)) => (say(text), priority.clone()),
            _ => (String::new(), String::new()),
        }),
        machines: machines(&report, &told, &figures, &kept.names, say),
        devices: figures
            .devices
            .iter()
            .map(|(p, o)| (p.clone(), *o))
            .collect(),
        values: values(&report, &told, &figures),
        report,
    };
    out.devices.retain(|(_, o)| o.lost > 0 || o.away > 0);
    if !out.report.of.is_empty() {
        let sources = plant.sources.iter();
        let read: BTreeSet<String> = sources
            .filter(|s| out.report.holds(s.tag.as_str()))
            .map(|s| place(&s.device, s.register().map_or(0, |r| r.station)))
            .collect();
        out.devices.retain(|(place, _)| read.contains(place));
    }
    out.devices.sort_by_key(|(_, o)| std::cmp::Reverse(o.away));
    out.notable = notable(&out);
    Ok(out)
}

/// The last day or month that is over and closed, or what there is of the first one.
fn last_over(
    each: &str,
    plant: &Plant,
    clock: Clock,
    first: Millis,
    last: Millis,
) -> Result<Window, Trouble> {
    // the clock of the plant may have been another one when a day was closed
    let holds = |time| window(plant, each, Some(&day_text(clock.local(time).0)), time);
    let own = holds(last - 1)?;
    if clock.start(own.after) <= last || own.from <= clock.local(first).0 {
        return Ok(own);
    }
    holds(clock.start(own.before))
}

fn amounts(
    folder: &Path,
    plant: &Plant,
    report: &Report,
    figures: &Figures,
    now: Millis,
) -> Result<Option<(Tree, stationowl_energy::report::Report)>, Trouble> {
    let (from, to) = (figures.from.to_string(), figures.to.to_string());
    let of: Vec<&str> = report.of.iter().map(|id| id.as_str()).collect();
    let question = Question {
        from: Some(&from),
        to: Some(&to),
        by: "",
        of: &of.join(","),
    };
    match energy::report(folder, plant, &question, now) {
        Ok((_, all)) if all.groups.is_empty() => Ok(None),
        Ok(found) => Ok(Some(found)),
        // a plant, or a part of it, without a meter
        Err(Trouble::Question(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

fn alarms(
    report: &Report,
    figures: &Figures,
    name: impl Fn(&str) -> (String, String),
) -> Vec<Told<Alarm>> {
    let all = figures.alarms.iter().filter(|(id, _)| report.holds(id));
    let mut all: Vec<_> = all
        .map(|(id, of)| {
            let (label, priority) = name(id);
            Told {
                id: id.clone(),
                label,
                priority,
                of: *of,
            }
        })
        .collect();
    all.sort_by_key(|a| std::cmp::Reverse((a.of.raised, a.of.on)));
    all
}

/// Of what is started and stopped. A machine that the plant no longer has is still told.
fn machines(
    report: &Report,
    plant: &Plant,
    figures: &Figures,
    names: &BTreeMap<String, Name>,
    say: impl Fn(&str) -> String,
) -> Vec<Machine> {
    let mut out = Vec::new();
    for (id, of) in &figures.tags {
        let (Of::State(state), Some(Name::State(label, values))) = (of, names.get(id)) else {
            continue;
        };
        let tag = plant.tags.iter().find(|t| t.id().as_str() == id);
        let owner = tag.and_then(|t| plant.equipment.iter().find(|e| e.id == *t.owner()));
        let runs = match tag {
            Some(_) => owner.is_some_and(|e| e.kind.runs()),
            None => values.iter().any(|v| v == "running"),
        };
        let on = Interval::Hours.value(values);
        let Some(on) = on.filter(|_| runs && report.holds(id)) else {
            continue;
        };
        let (ran, starts) = state.values.get(&(on as i64)).copied().unwrap_or_default();
        out.push(Machine {
            id: id.clone(),
            label: match owner {
                Some(e) if !e.label.is_empty() => e.label.clone(),
                _ => say(label),
            },
            ran,
            starts,
            known: figures.known(state.seen()),
        });
    }
    out
}

fn values(report: &Report, plant: &Plant, figures: &Figures) -> Vec<Measured> {
    let one = |id: &stationowl_core::model::Id| {
        let Some(Tag::Measure(m)) = plant.tags.iter().find(|t| t.id() == id) else {
            return None;
        };
        let of = figures.tags.get(id.as_str());
        let of = match of {
            Some(Of::Measure(of)) => of.clone(),
            _ => stationowl_figures::Measure::default(),
        };
        Some(Measured {
            id: id.to_string(),
            label: m.label.clone(),
            unit: m.unit.to_string(),
            digits: m.digits(),
            lowest: of.lowest,
            mean: of.mean(),
            highest: of.highest,
            known: figures.known(of.seen),
        })
    };
    report.values.iter().filter_map(one).collect()
}

fn notable(sheet: &Sheet) -> Vec<Notable> {
    let mut out = Vec::new();
    if sheet.known < WHOLE {
        out.push(Notable::Unseen(1.0 - sheet.known));
    }
    if let Some((place, outage)) = sheet.devices.first() {
        out.push(Notable::Away(place.clone(), outage.away));
    }
    let open = sheet.alarms.iter().filter(|a| a.of.open).count();
    if open > 0 {
        out.push(Notable::Open(open));
    }
    if let Some(most) = sheet.alarms.first().filter(|a| a.of.raised > 1) {
        out.push(Notable::Often(most.id.clone(), most.of.raised));
    }
    let longest = sheet.alarms.iter().rev().max_by_key(|a| a.of.on);
    if let Some(longest) = longest.filter(|a| a.of.on > 0) {
        out.push(Notable::Long(longest.id.clone(), longest.of.on));
    }
    if sheet.due > 0 {
        out.push(Notable::Due(sheet.due));
    }
    out
}

/// `3 h 05 min`, `12 min`, `40 s`
fn length(time: Millis) -> String {
    let minutes = (time + MINUTE / 2) / MINUTE;
    match minutes {
        0 => format!("{} s", (time + 500) / 1000),
        ..60 => format!("{minutes} min"),
        _ => format!("{} h {:02} min", minutes / 60, minutes % 60),
    }
}

fn percent(part: f64) -> String {
    // never "100 %" of what is not whole
    let most = if part >= 1.0 { 100.0 } else { 99.0 };
    format!("{} %", (part * 100.0).round().clamp(1.0, most))
}

fn unseen(known: f64) -> String {
    match known < WHOLE {
        true => format!("{} of the time not seen", percent(1.0 - known)),
        false => String::new(),
    }
}

impl Sheet {
    /// `2027-01-02` or `2027-01`
    pub fn title(&self) -> String {
        let text = day_text(self.window.from);
        match self.report.each {
            Each::Day => text,
            Each::Month => text[..7].to_string(),
        }
    }

    /// For a person: what stands out, then the tables with at most `limit` rows each.
    pub fn text(&self, plant: &Plant, limit: usize) -> String {
        let clock = |time| local_text(self.clock, time).replace('T', " ");
        let label = match self.report.label.is_empty() {
            true => String::new(),
            false => format!(" \"{}\"", self.report.label),
        };
        let mut out = format!(
            "{}{label} {}: {} to {}, {}\n",
            self.report.name,
            self.title(),
            clock(self.from),
            clock(self.to),
            self.clock
        );
        if !self.whole {
            out += "- it is not over yet\n";
        }
        for one in &self.notable {
            let text = match one {
                Notable::Unseen(part) => format!("{} of the time was not seen", percent(*part)),
                Notable::Often(id, n) => format!("most frequent alarm: {id}, {n} times"),
                Notable::Long(id, time) => {
                    format!("on for longest: {id}, {}", length(*time))
                }
                Notable::Due(1) => "1 service was due at the end".to_string(),
                Notable::Due(n) => format!("{n} services were due at the end"),
                Notable::Open(1) => "1 alarm was on at the end".to_string(),
                Notable::Open(n) => format!("{n} alarms were on at the end"),
                Notable::Away(place, time) => {
                    format!("did not answer for longest: {place}, {}", length(*time))
                }
            };
            out += &format!("- {text}\n");
        }
        let mut add = |title: &str, table: Table| {
            if !table.rows.is_empty() {
                out += &format!("\n{title}\n{}", table.to_text(limit));
            }
        };
        if let Some((tree, energy)) = &self.energy {
            add("energy", energy.table(plant, tree));
        }
        let rows = self.alarms.iter().map(|a| {
            let waited = match a.of.acknowledged {
                0 => String::new(),
                n => length(a.of.waited / Millis::from(n)),
            };
            let open = if a.of.open { "on at the end" } else { "" };
            let cells = [&a.id, &a.label, &a.priority].map(Clone::clone);
            let more = [a.of.raised.to_string(), length(a.of.on), waited];
            [cells.to_vec(), more.to_vec(), vec![open.to_string()]].concat()
        });
        let columns = [
            "alarm",
            "text",
            "priority",
            "raised",
            "on for",
            "acknowledged after",
            "",
        ];
        add("alarms", table(&columns, rows));
        let rows = self.machines.iter().map(|m| {
            let cells = [m.id.clone(), m.label.clone(), length(m.ran)];
            [cells.to_vec(), vec![m.starts.to_string(), unseen(m.known)]].concat()
        });
        add(
            "machines",
            table(&["state", "label", "ran for", "starts", ""], rows),
        );
        let rows = self.devices.iter().map(|(place, o)| {
            let open = if o.open { "still away at the end" } else { "" };
            vec![
                place.clone(),
                o.lost.to_string(),
                length(o.away),
                open.to_string(),
            ]
        });
        add(
            "devices that did not answer",
            table(&["device/station", "times", "away for", ""], rows),
        );
        let day = self.report.each == Each::Day;
        let rows = self.values.iter().map(|v| {
            let digits = v.digits;
            let when = |value: &Value| match day {
                true => clock_text(self.clock.local(value.time).1),
                false => clock(value.time),
            };
            let extreme = |value: Option<Value>| {
                value.map_or([String::new(), String::new()], |value| {
                    [format!("{:.digits$}", value.value), when(&value)]
                })
            };
            let mean = v
                .mean
                .map_or(String::new(), |mean| format!("{mean:.digits$}"));
            [
                vec![v.id.clone(), v.label.clone()],
                extreme(v.lowest).to_vec(),
                vec![mean],
                extreme(v.highest).to_vec(),
                vec![v.unit.clone(), unseen(v.known)],
            ]
            .concat()
        });
        let columns = [
            "measure", "label", "lowest", "at", "mean", "highest", "at", "unit", "",
        ];
        add("values", table(&columns, rows));
        let rows = self.services.iter().map(|one| {
            let what = match &one.what {
                What::Due { open: true } => "became due, still due at the end".to_string(),
                What::Due { open: false } => "became due".to_string(),
                What::Done(done) => format!("done {} by {}", clock(done.at), done.by),
            };
            let note = match &one.what {
                What::Done(done) => done.note.clone(),
                What::Due { .. } => String::new(),
            };
            let (id, text) = (one.service.id.to_string(), one.service.text.clone());
            vec![id, text, what, note]
        });
        add(
            "maintenance",
            table(&["service", "what to do", "", "note"], rows),
        );
        out
    }

    /// For a program: one figure a row, each row stands for itself.
    pub fn csv(&self, plant: &Plant) -> Table {
        let mut rows = Vec::new();
        let title = self.title();
        let hours = |time: Millis| format!("{:.3}", time as f64 / 3_600_000.0);
        let when = |time| local_text(self.clock, time);
        let mut add = |part: &str,
                       id: &str,
                       label: &str,
                       figure: &str,
                       value: String,
                       unit: &str,
                       time: String| {
            let cells = [
                &self.report.name,
                title.as_str(),
                part,
                id,
                label,
                figure,
                &value,
                unit,
                &time,
            ];
            rows.push(names(&cells));
        };
        let part = |known: f64| format!("{known:.3}");
        add("all", "", "", "known", part(self.known), "", String::new());
        if let Some((tree, energy)) = &self.energy {
            let table = energy.csv(plant, tree);
            for row in &table.rows {
                let (id, label) = match row[2].is_empty() {
                    true => (format!("after {}", row[4]), "not measured"),
                    false => (row[2].clone(), row[3].as_str()),
                };
                for (i, unit) in [(6, "kWh"), (7, "kWh"), (8, "kvarh"), (9, ""), (10, "kWh")] {
                    let figure = match i {
                        6 => "taken",
                        8 => "reactive",
                        _ => &table.columns[i],
                    };
                    if !row[i].is_empty() {
                        add(
                            "energy",
                            &id,
                            label,
                            figure,
                            row[i].clone(),
                            unit,
                            String::new(),
                        );
                    }
                }
            }
        }
        for a in &self.alarms {
            let figures = [
                ("raised", a.of.raised.to_string(), ""),
                ("on", hours(a.of.on), "h"),
                ("acknowledged", a.of.acknowledged.to_string(), ""),
                ("waited", hours(a.of.waited), "h"),
                ("longest-wait", hours(a.of.longest), "h"),
                ("open", u8::from(a.of.open).to_string(), ""),
            ];
            for (figure, value, unit) in figures {
                add("alarm", &a.id, &a.label, figure, value, unit, String::new());
            }
        }
        for m in &self.machines {
            add(
                "machine",
                &m.id,
                &m.label,
                "ran",
                hours(m.ran),
                "h",
                String::new(),
            );
            add(
                "machine",
                &m.id,
                &m.label,
                "starts",
                m.starts.to_string(),
                "",
                String::new(),
            );
            add(
                "machine",
                &m.id,
                &m.label,
                "known",
                part(m.known),
                "",
                String::new(),
            );
        }
        for (place, o) in &self.devices {
            add(
                "device",
                place,
                "",
                "lost",
                o.lost.to_string(),
                "",
                String::new(),
            );
            add(
                "device",
                place,
                "",
                "away",
                hours(o.away),
                "h",
                String::new(),
            );
            add(
                "device",
                place,
                "",
                "open",
                u8::from(o.open).to_string(),
                "",
                String::new(),
            );
        }
        for v in &self.values {
            let digits = v.digits;
            for (figure, value) in [("lowest", v.lowest), ("highest", v.highest)] {
                if let Some(value) = value {
                    let text = format!("{:.digits$}", value.value);
                    add(
                        "value",
                        &v.id,
                        &v.label,
                        figure,
                        text,
                        &v.unit,
                        when(value.time),
                    );
                }
            }
            if let Some(mean) = v.mean {
                // one digit more than a single value has
                let text = format!("{mean:.*}", digits + 1);
                add(
                    "value",
                    &v.id,
                    &v.label,
                    "mean",
                    text,
                    &v.unit,
                    String::new(),
                );
            }
            add(
                "value",
                &v.id,
                &v.label,
                "known",
                part(v.known),
                "",
                String::new(),
            );
        }
        for one in &self.services {
            let (id, text) = (one.service.id.as_str(), one.service.text.as_str());
            let mut tell = |figure: &str, value: String, time: String| {
                add("service", id, text, figure, value, "", time);
            };
            match &one.what {
                What::Due { open } => {
                    tell("became-due", "1".to_string(), String::new());
                    tell("open", u8::from(*open).to_string(), String::new());
                }
                What::Done(done) => tell("done-by", done.by.clone(), when(done.at)),
            }
        }
        let columns = [
            "report", "of", "part", "id", "label", "figure", "value", "unit", "time",
        ];
        Table {
            columns: names(&columns),
            rows,
        }
    }
}

fn table(columns: &[&str], rows: impl Iterator<Item = Vec<String>>) -> Table {
    Table {
        columns: names(columns),
        rows: rows.collect(),
    }
}

/// Which reports there are and which days are closed.
pub fn list(folder: &Path, plant: &Plant) -> std::io::Result<Table> {
    let clock = plant.clock.unwrap_or_default();
    let span = days::span(folder)?;
    let day = |time| day_text(clock.local(time).0);
    let (from, to) = match span {
        Some((first, last)) => (day(first), day(last - 1)),
        None => (String::new(), String::new()),
    };
    let rows = plant.reports.iter().map(|r| {
        let cells = [&r.name, &r.label, r.each.word(), &from, &to];
        names(&cells)
    });
    Ok(table(
        &["name", "label", "each", "first day", "last day"],
        rows,
    ))
}
