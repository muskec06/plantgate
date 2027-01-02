// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What is different between two models of a plant, by id, and what that means for a plant that
//! has been running with the first one.

use super::report::clauses;
use super::service::limits;
use super::{Id, Plant, Tag};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Display, Formatter};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    Removed,
    Added,
    Changed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    pub change: Change,
    /// `tag`, `alarm`, `unit` …
    pub kind: &'static str,
    pub id: String,
    /// For a change: field, before, after.
    pub fields: Vec<(&'static str, String, String)>,
    /// What it means for the running plant, where it means something.
    pub meaning: Option<String>,
}

impl Display for Difference {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let sign = match self.change {
            Change::Removed => '-',
            Change::Added => '+',
            Change::Changed => '~',
        };
        write!(f, "{sign} {} {}", self.kind, self.id)?;
        for (i, (name, before, after)) in self.fields.iter().enumerate() {
            let or = |text: &str| {
                if text.is_empty() {
                    "none".to_string()
                } else {
                    text.to_string()
                }
            };
            let comma = if i == 0 { ":" } else { "," };
            write!(f, "{comma} {name} {} -> {}", or(before), or(after))?;
        }
        Ok(())
    }
}

type Fields = Vec<(&'static str, String)>;

fn show<T: Display>(value: Option<T>) -> String {
    value.map_or(String::new(), |v| v.to_string())
}

/// Everything that has an id, as text by field.
fn items(plant: &Plant) -> BTreeMap<(&'static str, String), Fields> {
    let mut out = BTreeMap::new();
    let mut add = |kind, id: String, fields: Fields| {
        out.insert((kind, id), fields);
    };
    add("plant", String::new(), vec![("label", plant.label.clone())]);
    if let Some(clock) = plant.clock {
        add("time", String::new(), vec![("clock", clock.to_string())]);
    }
    for (kind, periods) in [("shift", &plant.shifts), ("tariff", &plant.tariffs)] {
        for one in periods {
            let fields = vec![("label", one.label.clone()), ("hours", one.times())];
            add(kind, one.name.clone(), fields);
        }
    }
    for one in &plant.reports {
        let fields = vec![("label", one.label.clone()), ("holds", clauses(one))];
        add("report", one.name.clone(), fields);
    }
    for unit in &plant.units {
        let fields = vec![("label", unit.label.clone()), ("screen", show(unit.screen))];
        add("unit", unit.id.to_string(), fields);
    }
    for node in &plant.nodes {
        add(
            "node",
            node.id.to_string(),
            vec![
                ("label", node.label.clone()),
                ("hints", node.hints.to_string()),
            ],
        );
    }
    for e in &plant.equipment {
        let properties: Vec<_> = e
            .properties
            .iter()
            .map(|(k, v)| format!("{k} {v}"))
            .collect();
        let fields = vec![
            ("kind", e.kind.to_string()),
            ("label", e.label.clone()),
            ("properties", properties.join(" ")),
            ("hints", e.hints.to_string()),
        ];
        add("equipment", e.id.to_string(), fields);
    }
    for tag in &plant.tags {
        let mut fields = vec![
            ("label", tag.label().to_string()),
            ("on", tag.owner().to_string()),
        ];
        match tag {
            Tag::Measure(m) => {
                fields.push(("unit", m.unit.to_string()));
                fields.push((
                    "range",
                    show(m.range.map(|(low, high)| format!("{low}..{high}"))),
                ));
                let counts = if m.given { "given" } else { "" };
                fields.push(("counts", counts.to_string()));
            }
            Tag::State(s) => fields.push(("values", s.values.join("|"))),
        }
        add("tag", tag.id().to_string(), fields);
    }
    for a in &plant.alarms {
        let fields = vec![
            ("limit", format!("{} {}", a.op, a.limit)),
            ("priority", a.priority.to_string()),
            ("delay", show(a.delay)),
            ("deadband", show(a.deadband)),
            ("text", a.text.clone()),
        ];
        add("alarm", a.id.to_string(), fields);
    }
    for s in &plant.services {
        let fields = vec![
            ("due", limits(s)),
            ("soon", format!("{} %", s.soon)),
            ("text", s.text.clone()),
        ];
        add("service", s.id.to_string(), fields);
    }
    for s in &plant.sources {
        let fields = vec![("place", s.place()), ("type", s.meaning())];
        add("source", s.tag.to_string(), fields);
    }
    for c in &plant.commands {
        add("command", c.name(), vec![("place", c.place())]);
    }
    for c in &plant.conditions {
        let id = format!("{} {} needs {} {}", c.equipment, c.order, c.tag, c.op);
        let fields = vec![("limit", c.limit.to_string()), ("text", c.text.clone())];
        add("condition", id, fields);
    }
    for c in &plant.connections {
        let arrow = if c.directed { "->" } else { "--" };
        let id = format!("{} {arrow} {}", c.from, c.to);
        add("connection", id, vec![("medium", show(c.medium))]);
    }
    for (language, texts) in &plant.texts {
        for (text, other) in texts {
            add(
                "text",
                format!("{language} \"{text}\""),
                vec![("text", other.clone())],
            );
        }
    }
    for one in &plant.allowed {
        let at = one.at.as_ref().map_or("the plant", Id::as_str);
        add(
            "allow",
            format!("{} on {at}", one.rule),
            vec![("reason", one.reason.clone())],
        );
    }
    out
}

/// The differences: what is gone, what is new, what is changed; by kind and id.
pub fn diff(old: &Plant, new: &Plant) -> Vec<Difference> {
    let (before, after) = (items(old), items(new));
    let renamed = renamed(old, new);
    let mut out = Vec::new();
    let keys: BTreeSet<_> = before.keys().chain(after.keys()).collect();
    for key @ (kind, id) in keys {
        let (change, fields) = match (before.get(key), after.get(key)) {
            (Some(_), None) => (Change::Removed, Vec::new()),
            (None, _) => (Change::Added, Vec::new()),
            (Some(a), Some(b)) => {
                // a tag that turned from a measure into a state has other fields
                let old = |name: &&str| a.iter().find(|(n, _)| *n == *name).map_or("", |(_, v)| v);
                let fields: Vec<_> = b
                    .iter()
                    .filter(|(name, value)| old(name) != value)
                    .map(|(name, value)| (*name, old(name).to_string(), value.clone()))
                    .collect();
                if fields.is_empty() {
                    continue;
                }
                (Change::Changed, fields)
            }
        };
        let meaning = meaning(change, kind, id, &fields, &renamed);
        out.push(Difference {
            change,
            kind,
            id: id.clone(),
            fields,
            meaning,
        });
    }
    out.sort_by_key(|d| d.change);
    out
}

/// A tag that went and one that came with the same place in the same device are one thing.
fn renamed(old: &Plant, new: &Plant) -> BTreeMap<String, String> {
    let gone = |a: &Plant, b: &Plant, id: &Id| a.tag(id).is_some() && b.tag(id).is_none();
    let there: BTreeMap<String, &Id> = (new.sources.iter())
        .filter(|s| gone(new, old, &s.tag))
        .map(|s| (s.place(), &s.tag))
        .collect();
    let went = old.sources.iter().filter(|s| gone(old, new, &s.tag));
    went.filter_map(|s| Some((s.tag.to_string(), there.get(&s.place())?.to_string())))
        .collect()
}

fn meaning(
    change: Change,
    kind: &str,
    id: &str,
    fields: &[(&'static str, String, String)],
    renamed: &BTreeMap<String, String>,
) -> Option<String> {
    let changed = |name| fields.iter().any(|(n, ..)| *n == name);
    match (change, kind) {
        (Change::Removed, "tag") => Some(match renamed.get(id) {
            Some(now) => format!("{id} is called {now} now; the history stays under the old name"),
            None => format!("{id} is recorded no longer; its history ends"),
        }),
        (Change::Removed, "alarm") => Some(format!("{id} is watched no longer")),
        (Change::Changed, "tag") if changed("unit") => {
            Some(format!("{id} has recorded values in the old unit"))
        }
        (Change::Changed, "tag") if changed("values") => Some(format!(
            "{id} has recorded states by position; check that they still mean the same"
        )),
        (Change::Changed, "tag") if changed("counts") => {
            Some(format!("{id} counted in the other direction until now"))
        }
        (_, "time" | "shift" | "tariff") => {
            Some("reports on energy are divided in the new way, for earlier days too".to_string())
        }
        (Change::Removed, "report") => Some(format!(
            "{id} is not shown any more; what was counted for it stays"
        )),
        (Change::Changed, "report") if changed("holds") => {
            Some(format!("{id} is told in the new way, for earlier days too"))
        }
        (Change::Removed, "service") => Some(format!(
            "{id} is asked for no longer; what was written down for it stays"
        )),
        (Change::Changed, "service") if changed("due") => {
            Some(format!("{id} is due at another time"))
        }
        (Change::Changed, "source") => Some(format!("{id} is read in another way")),
        (Change::Changed, "alarm") if changed("priority") || changed("limit") => Some(format!(
            "{id} comes at another moment or with another weight"
        )),
        (Change::Added, "command") => Some(format!("{id} is a new command")),
        (Change::Changed, "command") => Some(format!("{id} is written to another place")),
        (Change::Removed, "condition") => {
            Some(format!("this holds back no command any more: {id}"))
        }
        (Change::Changed, "condition") if changed("limit") => {
            Some(format!("a command is held back at another limit: {id}"))
        }
        _ => None,
    }
}
