// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Requirements (`.req`): what a plant must do, as scenarios with a name and as things that must
//! be there. `plantgate verify` checks them.

use super::ast::Name;
use super::lexer::{Line, lines};
use super::parser::{Cursor, Parsed};
use super::scenario::{self, Scenario, fit};
use super::{Diagnostic, Files, Span};
use crate::model::{Id, Limit, Op, Plant, Priority};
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
                if word == "alarm" || word == "screen" =>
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
            .hint("indent lines with alarm, screen, expect, reach or raise below it"));
    }
    Ok(out)
}

fn unknown<'a>(name: &Name, known: impl Iterator<Item = &'a Id>) -> Diagnostic {
    let message = format!("no '{}' in the plant", name.value);
    Diagnostic::error(name.span, "P2001", message).suggest(&name.value, known.map(Id::as_str))
}

fn present(line: &Line, plant: &Plant, span: Span) -> Parsed<Vec<Present>> {
    let mut c = Cursor::new(line);
    let (word, _) = c.word("alarm or screen")?;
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
