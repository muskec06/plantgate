// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Requirements (`.req`): what a plant must do, as scenarios with a name and as things that must
//! be there. `stationowl verify` checks them.

use super::ast::Name;
use super::lexer::{Line, lines};
use super::parser::{Cursor, Parsed};
use super::scenario::{self, Scenario, fit};
use super::{Diagnostic, Files, Span};
use crate::model::{Id, Limit, Op, Order, Plant, Priority};
use std::collections::HashSet;

#[derive(Clone, Debug, Default)]
pub struct Requirement {
    pub id: String,
    pub text: String,
    /// Where it comes from, in words.
    pub source: String,
    pub span: Span,
    /// Without a duration nothing has to be run.
    pub scenario: Scenario,
    pub present: Vec<Present>,
}

/// What must be there, without running anything.
#[derive(Clone, Debug)]
pub struct Present {
    pub span: Span,
    pub what: What,
}

#[derive(Clone, Debug)]
pub enum What {
    /// An alarm that is raised at this limit at the latest.
    Alarm {
        tag: Id,
        op: Op,
        limit: Limit,
        raw: f64,
        /// This one or a higher one.
        priority: Priority,
    },
    /// A command that is let through only while this holds, or something stricter.
    Condition {
        equipment: Id,
        order: Order,
        tag: Id,
        op: Op,
        limit: Limit,
        raw: f64,
    },
    /// A tag on the screen of a unit.
    Shown { screen: Id, tag: Id },
}

/// Reads all files; ids are unique over all of them.
pub fn parse(files: &Files, plant: &Plant) -> Result<Vec<Requirement>, Vec<Diagnostic>> {
    let mut diagnostics = Vec::new();
    let mut out: Vec<Requirement> = Vec::new();
    let mut ids = HashSet::new();
    for (file, (_, text)) in files.iter().enumerate() {
        for line in lines(file, text, &mut diagnostics) {
            if line.broken {
                continue;
            }
            match requirement(&line, plant, &mut diagnostics) {
                Err(diagnostic) => diagnostics.push(diagnostic),
                Ok(one) if !ids.insert(one.id.clone()) => {
                    let message = format!("requirement {} is there already", one.id);
                    diagnostics.push(Diagnostic::error(one.span, "P3001", message));
                }
                Ok(one) => out.push(one),
            }
        }
    }
    if diagnostics.is_empty() {
        Ok(out)
    } else {
        diagnostics.sort_by_key(|d| d.span);
        Err(diagnostics)
    }
}

fn requirement(line: &Line, plant: &Plant, all: &mut Vec<Diagnostic>) -> Parsed<Requirement> {
    let mut c = Cursor::new(line);
    let (word, span) = c.word("'requirement'")?;
    if word != "requirement" {
        let message = format!("unknown statement '{word}'");
        return Err(Diagnostic::error(span, "P0004", message)
            .hint("requirement HPU_01 \"Pressure is held when a pump fails\""));
    }
    let id = c.state_value("an id such as HPU_01")?;
    let mut out = Requirement {
        id: id.value,
        span: id.span,
        text: c.text("what is required, in quotes")?.value,
        ..Requirement::default()
    };
    if c.keyword("source").is_some() {
        out.source = c.text("where it comes from, in quotes")?.value;
    }
    c.finish()?;
    let before = all.len();
    let mut run = Vec::new();
    for child in &line.children {
        match child.tokens.first() {
            Some((super::lexer::Token::Word(word), span))
                if matches!(word.as_str(), "alarm" | "screen" | "condition") =>
            {
                match present(child, plant, *span) {
                    Ok(found) => out.present.extend(found),
                    Err(diagnostic) => all.push(diagnostic),
                }
            }
            _ => run.push(child),
        }
    }
    out.scenario = scenario::body(run, plant, all);
    let scenario = &out.scenario;
    // a line with a mistake has been told already
    if all.len() == before
        && out.present.is_empty()
        && scenario.expectations.is_empty()
        && scenario.raised.is_empty()
    {
        let message = format!("requirement {} checks nothing", out.id);
        return Err(Diagnostic::error(out.span, "P3002", message)
            .hint("indent lines with alarm, screen, condition, expect, reach or raise below it"));
    }
    Ok(out)
}

fn unknown<'a>(name: &Name, known: impl Iterator<Item = &'a Id>) -> Diagnostic {
    let message = format!("no '{}' in the plant", name.value);
    Diagnostic::error(name.span, "P2001", message).suggest(&name.value, known.map(Id::as_str))
}

