// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `.scenario` files (D-026): what happens to a plant in a run, and what must follow.

use super::ast::{self, At, Name};
use super::lexer::{Line, Token, lines};
use super::parser::{Cursor, Parsed};
use super::{Diagnostic, Files, Span};
use crate::model::{Id, Kind, Limit, Op, Plant, Tag, Unit, words};

words!(
    /// What can be done to an equipment.
    Action {
        Start = "start",
        Stop = "stop",
        Open = "open",
        Close = "close",
        Trip = "trip",
        Reset = "reset",
        Auto = "auto",
    }
);

impl Action {
    /// Whether this kind of equipment can do that.
    pub fn fits(self, kind: Kind) -> bool {
        let turns = matches!(
            kind,
            Kind::Pump | Kind::Motor | Kind::Generator | Kind::Inverter
        );
        let switches = matches!(kind, Kind::Valve | Kind::Breaker);
        match self {
            Action::Start | Action::Stop => turns,
            Action::Open | Action::Close => switches,
            Action::Trip | Action::Reset => turns || matches!(kind, Kind::Breaker | Kind::Filter),
            Action::Auto => turns || switches,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Scenario {
    pub label: String,
    /// Seconds.
    pub duration: f64,
    /// In time order; events at the same time in written order.
    pub events: Vec<Event>,
    pub expectations: Vec<Expectation>,
    pub raised: Vec<Raised>,
}

/// An alarm that must be raised in a window of time.
#[derive(Clone, Debug)]
pub struct Raised {
    pub from: f64,
    pub to: f64,
    /// The id of the alarm, `HPU/PT1/low`.
    pub alarm: Id,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub time: f64,
    pub change: Change,
}

#[derive(Clone, Debug)]
pub enum Change {
    Act(Id, Action),
    /// Holds a tag at a raw value; a state at the position of its value.
    Hold(Id, f64),
    Release(Id),
}

/// A condition on a tag in a window of time.
#[derive(Clone, Debug)]
pub struct Expectation {
    pub from: f64,
    pub to: f64,
    /// True: once in the window is enough (`reach`). False: all the time (`expect`).
    pub once: bool,
    pub tag: Id,
    pub op: Op,
    pub limit: Limit,
    /// The limit as a raw value.
    pub raw: f64,
    /// `==` and `!=` compare measures as they are shown: within half of the last digit.
    pub tolerance: f64,
    pub span: Span,
}

impl Expectation {
    pub fn holds(&self, value: f64) -> bool {
        match self.op {
            Op::Lt => value < self.raw,
            Op::Le => value <= self.raw,
            Op::Gt => value > self.raw,
            Op::Ge => value >= self.raw,
            Op::Eq => (value - self.raw).abs() <= self.tolerance,
            Op::Ne => (value - self.raw).abs() > self.tolerance,
        }
    }

    /// A warning for equipment that had never run when it was tripped at `time`.
    pub fn idle(span: Span, id: &Id, time: f64) -> Diagnostic {
        let message = format!("{id} had not run yet when it was tripped at {time} s");
        Diagnostic::warning(span, "P2006", message)
    }

    /// The message for an expectation that a run did not meet: `value` was read at `time`.
    pub fn unmet(&self, plant: &Plant, time: f64, value: f64) -> Diagnostic {
        let shown = plant
            .tag(&self.tag)
            .map_or(value.to_string(), |t| t.show(value));
        let condition = format!("{} {} {}", self.tag, self.op, self.limit);
        let message = if self.once {
            format!(
                "{condition} never happened from {} s to {time} s; it ended at {shown}",
                self.from
            )
        } else {
            format!("expected {condition} at {time} s, it was {shown}")
        };
        Diagnostic::error(self.span, "P2005", message)
    }
}

/// Reads the first file as a scenario for a plant.
pub fn parse(files: &Files, plant: &Plant) -> Result<Scenario, Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    let text = files.iter().next().map_or("", |(_, text)| text);
    let lines = lines(0, text, &mut diagnostics);
    let scenario = body(&lines, plant, &mut diagnostics);
    // only 'verify' watches the alarms; here it would be passed over in silence
    if let Some(raised) = scenario.raised.first() {
        let message = "'raise' stands in a requirement, not in a scenario of its own";
        let hint = "write it into a .req file and run 'stationowl verify'";
        diagnostics.push(Diagnostic::error(raised.span, "P0010", message).hint(hint));
    }
    if diagnostics.is_empty() {
        Ok(scenario)
    } else {
        diagnostics.sort_by_key(|d| d.span);
        Err(diagnostics)
    }
}

/// The lines of a scenario, wherever they stand.
pub(super) fn body<'a>(
    lines: impl IntoIterator<Item = &'a Line>,
    plant: &Plant,
    diagnostics: &mut Vec<Diagnostic>,
) -> Scenario {
    let mut scenario = Scenario::default();
    let mut end: Option<At<f64>> = None;
    // the last time on each line, checked when the end is known
    let mut times: Vec<At<f64>> = Vec::new();
    for line in lines {
        if line.broken {
            continue;
        }
        let mut reader = Reader {
            plant,
            scenario: &mut scenario,
            end: &mut end,
            times: &mut times,
        };
        if let Err(diagnostic) = reader.line(line) {
            diagnostics.push(diagnostic);
        }
    }
    let last = times.iter().map(|t| t.value).fold(0.0, f64::max);
    scenario.duration = end.as_ref().map_or(last, |e| e.value);
    for time in times.iter().filter(|t| t.value > scenario.duration) {
        let message = format!(
            "{} s is after the end at {} s",
            time.value, scenario.duration
        );
        diagnostics.push(Diagnostic::error(time.span, "P2004", message));
    }
    scenario.events.sort_by(|a, b| a.time.total_cmp(&b.time));
    scenario
}

struct Reader<'a> {
    plant: &'a Plant,
    scenario: &'a mut Scenario,
    end: &'a mut Option<At<f64>>,
    times: &'a mut Vec<At<f64>>,
}

