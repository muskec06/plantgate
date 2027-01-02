// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What is allowed but unwise. The thresholds are our own; they follow common practice for
//! process screens and alarms and claim no conformance to a standard (D-010).

use super::diagnostic::nearest;
use super::{Diagnostic, Origins, Span, merge};
use crate::model::{
    Equipment, Id, Kind, Limit, Medium, Order, Plant, Priority, Quantity, Tag, Unit, Value,
};
use std::collections::{HashMap, HashSet};

/// More values than this on one screen are no longer taken in at a glance.
const CROWDED: usize = 40;
/// Below this many alarms, shares say nothing.
const ENOUGH: usize = 10;

/// Numbers that say something about the equipment and are meant for the reader.
const INFORMATION: [&str; 2] = ["stroke", "rated"];

/// The properties that change how a kind behaves in the simulator (docs/LANGUAGE.md, Simulation).
fn simulated(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Tank => &["volume", "level", "temperature", "pressure"],
        Kind::Accumulator => &["volume", "precharge"],
        Kind::Pump => &[
            "flow",
            "pressure",
            "control",
            "start",
            "stop",
            "mode",
            "rated",
            "voltage",
            "power-factor",
        ],
        Kind::Valve => &["flow", "drop", "control", "start", "stop", "normally"],
        Kind::Cooler => &["flow", "drop", "cooling"],
        Kind::Filter | Kind::HeatExchanger | Kind::Meter => &["flow", "drop", "rated", "voltage"],
        Kind::Motor | Kind::Generator | Kind::Inverter | Kind::Drive | Kind::Generic => {
            &["rated", "voltage", "power-factor"]
        }
        Kind::Transformer => &["rated", "voltage", "secondary"],
        Kind::Breaker | Kind::Disconnector => &["voltage", "normally"],
        Kind::Cylinder | Kind::EarthingSwitch => &[],
    }
}

/// What a finding is about; nothing for the plant as a whole.
type Finding = (Option<Id>, Diagnostic);

struct Review<'a> {
    plant: &'a Plant,
    origins: &'a Origins,
    found: Vec<Finding>,
}