fn present(line: &Line, plant: &Plant, span: Span) -> Parsed<Vec<Present>> {
    let mut c = Cursor::new(line);
    let (word, _) = c.word("alarm, screen or condition")?;
    let tag = |name: &Name| {
        let mut tags = plant.tags.iter();
        let found = tags.find(|t| t.id().as_str() == name.value);
        found.ok_or_else(|| unknown(name, plant.tags.iter().map(|t| t.id())))
    };
    let mut out = Vec::new();
    if word == "alarm" {
        let names = c.names("a measure or state")?;
        let op = c.comparison("alarm HPU/PT1 < 100 bar priority urgent")?;
        let limit = c.limit()?;
        let priority = match c.keyword("priority") {
            Some(_) => c.one_of("a priority", Priority::from_word, Priority::ALL)?,
            None => Priority::Low,
        };
        c.finish()?;
        for name in &names {
            let tag = tag(name)?;
            let (limit, raw) = fit(tag, &limit)?;
            let tag = tag.id().clone();
            let what = What::Alarm {
                tag,
                op,
                limit,
                raw,
                priority,
            };
            out.push(Present { span, what });
        }
        return Ok(out);
    }
    if word == "condition" {
        let names = c.names("an equipment")?;
        let order = c.one_of("a command", Order::from_word, Order::ALL)?;
        let example = "condition HPU/P1 start needs HPU/LT1 > 10 %";
        if c.keyword("needs").is_none() {
            return Err(c.expected("'needs'").hint(example));
        }
        let mut values = c.names("a measure or state")?;
        if values.len() > 1 {
            let message = "a condition looks at one value";
            return Err(
                Diagnostic::error(values[1].span, "P0012", message).hint("write a line for each")
            );
        }
        let value = values.remove(0);
        let op = c.comparison(example)?;
        let limit = c.limit()?;
        c.finish()?;
        let tag = tag(&value)?;
        let (limit, raw) = fit(tag, &limit)?;
        for name in &names {
            let mut all = plant.commands.iter();
            let same =
                |c: &&crate::model::Command| c.equipment.as_str() == name.value && c.order == order;
            let Some(command) = all.find(same) else {
                let message = format!("the plant has no command {} {order}", name.value);
                return Err(Diagnostic::error(name.span, "P2001", message)
                    .hint("stationowl commands <path> lists them"));
            };
            let what = What::Condition {
                equipment: command.equipment.clone(),
                order,
                tag: tag.id().clone(),
                op,
                limit: limit.clone(),
                raw,
            };
            out.push(Present { span, what });
        }
        return Ok(out);
    }
    let units = c.names("a unit")?;
    if c.keyword("shows").is_none() {
        return Err(c
            .expected("'shows'")
            .hint("screen HPU shows HPU/PT1, HPU/LT1"));
    }
    let names = c.names("a measure or state")?;
    c.finish()?;
    for unit in &units {
        let mut all = plant.units.iter().map(|u| &u.id);
        let Some(screen) = all.find(|id| id.as_str() == unit.value) else {
            return Err(unknown(unit, plant.units.iter().map(|u| &u.id)));
        };
        for name in &names {
            let (screen, tag) = (screen.clone(), tag(name)?.id().clone());
            out.push(Present {
                span,
                what: What::Shown { screen, tag },
            });
        }
    }
    Ok(out)
}

impl What {
    /// Whether a condition of the plant holds the command back whenever this one would.
    pub fn held(&self, plant: &Plant) -> bool {
        let What::Condition {
            equipment,
            order,
            tag,
            op,
            raw,
            ..
        } = self
        else {
            return false;
        };
        let Some(found) = plant.tag(tag) else {
            return false;
        };
        plant.conditions.iter().any(|c| {
            if (&c.equipment, c.order, &c.tag) != (equipment, *order, tag) {
                return false;
            }
            // whatever the condition lets through at its limit must be let through by this too
            let limit = match (&c.limit, found) {
                (Limit::Number(limit, _), _) => Some(*limit),
                (Limit::State(value), crate::model::Tag::State(s)) => {
                    s.values.iter().position(|v| v == value).map(|i| i as f64)
                }
                _ => None,
            };
            limit.is_some_and(|limit| match (op, c.op) {
                (Op::Gt, Op::Ge) => limit > *raw,
                (Op::Gt | Op::Ge, Op::Gt | Op::Ge) => limit >= *raw,
                (Op::Lt, Op::Le) => limit < *raw,
                (Op::Lt | Op::Le, Op::Lt | Op::Le) => limit <= *raw,
                (Op::Ne, Op::Eq) => limit != *raw,
                (mine, its) => *mine == its && limit == *raw,
            })
        })
    }

    /// Whether an alarm of the plant does it. (A screen is known to the layout only.)
    pub fn alarmed(&self, plant: &Plant) -> bool {
        let What::Alarm {
            tag,
            op,
            raw,
            priority,
            ..
        } = self
        else {
            return false;
        };
        let index = |state: &str| match plant.tag(tag) {
            Some(crate::model::Tag::State(s)) => s.values.iter().position(|v| v == state),
            _ => None,
        };
        plant.alarms.iter().any(|a| {
            let limit = match &a.limit {
                Limit::Number(limit, _) => Some(*limit),
                Limit::State(state) => index(state).map(|i| i as f64),
            };
            let early = limit.is_some_and(|limit| match (op, a.op) {
                (Op::Lt | Op::Le, Op::Lt | Op::Le) => limit >= *raw,
                (Op::Gt | Op::Ge, Op::Gt | Op::Ge) => limit <= *raw,
                (mine, its) => *mine == its && limit == *raw,
            });
            a.tag == *tag && a.priority >= *priority && early
        })
    }
}