impl Reader<'_> {
    fn line(&mut self, line: &Line) -> Parsed<()> {
        if let Some(child) = line.children.first() {
            let span = child.tokens.first().map_or(child.end, |(_, s)| *s);
            let message = "a scenario has no indented lines";
            return Err(Diagnostic::error(span, "P0016", message));
        }
        let mut c = Cursor::new(line);
        let (word, span) = c.word("a statement")?;
        match word {
            "scenario" => {
                self.scenario.label = c.text("the scenario's name in quotes")?.value;
                c.finish()
            }
            "run" => {
                let time = time(&mut c)?;
                c.finish()?;
                c.once(self.end, "run", span, |_| Ok(time))
            }
            "at" => {
                let at = time(&mut c)?;
                self.happen(&mut c, at.value, at.value)?;
                self.times.push(at);
                Ok(())
            }
            "from" => {
                let from = time(&mut c)?;
                if c.keyword("to").is_none() {
                    let hint = "from 30 s to 90 s expect HPU/PT1 > 120 bar";
                    return Err(c.expected("'to'").hint(hint));
                }
                let to = time(&mut c)?;
                if from.value >= to.value {
                    let message = format!("{} s is not before {} s", from.value, to.value);
                    return Err(Diagnostic::error(from.span, "P2004", message));
                }
                self.happen(&mut c, from.value, to.value)?;
                self.times.push(to);
                Ok(())
            }
            _ => {
                let message = format!("unknown statement '{word}'");
                let known = ["scenario", "run", "at", "from"];
                Err(Diagnostic::error(span, "P0004", message)
                    .hint("a line starts with scenario, run, at or from")
                    .suggest(word, known))
            }
        }
    }

    /// What stands after the time.
    fn happen(&mut self, c: &mut Cursor, from: f64, to: f64) -> Parsed<()> {
        let window = from != to;
        let (word, span) = c.word("what happens")?;
        let mut changes = Vec::new();
        match word {
            "expect" | "reach" => {
                if word == "reach" && !window {
                    let message = "'reach' needs a window of time";
                    return Err(Diagnostic::error(span, "P0009", message)
                        .hint("from 30 s to 90 s reach HPU/RUN2 == running"));
                }
                let names = c.names("a measure or state")?;
                let op = c.comparison("at 60 s expect HPU/PT1 > 120 bar")?;
                let limit = c.limit()?;
                c.finish()?;
                for name in &names {
                    let tag = self.tag(name)?;
                    let (limit, raw) = fit(tag, &limit)?;
                    if matches!(limit, Limit::State(_)) && !matches!(op, Op::Eq | Op::Ne) {
                        let message = format!("{} is a state; compare with == or !=", tag.id());
                        return Err(Diagnostic::error(name.span, "P2003", message));
                    }
                    self.scenario.expectations.push(Expectation {
                        from,
                        to,
                        once: word == "reach",
                        tag: tag.id().clone(),
                        op,
                        limit,
                        raw,
                        tolerance: match tag {
                            Tag::Measure(m) => 0.5 * 0.1f64.powi(m.digits() as i32),
                            Tag::State(_) => 0.0,
                        },
                        span: name.span,
                    });
                }
                return Ok(());
            }
            "raise" => {
                if !window {
                    return Err(
                        Diagnostic::error(span, "P0009", "'raise' needs a window of time")
                            .hint("from 30 s to 33 s raise HPU/PT1/low"),
                    );
                }
                let names = c.names("an alarm")?;
                c.finish()?;
                for name in names {
                    let mut alarms = self.plant.alarms.iter();
                    let Some(alarm) = alarms.find(|a| a.id.as_str() == name.value) else {
                        let known = self.plant.alarms.iter().map(|a| &a.id);
                        return Err(Reader::unknown(&name, known));
                    };
                    self.scenario.raised.push(Raised {
                        from,
                        to,
                        alarm: alarm.id.clone(),
                        span: name.span,
                    });
                }
                return Ok(());
            }
            "set" => {
                let names = c.names("a measure or state")?;
                let limit = c.limit()?;
                for name in &names {
                    let tag = self.tag(name)?;
                    changes.push(Change::Hold(tag.id().clone(), fit(tag, &limit)?.1));
                }
            }
            "release" => {
                for name in &c.names("a measure or state")? {
                    changes.push(Change::Release(self.tag(name)?.id().clone()));
                }
            }
            _ => {
                let Some(action) = Action::from_word(word) else {
                    let actions = Action::ALL.iter().map(|a| a.word());
                    let known = ["set", "release", "expect", "reach", "raise"]
                        .into_iter()
                        .chain(actions);
                    let message = format!("unknown event '{word}'");
                    return Err(Diagnostic::error(span, "P0010", message).suggest(word, known));
                };
                for name in &c.names("an equipment")? {
                    changes.push(Change::Act(self.equipment(name, action)?, action));
                }
            }
        }
        c.finish()?;
        if window {
            let message = format!("'{word}' happens at one time, not in a window");
            return Err(Diagnostic::error(span, "P0009", message).hint("at 30 s …"));
        }
        let events = changes
            .into_iter()
            .map(|change| Event { time: from, change });
        self.scenario.events.extend(events);
        Ok(())
    }

    fn unknown<'b>(name: &Name, known: impl Iterator<Item = &'b Id> + Clone) -> Diagnostic {
        let message = format!("no '{}' in the plant", name.value);
        let ending = format!("/{}", name.value);
        let diagnostic = Diagnostic::error(name.span, "P2001", message);
        match known.clone().find(|id| id.as_str().ends_with(&ending)) {
            Some(id) => diagnostic.hint(format!("did you mean '{id}'?")),
            None => diagnostic.suggest(&name.value, known.map(Id::as_str)),
        }
    }

    fn equipment(&self, name: &Name, action: Action) -> Parsed<Id> {
        let mut all = self.plant.equipment.iter();
        if let Some(e) = all.find(|e| e.id.as_str() == name.value) {
            if action.fits(e.kind) {
                return Ok(e.id.clone());
            }
            let message = format!("cannot {action} {}: it is a {}", e.id, e.kind);
            return Err(Diagnostic::error(name.span, "P2002", message));
        }
        if self
            .plant
            .tags
            .iter()
            .any(|t| t.id().as_str() == name.value)
        {
            let message = format!("cannot {action} {}: it is not an equipment", name.value);
            return Err(Diagnostic::error(name.span, "P2002", message));
        }
        Err(Reader::unknown(
            name,
            self.plant.equipment.iter().map(|e| &e.id),
        ))
    }

    fn tag(&self, name: &Name) -> Parsed<&Tag> {
        let mut all = self.plant.tags.iter();
        if let Some(tag) = all.find(|t| t.id().as_str() == name.value) {
            return Ok(tag);
        }
        if self
            .plant
            .equipment
            .iter()
            .any(|e| e.id.as_str() == name.value)
        {
            let message = format!("{} is an equipment and has no value", name.value);
            return Err(Diagnostic::error(name.span, "P2002", message));
        }
        Err(Reader::unknown(name, self.plant.tags.iter().map(Tag::id)))
    }
}