/// The findings, without those that the plant allows. `screens` tells the values on each screen
/// by the id of its unit, and `photos` what is wrong with the photo of an equipment; core knows no
/// layout and opens no pictures.
pub fn review(
    plant: &Plant,
    origins: &Origins,
    screens: &[(String, usize)],
    photos: &[(Id, String)],
) -> Vec<Diagnostic> {
    let mut review = Review {
        plant,
        origins,
        found: Vec::new(),
    };
    review.screens(screens);
    review.labels();
    review.measures();
    review.power();
    review.properties();
    review.photos(photos);
    review.texts();
    review.alarms();
    review.priorities();
    review.conditions();
    let mut used = vec![false; plant.allowed.len()];
    let mut out = Vec::new();
    for (about, diagnostic) in review.found {
        let mut allowed = false;
        for (allowance, used) in plant.allowed.iter().zip(&mut used) {
            let inside = match (&allowance.at, &about) {
                (None, _) => true,
                (Some(_), None) => false,
                (Some(at), Some(about)) => about
                    .as_str()
                    .strip_prefix(at.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/')),
            };
            if allowance.rule == diagnostic.code && inside {
                allowed = true;
                *used = true;
            }
        }
        if !allowed {
            out.push(diagnostic);
        }
    }
    for ((allowance, used), span) in plant.allowed.iter().zip(used).zip(&origins.allowed) {
        if !used {
            let message = format!("nothing here needs 'allow {}'", allowance.rule);
            out.push(Diagnostic::warning(*span, "R1009", message).hint("delete the line"));
        }
    }
    out.sort_by_key(|d| (d.span, d.code));
    merge(out)
}

fn kilowatts(unit: Unit) -> Option<f64> {
    match unit {
        Unit::Kilowatt => Some(1.0),
        Unit::Megawatt => Some(1000.0),
        _ => None,
    }
}

/// In kW, for what makes or takes electrical power. A meter's or breaker's is only what it bears.
fn rated(equipment: &Equipment) -> Option<f64> {
    let kinds = [Kind::Inverter, Kind::Generator, Kind::Motor, Kind::Pump];
    let (_, value) = equipment
        .properties
        .iter()
        .find(|(key, _)| key == "rated")?;
    match value {
        Value::Number(number, Some(unit)) if kinds.contains(&equipment.kind) => {
            Some(number * kilowatts(*unit)?)
        }
        _ => None,
    }
}

impl Review<'_> {
    fn add(&mut self, about: &Id, code: &'static str, message: String, hint: &str) {
        let span = self.origins.ids.get(about).copied().unwrap_or_default();
        self.at(Some(about), span, code, message, hint);
    }

    fn at(&mut self, about: Option<&Id>, span: Span, code: &'static str, text: String, hint: &str) {
        let diagnostic = Diagnostic::warning(span, code, text).hint(hint);
        self.found.push((about.cloned(), diagnostic));
    }

    fn screens(&mut self, screens: &[(String, usize)]) {
        for (id, values) in screens.iter().filter(|(_, values)| *values > CROWDED) {
            if let Ok(id) = Id::parse(id) {
                let message = format!("the screen of {id} shows {values} values");
                let hint = "divide the unit, or give a unit inside it 'screen own'";
                self.add(&id, "R1001", message, hint);
            }
        }
    }

    fn labels(&mut self) {
        for equipment in self.plant.equipment.iter().filter(|e| e.label.is_empty()) {
            let id = &equipment.id;
            let message = format!("{id} has no label");
            self.add(
                id,
                "R1002",
                message,
                "say what it is: pump P1 \"Main pump\"",
            );
        }
    }

    /// Words are kept whatever they are; but a number that the simulator passes over looks as if
    /// it did something.
    fn properties(&mut self) {
        for equipment in &self.plant.equipment {
            let (id, known) = (&equipment.id, simulated(equipment.kind));
            for (key, value) in &equipment.properties {
                let similar = nearest(key, known.iter().copied());
                let number = matches!(value, Value::Number(..)) && !INFORMATION.contains(&&**key);
                if known.contains(&&**key) || (similar.is_none() && !number) {
                    continue;
                }
                let message = format!("the simulator does not use '{key}' of {id}");
                let hint = match (similar, known) {
                    (Some(word), _) => format!("did you mean '{word}'?"),
                    (None, []) => "allow R1011 on it \"for information\", if it is".to_string(),
                    (None, _) => format!("this kind knows {}", known.join(", ")),
                };
                self.add(id, "R1011", message, &hint);
            }
        }
    }

    fn photos(&mut self, photos: &[(Id, String)]) {
        for (id, fault) in photos {
            let photo = self.plant.equipment(id).and_then(Equipment::photo);
            let message = format!("the photo '{}' of {id} {fault}", photo.unwrap_or_default());
            let hint = "a PNG, JPEG or WebP of up to 2 MB in the folder 'photos' beside the plant";
            self.add(id, "R1014", message, hint);
        }
    }

    fn measures(&mut self) {
        let watched = [Quantity::Pressure, Quantity::Temperature, Quantity::Level];
        for tag in &self.plant.tags {
            let Tag::Measure(measure) = tag else { continue };
            let id = &measure.id;
            if measure.range.is_none() {
                let hint = "range 0..200 bar gives the bar, the trend and the checks their scale";
                self.add(id, "R1003", format!("{id} has no range"), hint);
            }
            let alarmed = self.plant.alarms.iter().any(|a| a.tag == *id);
            if watched.contains(&measure.quantity) && !alarmed {
                let message = format!("no alarm watches {id}");
                let hint = "add an alarm, or say why not: allow R1004 on it \"only for diagnosis\"";
                self.add(id, "R1004", message, hint);
            }
        }
    }

    /// The range of a power has to reach what can flow there.
    fn power(&mut self) {
        for tag in &self.plant.tags {
            let Tag::Measure(measure) = tag else { continue };
            let (Quantity::Power, Some((low, high))) = (measure.quantity, measure.range) else {
                continue;
            };
            // power that flows the other way is written with a minus
            let reach = high.max(-low) * kilowatts(measure.unit).unwrap_or(1.0);
            let own = self.plant.equipment(&measure.owner).and_then(rated);
            let (most, how) = match own {
                Some(own) => (own, format!("{} is rated", measure.owner)),
                None => match self.fed(&measure.owner) {
                    Some((sum, 1)) => (sum, "the source before it gives".to_string()),
                    Some((sum, count)) => {
                        (sum, format!("the {count} sources before it together give"))
                    }
                    None => continue,
                },
            };
            if most <= reach * (1.0 + 1e-9) {
                continue;
            }
            let unit = measure.unit;
            let most = most / kilowatts(unit).unwrap_or(1.0);
            let (id, end) = (&measure.id, high.max(-low));
            let message = format!("{id} ends at {end} {unit}, but {how} {most} {unit}");
            let hint =
                "a value stops at the end of its range; write a wider one if the device sends it";
            self.add(id, "R1013", message, hint);
        }
    }

    /// The rated power of all sources whose only way out leads through here, in kW, and how many
    /// they are. Where there is another way, nobody can tell how much comes along.
    fn fed(&self, at: &Id) -> Option<(f64, usize)> {
        let power = |medium: Option<Medium>| medium.is_none_or(|m| m == Medium::Power);
        let lines = self.plant.connections.iter();
        let lines: Vec<_> = lines.filter(|c| c.directed && power(c.medium)).collect();
        let mut before: HashSet<&Id> = HashSet::from([at]);
        let mut open = vec![at];
        while let Some(id) = open.pop() {
            for line in lines.iter().filter(|c| c.to == *id) {
                if before.insert(&line.from) {
                    open.push(&line.from);
                }
            }
        }
        let past = |id: &Id| id != at && before.contains(id);
        if (lines.iter()).any(|c| past(&c.from) && !before.contains(&c.to)) {
            return None;
        }
        let sources: Vec<f64> = (self.plant.equipment.iter())
            .filter(|e| past(&e.id) && matches!(e.kind, Kind::Inverter | Kind::Generator))
            .filter_map(rated)
            .collect();
        (!sources.is_empty()).then(|| (sources.iter().sum(), sources.len()))
    }

    fn conditions(&mut self) {
        for condition in &self.plant.conditions {
            let id = &condition.equipment;
            let kind = self.plant.equipment(id).map(|e| e.kind);
            let off = condition.order == Order::Stop
                || (condition.order, kind) == (Order::Open, Some(Kind::Breaker));
            if off {
                let message = format!("{id} {} can be held back", condition.order);
                let hint = "somebody who wants it off cannot switch it off; mean only the way on?";
                self.add(id, "R1012", message, hint);
            }
        }
    }

    /// One finding for each language.
    fn texts(&mut self) {
        let plant = self.plant;
        let units = plant.units.iter().map(|u| (&u.id, u.label.as_str()));
        let equipment = plant.equipment.iter().map(|e| (&e.id, e.label.as_str()));
        let tags = plant.tags.iter().map(|t| (t.id(), t.label()));
        let alarms = plant.alarms.iter().map(|a| (&a.id, a.text.as_str()));
        let conditions = plant.conditions.iter();
        let conditions = conditions.map(|c| (&c.equipment, c.text.as_str()));
        let all: Vec<_> = (units.chain(equipment).chain(tags).chain(alarms))
            .chain(conditions)
            .collect();
        // a ready template may bring a language that this plant does not want
        let templates = plant.units.iter().filter(|u| u.template.is_some());
        let templates: Vec<&Id> = templates.map(|u| &u.id).collect();
        let (from_template, mut own): (Vec<_>, Vec<_>) = (all.iter())
            .map(|(id, text)| (*id, *text))
            .partition(|(id, _)| templates.iter().any(|t| id == t || id.is_inside(t)));
        own.retain(|(_, text)| from_template.iter().all(|(_, other)| other != text));
        for language in plant.texts.keys() {
            let meant = |text: &str| !text.is_empty() && plant.is_translated(language, text);
            if !meant(&plant.label) && !own.iter().any(|(_, text)| meant(text)) {
                continue;
            }
            let open = |text: &str| !text.is_empty() && !plant.is_translated(language, text);
            let missing = plant.labels().into_iter().filter(|t| open(t)).count();
            if missing == 0 {
                continue;
            }
            let first = all.iter().find(|(_, text)| open(text));
            let span = first.and_then(|(id, _)| self.origins.ids.get(*id).copied());
            let message = format!("{missing} texts are not in '{language}'");
            let hint = format!("add {language} \"…\" after the text");
            self.at(None, span.unwrap_or_default(), "R1005", message, &hint);
        }
    }

    fn alarms(&mut self) {
        let plant = self.plant;
        let ranges = plant.tags.iter().filter_map(|t| match t {
            Tag::Measure(m) => Some((&m.id, m.range?)),
            Tag::State(_) => None,
        });
        let ranges: HashMap<_, _> = ranges.collect();
        let mut texts: HashMap<&str, (&Id, Span)> = HashMap::new();
        for alarm in &plant.alarms {
            let id = &alarm.id;
            let span = self.origins.ids.get(id).copied().unwrap_or_default();
            if let Limit::Number(limit, unit) = &alarm.limit {
                if alarm.delay.is_none() && alarm.deadband.is_none() {
                    let message = format!("{id} has neither a delay nor a deadband");
                    let hint = "a value that trembles at the limit raises it again and again";
                    self.add(id, "R1006", message, hint);
                }
                if let Some((low, high)) = ranges.get(&alarm.tag)
                    && (limit == low || limit == high)
                {
                    let message = format!("{id} waits for {limit} {unit}, the end of the range");
                    let hint = "a value stops at the end of its range; move the limit inside";
                    self.add(id, "R1007", message, hint);
                }
            }
            // one line for several things says the same of all of them, which is meant
            let (first, there) = *texts.entry(&alarm.text).or_insert((id, span));
            if (there.file, there.line) != (span.file, span.line) {
                let message = format!("{id} and {first} have the same text");
                self.add(id, "R1008", message, "the text alone must say what to do");
            }
        }
    }

    fn priorities(&mut self) {
        let alarms = &self.plant.alarms;
        let count = |p| alarms.iter().filter(|a| a.priority == p).count();
        let (urgent, high) = (count(Priority::Urgent), count(Priority::High));
        if alarms.len() < ENOUGH
            || (urgent * 5 <= alarms.len() && (urgent + high) * 3 <= alarms.len() * 2)
        {
            return;
        }
        let first = alarms.iter().find(|a| a.priority >= Priority::High);
        let span = first.and_then(|a| self.origins.ids.get(&a.id).copied());
        let message = format!(
            "of {} alarms {urgent} are urgent and {high} high",
            alarms.len()
        );
        let hint = "where everything is important, nothing is: at most a fifth urgent, two thirds \
                    urgent or high";
        self.at(None, span.unwrap_or_default(), "R1010", message, hint);
    }
}