/// `30 s`
fn time(c: &mut Cursor) -> Parsed<At<f64>> {
    let amount = c.amount("a time in seconds")?;
    match &amount.unit {
        Some(unit) if unit.value == Unit::Second && amount.number >= 0.0 => Ok(At {
            value: amount.number,
            span: amount.span,
        }),
        Some(unit) if unit.value == Unit::Second => {
            let message = "a time cannot be negative";
            Err(Diagnostic::error(amount.span, "P0014", message))
        }
        _ => {
            c.at -= usize::from(amount.unit.is_some());
            Err(c.expected("'s' after the time").hint("at 30 s"))
        }
    }
}

/// A written value as a limit of the tag, and as a raw number.
pub(super) fn fit(tag: &Tag, value: &ast::Limit) -> Parsed<(Limit, f64)> {
    let (span, message) = match (tag, value) {
        (Tag::Measure(m), ast::Limit::Number(amount)) => match &amount.unit {
            Some(unit) if unit.value != m.unit => (
                unit.span,
                format!("{} is in {}, not {}", m.id, m.unit, unit.value),
            ),
            _ => return Ok((Limit::Number(amount.number, m.unit), amount.number)),
        },
        (Tag::State(s), ast::Limit::State(name)) => {
            match s.values.iter().position(|v| *v == name.value) {
                Some(at) => return Ok((Limit::State(name.value.clone()), at as f64)),
                None => {
                    let known = s.values.join(", ");
                    (name.span, format!("{} is one of: {known}", s.id))
                }
            }
        }
        (Tag::Measure(m), ast::Limit::State(name)) => {
            (name.span, format!("{} is a number in {}", m.id, m.unit))
        }
        (Tag::State(s), ast::Limit::Number(amount)) => (
            amount.span,
            format!("{} is one of: {}", s.id, s.values.join(", ")),
        ),
    };
    Err(Diagnostic::error(span, "P2003", message))
}

impl Cursor<'_> {
    pub fn comparison(&mut self, example: &str) -> Parsed<Op> {
        if let Some((Token::Op(op), _)) = self.peek()
            && let Some(op) = Op::from_word(op)
        {
            self.at += 1;
            return Ok(op);
        }
        Err(self.expected("a comparison").hint(example))
    }
}
