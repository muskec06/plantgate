// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Lines → statements. Each line is one statement and reports at most one mistake, so one run
//! shows the mistakes of the whole plant.

use super::ast::*;
use super::lexer::{Line, Token, lines};
use super::resolve::registers;
use super::{Diagnostic, Files, Span};
use crate::model::calendar::{Clock, Hours, QUARTER, Weekday, clock_text};
use crate::model::report::Each;
use crate::model::service::Interval;
use crate::model::{
    Hints, Kind, Medium, Order, Place, Priority, Quantity, ScreenHint, SourceKind, Topic, Unit,
    Value, ValueType, WordOrder,
};
use crate::model::{is_name, is_photo};

pub(super) type Parsed<T> = Result<T, Diagnostic>;

/// Statement words besides the equipment kinds.
const STATEMENTS: &[&str] = &[
    "plant",
    "unit",
    "node",
    "connect",
    "measure",
    "state",
    "alarm",
    "source",
    "template",
    "use",
    "set",
    "allow",
    "command",
    "condition",
    "time",
    "shift",
    "tariff",
    "report",
    "service",
];
/// Words that open a clause and therefore cannot be a name or a value.
const CLAUSES: &[&str] = &["from", "to", "on", "medium"];
const AREAS: &[&str] = &["input", "holding", "coil", "discrete"];
const WRITABLE: &[&str] = &["coil", "holding"];
/// Most names one range may stand for.
const MAX_RANGE: u32 = 10_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Top,
    /// Also below `use`: what stands there belongs to the instances.
    Unit,
}

pub fn parse(files: &Files) -> (Vec<Statement>, Vec<Diagnostic>) {
    let mut diagnostics = Vec::new();
    let mut statements = Vec::new();
    for (file, (_, text)) in files.iter().enumerate() {
        let lines = lines(file, text, &mut diagnostics);
        statements.extend(block(&lines, Level::Top, &mut diagnostics));
    }
    (statements, diagnostics)
}

fn block(lines: &[Line], place: Level, diagnostics: &mut Vec<Diagnostic>) -> Vec<Statement> {
    let mut out = Vec::new();
    for line in lines {
        let mut cursor = Cursor::new(line);
        let result = if line.broken {
            None
        } else {
            Some(statement(&mut cursor, place, diagnostics))
        };
        match result {
            Some(Ok(statement)) => {
                out.push(statement);
                out.extend(cursor.texts.into_iter().map(Statement::Text));
            }
            failed => {
                if let Some(Err(diagnostic)) = failed {
                    diagnostics.push(diagnostic);
                }
                // the lines inside a unit whose first line is wrong are still checked
                let word = line.tokens.first().and_then(|(t, _)| match t {
                    Token::Word(w) => super::nearest(w, STATEMENTS.iter().copied()),
                    _ => None,
                });
                if matches!(word, Some("unit" | "template" | "use")) {
                    block(&line.children, Level::Unit, diagnostics);
                }
            }
        }
    }
    out
}

fn statement(c: &mut Cursor, place: Level, diagnostics: &mut Vec<Diagnostic>) -> Parsed<Statement> {
    let (word, span) = c.word("a statement")?;
    let has_body = matches!(word, "unit" | "template" | "use" | "source" | "command");
    let statement = match word {
        "plant" => {
            let label = c.text("the plant's name in quotes")?;
            c.translations(&label.value);
            Statement::Plant { label }
        }
        "unit" => Statement::Unit(unit_line(c, "a unit name")?),
        "template" => Statement::Template(unit_line(c, "a template name")?),
        "use" => Statement::Use(use_line(c)?),
        "set" => Statement::Set(set(c)?),
        "node" => {
            let names = c.new_names("a node name")?;
            let mut label = String::new();
            let mut hints = Hints::default();
            while c.label(&mut label)? || hint(c, &mut hints)? {}
            Statement::Node {
                names,
                label,
                hints,
            }
        }
        "allow" => {
            let (rule, span) = c.word("a rule such as R1004")?;
            let rule = At {
                value: rule.to_string(),
                span,
            };
            let on = match c.keyword("on") {
                Some(_) => c.names("a name")?,
                None => Vec::new(),
            };
            let reason = c.text("the reason in quotes")?.value;
            Statement::Allow { rule, on, reason }
        }
        "connect" => connect(c)?,
        "measure" => Statement::Measure(measure(c)?),
        "state" => Statement::State(state(c)?),
        "alarm" => Statement::Alarm(alarm(c)?),
        "source" => Statement::Source(source_line(c)?),
        "command" => Statement::Command(command_line(c)?),
        "condition" => Statement::Condition(condition(c)?),
        "time" => Statement::Time(clock_line(c)?),
        "shift" | "tariff" => Statement::Period(period(c, word == "tariff")?),
        "report" => Statement::Report(report(c)?),
        "service" => Statement::Service(service(c)?),
        _ => match Kind::from_word(word) {
            Some(kind) => Statement::Equipment(equipment(c, kind)?),
            None => {
                let known = (STATEMENTS.iter().copied()).chain(Kind::ALL.iter().map(|k| k.word()));
                let message = format!("unknown statement '{word}'");
                return Err(Diagnostic::error(span, "P0004", message).suggest(word, known));
            }
        },
    };
    c.finish()?;
    let top_only = matches!(
        word,
        "plant" | "template" | "time" | "shift" | "tariff" | "report"
    );
    let anywhere = matches!(
        word,
        "unit"
            | "use"
            | "set"
            | "connect"
            | "alarm"
            | "service"
            | "source"
            | "allow"
            | "command"
            | "condition"
    );
    let misplaced = match place {
        Level::Top if !top_only && !anywhere => Some((
            format!("'{word}' must be inside a unit"),
            "indent it below a unit",
        )),
        Level::Unit if top_only => Some((
            format!("'{word}' cannot be inside a unit"),
            "do not indent it",
        )),
        _ => None,
    };
    if let Some((message, hint)) = misplaced {
        return Err(Diagnostic::error(span, "P0006", message).hint(hint));
    }
    if let Some(child) = c.line.children.first()
        && !has_body
    {
        let span = child.tokens.first().map_or(child.end, |(_, s)| *s);
        let message = format!("'{word}' has no lines of its own");
        return Err(Diagnostic::error(span, "P0016", message)
            .hint("start this line in the same column as the line above"));
    }
    Ok(match statement {
        Statement::Unit(mut unit) => {
            unit.body = block(&c.line.children, Level::Unit, diagnostics);
            Statement::Unit(unit)
        }
        Statement::Template(mut template) => {
            template.body = block(&c.line.children, Level::Unit, diagnostics);
            Statement::Template(template)
        }
        Statement::Use(mut instance) => {
            instance.body = block(&c.line.children, Level::Unit, diagnostics);
            Statement::Use(instance)
        }
        Statement::Source(mut source) => {
            for line in c.line.children.iter().filter(|l| !l.broken) {
                let mut c = Cursor::new(line);
                match source_row(&mut c, source.kind).and_then(|row| c.finish().map(|()| row)) {
                    Ok(row) => source.rows.push(row),
                    Err(diagnostic) => diagnostics.push(diagnostic),
                }
            }
            Statement::Source(source)
        }
        Statement::Command(mut commands) => {
            for line in c.line.children.iter().filter(|l| !l.broken) {
                let mut c = Cursor::new(line);
                match command_row(&mut c).and_then(|row| c.finish().map(|()| row)) {
                    Ok(row) => commands.rows.push(row),
                    Err(diagnostic) => diagnostics.push(diagnostic),
                }
            }
            Statement::Command(commands)
        }
        other => other,
    })
}

/// `utc +01:00 summer eu`
fn clock_line(c: &mut Cursor) -> Parsed<At<Clock>> {
    let example = "time utc +03:00, or time utc +01:00 summer eu";
    let span = c.span();
    if c.keyword("utc").is_none() {
        return Err(c.expected("'utc'").hint(example));
    }
    let Some((Token::Offset(offset), at)) = c.peek() else {
        return Err(c.expected("the time from UTC").hint(example));
    };
    c.at += 1;
    let fits = (-12 * 60..=14 * 60).contains(offset) && offset % QUARTER as i32 == 0;
    if !fits {
        let message = "no place has this time";
        return Err(Diagnostic::error(*at, "P0014", message)
            .hint("-12:00 to +14:00 in quarters of an hour"));
    }
    let summer = c.keyword("summer").is_some();
    if summer {
        if c.keyword("eu").is_none() {
            return Err(c.expected("'eu'").hint(example));
        }
        if !(0..=120).contains(offset) {
            let message = "the summer time of the EU goes with +00:00, +01:00 or +02:00";
            return Err(Diagnostic::error(*at, "P0014", message).hint(
                "write the time of the winter; leave 'summer eu' out if the clock is never changed",
            ));
        }
    }
    let offset = *offset;
    Ok(At {
        value: Clock { offset, summer },
        span,
    })
}

/// `NIGHT "Night" 22:00..06:00 mon..fri, sun`
fn period(c: &mut Cursor, tariff: bool) -> Parsed<PeriodLine> {
    let name = c.new_name("a name")?;
    let mut label = String::new();
    c.label(&mut label)?;
    let span = c.span();
    let from = c.clock("when it begins")?;
    if !matches!(c.peek(), Some((Token::DotDot, _))) {
        return Err(c.expected("'..'").hint("06:00..14:00"));
    }
    c.at += 1;
    let to = c.clock("when it ends")?;
    if from == to || from == 1440 {
        let message = format!("{}..{} is empty", clock_text(from), clock_text(to));
        return Err(Diagnostic::error(span, "P0011", message).hint("a whole day is 00:00..24:00"));
    }
    let mut days = [false; 7];
    let day = |c: &mut Cursor| {
        let day = c.one_of("a day", Weekday::from_word, Weekday::ALL)?;
        Ok(day as usize)
    };
    let mut more = c.peek().is_some();
    while more {
        let first = day(c)?;
        let mut last = first;
        if matches!(c.peek(), Some((Token::DotDot, _))) {
            c.at += 1;
            last = day(c)?;
        }
        // sat..mon goes over the end of the week
        for step in 0..=(last + 7 - first) % 7 {
            days[(first + step) % 7] = true;
        }
        more = matches!(c.peek(), Some((Token::Comma, _)));
        c.at += usize::from(more);
    }
    if days == [false; 7] {
        days = [true; 7];
    }
    let to = if to < from { to + 1440 } else { to };
    Ok(PeriodLine {
        tariff,
        name,
        label,
        hours: Hours { from, to, days },
    })
}

fn report(c: &mut Cursor) -> Parsed<ReportLine> {
    let name = c.new_name("a name")?;
    let mut label = String::new();
    c.label(&mut label)?;
    if c.keyword("each").is_none() {
        return Err(c.expected("'each'").hint("each day, or each month"));
    }
    let each = c.one_of("a length", Each::from_word, Each::ALL)?;
    let (mut of, mut values) = (None, None);
    loop {
        if let Some(span) = c.keyword("of") {
            c.once(&mut of, "of", span, |c| c.names("a unit"))?;
        } else if let Some(span) = c.keyword("values") {
            c.once(&mut values, "values", span, |c| c.names("a measure"))?;
        } else {
            break;
        }
    }
    Ok(ReportLine {
        name,
        label,
        each,
        of: of.unwrap_or_default(),
        values: values.unwrap_or_default(),
    })
}

const SERVICE: &str = "service GREASE \"Grease the bearings\" on P1 every 2000 h or 6 months";

fn service(c: &mut Cursor) -> Parsed<ServiceLine> {
    let name = c.new_name("a name")?;
    let (mut text, mut on, mut limits, mut early) = (String::new(), None, None, None);
    loop {
        if c.label(&mut text)? {
        } else if let Some(span) = c.keyword("on") {
            c.once(&mut on, "on", span, |c| c.names("an equipment name"))?;
        } else if let Some(span) = c.keyword("every") {
            c.once(&mut limits, "every", span, every)?;
        } else if let Some(span) = c.keyword("soon") {
            c.once(&mut early, "soon", span, soon)?;
        } else {
            break;
        }
    }
    c.finish()?;
    if text.is_empty() {
        return Err(c.expected("what to do in quotes").hint(SERVICE));
    }
    let Some(on) = on else {
        return Err(c.expected("'on' and the equipment").hint(SERVICE));
    };
    let Some(every) = limits else {
        return Err(c.expected("'every' and a limit").hint(SERVICE));
    };
    Ok(ServiceLine {
        name,
        text,
        on,
        every,
        soon: early,
    })
}

/// `2000 h of P1 or 5000 starts or 6 months`
fn every(c: &mut Cursor) -> Parsed<Vec<EveryLimit>> {
    let mut out: Vec<EveryLimit> = Vec::new();
    loop {
        let span = c.span();
        let amount = c.whole("a limit", 1_000_000)?.value;
        let interval = c.one_of("an interval", Interval::read, Interval::ALL)?;
        if !(1..=interval.most()).contains(&amount) {
            let message = format!("from 1 to {} {interval}, not {amount}", interval.most());
            return Err(Diagnostic::error(span, "P0014", message));
        }
        let kind = |i: Interval| (i == Interval::Hours, i.is_time());
        if out.iter().any(|l| kind(l.interval) == kind(interval)) {
            let what = match kind(interval) {
                (true, _) => "hours",
                (_, true) => "the calendar",
                _ => "starts or closings",
            };
            let message = format!("a second limit of {what}");
            return Err(Diagnostic::error(span, "P0013", message));
        }
        let of = match interval.is_time() {
            true => None,
            false => c.keyword("of"),
        };
        let of = match of {
            Some(_) => {
                let mut names = c.names("what runs")?;
                if let Some(second) = names.get(1) {
                    let message = "one thing counts for a limit";
                    return Err(Diagnostic::error(second.span, "P0012", message)
                        .hint("write a service for each, with its own name"));
                }
                names.pop()
            }
            None => None,
        };
        out.push(EveryLimit {
            amount,
            interval,
            of,
        });
        if c.keyword("or").is_none() {
            return Ok(out);
        }
    }
}

/// `10 %`
fn soon(c: &mut Cursor) -> Parsed<u32> {
    let span = c.span();
    let part = c.whole("this part", 100)?.value;
    if !matches!(
        c.unit(),
        Some(At {
            value: Unit::Percent,
            ..
        })
    ) {
        return Err(c
            .expected("'%'")
            .hint("soon 10 %: when a tenth of a limit is left"));
    }
    if !(1..=50).contains(&part) {
        let message = format!("from 1 to 50 %, not {part}");
        return Err(Diagnostic::error(span, "P0014", message));
    }
    Ok(part)
}

fn unit_line(c: &mut Cursor, what: &str) -> Parsed<UnitBlock> {
    let name = c.new_name(what)?;
    let (mut label, mut medium, mut screen) = (String::new(), None, None);
    loop {
        if c.label(&mut label)? || screen_hint(c, &mut screen)? {
        } else if let Some(span) = c.keyword("medium") {
            c.once(&mut medium, "medium", span, |c| {
                c.one_of("a medium", Medium::from_word, Medium::ALL)
            })?;
        } else {
            break;
        }
    }
    Ok(UnitBlock {
        name,
        label,
        medium,
        screen,
        body: Vec::new(),
    })
}

fn use_line(c: &mut Cursor) -> Parsed<UseBlock> {
    let template = c.new_name("a template name")?;
    let (mut name, mut count, mut label, mut screen) = (None, None, String::new(), None);
    let mut device = None;
    // station offset, station step, address offset, address step
    let mut shifts = [None; 4];
    loop {
        if c.label(&mut label)? || screen_hint(c, &mut screen)? {
        } else if let Some(span) = c.keyword("as") {
            c.once(&mut name, "as", span, |c| c.new_name("a unit name"))?;
        } else if let Some(span) = c.keyword("device") {
            c.once(&mut device, "device", span, |c| {
                c.text("the device in quotes, such as \"10.0.0.5:502\"")
            })?;
        } else if let Some(span) = c.keyword("x") {
            c.once(&mut count, "x", span, |c| c.whole("a count", MAX_RANGE))?;
        } else if let Some((Token::Word(word), span)) = c.peek()
            && matches!(word.as_str(), "offset" | "step")
        {
            c.at += 1;
            let step = usize::from(word == "step");
            let (slot, max) = if c.keyword("station").is_some() {
                (step, 255)
            } else if c.keyword("address").is_some() {
                (2 + step, 65_535)
            } else {
                return Err(c
                    .expected("'station' or 'address'")
                    .hint("use inverter x 35 as INV step station 1"));
            };
            c.once(&mut shifts[slot], word, *span, |c| {
                Ok(c.whole("a number", max)?.value)
            })?;
        } else {
            break;
        }
    }
    c.finish()?;
    if name.is_none() && count.is_none() {
        return Err(c
            .expected("'as NAME' or 'x COUNT'")
            .hint("use inverter as INV1, or use inverter x 35 as INV"));
    }
    if let Some(At { value: 0, span }) = count {
        return Err(Diagnostic::error(span, "P0014", "a count is at least 1"));
    }
    let [station, station_step, address, address_step] = shifts.map(Option::unwrap_or_default);
    Ok(UseBlock {
        template,
        name,
        count: count.map(|c| c.value),
        label,
        screen,
        offset: Shift { station, address },
        step: Shift {
            station: station_step,
            address: address_step,
        },
        device,
        body: Vec::new(),
    })
}

fn set(c: &mut Cursor) -> Parsed<SetLine> {
    let targets = c.names("the name of what changes")?;
    let mut changes = Vec::new();
    while c.peek().is_some() {
        let span = c.span();
        let value = if c.keyword("range").is_some() {
            Change::Range(c.range()?)
        } else if c.keyword("limit").is_some() {
            Change::Limit(c.limit()?)
        } else if c.keyword("priority").is_some() {
            Change::Priority(c.one_of("a priority", Priority::from_word, Priority::ALL)?)
        } else if c.keyword("delay").is_some() {
            Change::Delay(c.seconds()?)
        } else if c.keyword("deadband").is_some() {
            Change::Deadband(c.amount("a deadband")?)
        } else if c.keyword("every").is_some() {
            Change::Every(every(c)?)
        } else if c.keyword("soon").is_some() {
            Change::Soon(soon(c)?)
        } else {
            let (key, value) = property(c)?;
            Change::Property(key.value, value)
        };
        changes.push(At { value, span });
    }
    if changes.is_empty() {
        return Err(c
            .expected("what to change")
            .hint("set PT1 range 0..250 bar"));
    }
    Ok(SetLine { targets, changes })
}

fn equipment(c: &mut Cursor, kind: Kind) -> Parsed<EquipmentLine> {
    let names = c.new_names("an equipment name")?;
    let mut line = EquipmentLine {
        kind,
        names,
        label: String::new(),
        properties: Vec::new(),
        links: Vec::new(),
        medium: None,
        hints: Hints::default(),
    };
    loop {
        if c.label(&mut line.label)? || hint(c, &mut line.hints)? {
        } else if let Some(span) = c.keyword("medium") {
            c.once(&mut line.medium, "medium", span, |c| {
                c.one_of("a medium", Medium::from_word, Medium::ALL)
            })?;
        } else if c.keyword("from").is_some() {
            line.links.push((Link::From, c.names("a name")?));
        } else if c.keyword("to").is_some() {
            line.links.push((Link::To, c.names("a name")?));
        } else if c.keyword("on").is_some() {
            line.links.push((Link::On, c.names("a name")?));
        } else if let Some((Token::Word(_), _)) = c.peek() {
            line.properties.push(property(c)?);
        } else {
            return Ok(line);
        }
    }
}

/// `place top` and `order 2`; false when the next word is neither.
fn hint(c: &mut Cursor, hints: &mut Hints) -> Parsed<bool> {
    if let Some(span) = c.keyword("place") {
        c.once(&mut hints.place, "place", span, |c| {
            c.one_of("a place", Place::from_word, Place::ALL)
        })?;
    } else if let Some(span) = c.keyword("order") {
        c.once(&mut hints.order, "order", span, |c| {
            Ok(c.whole("an order", 1000)?.value)
        })?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

/// `screen own` and `screen inline`; false when the next word is not `screen`.
fn screen_hint(c: &mut Cursor, screen: &mut Option<ScreenHint>) -> Parsed<bool> {
    let Some(span) = c.keyword("screen") else {
        return Ok(false);
    };
    c.once(screen, "screen", span, |c| {
        c.one_of("a screen", ScreenHint::from_word, ScreenHint::ALL)
    })?;
    Ok(true)
}

/// `volume 800 l`, `mode duty-standby`, `maker "ACME"`.
fn property(c: &mut Cursor) -> Parsed<(Name, Value)> {
    let (key, span) = c.word("a property")?;
    let is_key = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
    if !key.chars().all(is_key) {
        let message = format!("unexpected '{key}'");
        return Err(Diagnostic::error(span, "P0009", message)
            .hint("separate names with commas; property names are lower case"));
    }
    // only a near miss: `flow 45 l/min` is a property, `form T1` is not
    let mut typo = CLAUSES.iter().filter(|w| w.len() > 2);
    let typo = typo.find(|w| super::diagnostic::distance(key, w) == 1);
    if let Some(clause) = typo {
        let message = format!("unknown clause '{key}'");
        return Err(
            Diagnostic::error(span, "P0009", message).hint(format!("did you mean '{clause}'?"))
        );
    }
    let value = c.value().map_err(|_| {
        Diagnostic::error(span, "P0008", format!("'{key}' has no value"))
            .hint("a property is a word and a value: volume 800 l")
    })?;
    if key == "photo" && !matches!(&value, Value::Text(name) if is_photo(name)) {
        let message = "a photo is the name of a PNG, JPEG or WebP file";
        return Err(Diagnostic::error(span, "P0019", message.to_string())
            .hint("photo \"p1.jpg\", with the file in the folder 'photos' beside the plant"));
    }
    if key == "power-factor" && !matches!(value, Value::Number(n, _) if n > 0.0 && n <= 1.0) {
        let message = "a power factor is above 0 and at most 1";
        return Err(Diagnostic::error(span, "P0020", message.to_string()).hint("power-factor 0.9"));
    }
    let key = At {
        value: key.to_string(),
        span,
    };
    Ok((key, value))
}

fn connect(c: &mut Cursor) -> Parsed<Statement> {
    let from = c.names("a name")?;
    if c.keyword("to").is_none() {
        return Err(c.expected("'to'").hint("connect HPU/header to TUR/servo"));
    }
    let to = c.names("a name")?;
    let mut medium = None;
    if c.keyword("medium").is_some() {
        medium = Some(c.one_of("a medium", Medium::from_word, Medium::ALL)?);
    }
    Ok(Statement::Connect { from, to, medium })
}

fn measure(c: &mut Cursor) -> Parsed<MeasureLine> {
    let quantity = c.one_of("a quantity", Quantity::from_word, Quantity::ALL)?;
    let names = c.new_names("a measure name")?;
    let (mut label, mut owners, mut range) = (String::new(), None, None);
    let mut given = None;
    loop {
        if c.label(&mut label)? {
        } else if let Some(span) = c.keyword("on") {
            c.once(&mut owners, "on", span, |c| c.names("a name"))?;
        } else if let Some(span) = c.keyword("range") {
            c.once(&mut range, "range", span, Cursor::range)?;
        } else if let Some(span) = c.keyword("given") {
            if !matches!(quantity, Quantity::Energy | Quantity::ReactiveEnergy) {
                let message = format!("'given' goes with a counter, not with {quantity}");
                return Err(Diagnostic::error(span, "P0009", message)
                    .hint("a power tells its direction by its sign"));
            }
            c.once(&mut given, "given", span, |_| Ok(()))?;
        } else {
            break;
        }
    }
    let owners = owners.unwrap_or_default();
    check_owners(&names, &owners)?;
    Ok(MeasureLine {
        quantity,
        names,
        label,
        owners,
        range,
        given: given.is_some(),
    })
}

fn state(c: &mut Cursor) -> Parsed<StateLine> {
    let names = c.new_names("a state name")?;
    let (mut label, mut owners, mut values) = (String::new(), None, None);
    let mut values_at = Span::default();
    loop {
        if c.label(&mut label)? {
        } else if let Some(span) = c.keyword("on") {
            c.once(&mut owners, "on", span, |c| c.names("a name"))?;
        } else if let Some(span) = c.keyword("values") {
            values_at = span;
            c.once(&mut values, "values", span, |c| {
                c.list("a value", Cursor::state_value)
            })?;
        } else {
            break;
        }
    }
    let owners = owners.unwrap_or_default();
    check_owners(&names, &owners)?;
    let word = |value: &str| At {
        value: value.to_string(),
        span: names[0].span,
    };
    let values = values.unwrap_or_else(|| vec![word("off"), word("on")]);
    for (i, value) in values.iter().enumerate() {
        if values[..i].iter().any(|v| v.value == value.value) {
            let message = format!("value '{}' is written twice", value.value);
            return Err(Diagnostic::error(value.span, "P0013", message));
        }
    }
    if values.len() < 2 {
        return Err(
            Diagnostic::error(values_at, "P0008", "a state needs at least two values")
                .hint("values stopped, running"),
        );
    }
    Ok(StateLine {
        names,
        label,
        owners,
        values,
    })
}

fn check_owners(names: &[Name], owners: &[Name]) -> Parsed<()> {
    if owners.len() > 1 && owners.len() != names.len() {
        let message = format!("{} names on {} owners", names.len(), owners.len());
        return Err(Diagnostic::error(owners[0].span, "P0012", message)
            .hint("give one owner for all names, or one for each"));
    }
    Ok(())
}

fn alarm(c: &mut Cursor) -> Parsed<AlarmLine> {
    let tags = c.names("a measure or state name")?;
    let op = c.comparison("alarm PT1 < 120 bar \"Pressure low\"")?;
    let limit = c.limit()?;
    let (mut name, mut priority, mut text) = (None, None, String::new());
    let (mut delay, mut deadband) = (None, None);
    loop {
        if c.label(&mut text)? {
        } else if let Some(span) = c.keyword("priority") {
            c.once(&mut priority, "priority", span, |c| {
                c.one_of("a priority", Priority::from_word, Priority::ALL)
            })?;
        } else if let Some(span) = c.keyword("name") {
            c.once(&mut name, "name", span, |c| c.new_name("a name"))?;
        } else if let Some(span) = c.keyword("delay") {
            c.once(&mut delay, "delay", span, Cursor::seconds)?;
        } else if let Some(span) = c.keyword("deadband") {
            c.once(&mut deadband, "deadband", span, |c| c.amount("a deadband"))?;
        } else {
            break;
        }
    }
    // the other clauses must be read first, or a typo in one would be reported as a missing text
    c.finish()?;
    if text.is_empty() {
        return Err(c
            .expected("the alarm text in quotes")
            .hint("say what the operator should know: \"Header pressure low\""));
    }
    Ok(AlarmLine {
        tags,
        op,
        limit,
        name,
        priority: priority.unwrap_or(Priority::Medium),
        text,
        delay,
        deadband,
    })
}

fn source_line(c: &mut Cursor) -> Parsed<SourceBlock> {
    let (kind, device, station) = if c.keyword("mqtt").is_some() {
        let kind = match c.keyword("tls") {
            None => SourceKind::Mqtt,
            Some(_) => SourceKind::MqttTls,
        };
        let broker = c.text("the address of the broker in quotes")?;
        (kind, broker.value, 0)
    } else {
        let protocols = "'modbus tcp', 'modbus rtu', 'mqtt' or 'mqtt tls'";
        let example = "source modbus tcp \"10.0.0.5:502\" station 1";
        device(c, protocols, example)?
    };
    Ok(SourceBlock {
        kind,
        device,
        station,
        rows: Vec::new(),
    })
}

fn command_line(c: &mut Cursor) -> Parsed<CommandBlock> {
    if let Some(span) = c.keyword("mqtt") {
        let message = "a command goes over Modbus only";
        return Err(Diagnostic::error(span, "P0017", message)
            .hint("a broker is only listened to; write 'command modbus tcp' or leave it out"));
    }
    let example = "command modbus tcp \"10.0.0.5:502\" station 1";
    let (kind, device, station) = device(c, "'modbus tcp' or 'modbus rtu'", example)?;
    Ok(CommandBlock {
        kind,
        device,
        station,
        rows: Vec::new(),
    })
}

/// What a block of Modbus rows is about: the protocol, the device and the station.
fn device(c: &mut Cursor, protocols: &str, example: &str) -> Parsed<(SourceKind, String, u32)> {
    let kind = match (c.keyword("modbus"), c.keyword("tcp"), c.keyword("rtu")) {
        (Some(_), Some(_), None) => SourceKind::ModbusTcp,
        (Some(_), None, Some(_)) => SourceKind::ModbusRtu,
        _ => return Err(c.expected(protocols).hint(example)),
    };
    let device = c.text("the device address in quotes")?.value;
    let mut station = 1;
    if c.keyword("station").is_some() {
        station = c.whole("a station number", 255)?.value;
    } else if c.peek().is_some() {
        return Err(c.unexpected().hint(example));
    }
    Ok((kind, device, station))
}

/// `P1, P2 start coil 0`, `Y9 open holding 5 value 2`
fn command_row(c: &mut Cursor) -> Parsed<CommandRow> {
    let names = c.names("an equipment name")?;
    let span = c.span();
    let value = c.one_of("a command", Order::from_word, Order::ALL)?;
    let order = At { value, span };
    let (area, span) = c.word("'coil' or 'holding'")?;
    if matches!(area, "input" | "discrete") {
        let message = format!("{area} addresses can only be read");
        return Err(Diagnostic::error(span, "P0017", message)
            .hint("a command is written to a coil or a holding register"));
    }
    if !WRITABLE.contains(&area) {
        c.at -= 1;
        return Err(c.unknown("register area", WRITABLE.iter().copied()));
    }
    let number = c.whole("an address", 65_535)?;
    let mut value = 1;
    if c.keyword("value").is_some() {
        let most = if area == "coil" { 1 } else { 65_535 };
        value = c.whole("what is written", most)?.value as u16;
    } else if let Some((Token::Word(word), span)) = c.peek()
        && word == "bit"
    {
        let message = "a command writes a whole register, not one bit of it";
        return Err(Diagnostic::error(*span, "P0017", message)
            .hint("the other bits may belong to something else; use a coil"));
    }
    Ok(CommandRow {
        names,
        order,
        area: area.to_string(),
        number,
        value,
    })
}

fn condition(c: &mut Cursor) -> Parsed<ConditionLine> {
    let example = "condition P1 start needs LT1 > 20 % \"The tank is too empty\"";
    let names = c.names("an equipment name")?;
    let mut orders = Vec::new();
    loop {
        orders.push(c.one_of("a command", Order::from_word, Order::ALL)?);
        if !matches!(c.peek(), Some((Token::Comma, _))) {
            break;
        }
        c.at += 1;
    }
    if c.keyword("needs").is_none() {
        return Err(c.expected("'needs'").hint(example));
    }
    let mut tags = c.names("a measure or state name")?;
    if tags.len() > 1 {
        let message = "a condition looks at one value";
        return Err(Diagnostic::error(tags[1].span, "P0012", message)
            .hint("write a line for each, with its own reason"));
    }
    let tag = tags.remove(0);
    let op = c.comparison(example)?;
    let limit = c.limit()?;
    let mut text = String::new();
    c.label(&mut text)?;
    c.finish()?;
    if text.is_empty() {
        return Err(c
            .expected("the reason in quotes")
            .hint("say why the command is held back: \"The tank is too empty\""));
    }
    Ok(ConditionLine {
        names,
        orders,
        tag,
        op,
        limit,
        text,
    })
}

/// The names in braces that a topic may hold, for templates.
pub(super) const PARTS: [&str; 3] = ["{unit}", "{tag}", "{number}"];

/// A topic or a field: one place, not a pattern for several.
fn one_place(c: &mut Cursor, what: &str) -> Parsed<At<String>> {
    let text = c.text(what)?;
    let wrong = |message: String, hint: &str| {
        Err(Diagnostic::error(text.span, "P0018", message).hint(hint))
    };
    if text.value.contains(['+', '#']) {
        let message = format!("\"{}\" stands for several topics", text.value);
        return wrong(message, "a value has one topic; write a row for each");
    }
    let fixed = PARTS
        .iter()
        .fold(text.value.clone(), |t, part| t.replace(part, "x"));
    if fixed.is_empty() {
        let message = format!("{what} cannot be empty");
        return wrong(message, "write its words as the device sends them");
    }
    if fixed.contains(['{', '}']) {
        let message = format!("\"{}\" is not {what}", text.value);
        return wrong(
            message,
            "only {unit}, {tag} and {number} may stand in braces",
        );
    }
    Ok(text)
}

/// `PT1 topic "station/pump1" field "value.bar" scale 0.1 stale 60 s`
fn topic_row(c: &mut Cursor, names: Vec<Name>) -> Parsed<SourceRow> {
    let example = "PT1 topic \"station/pump1\" field \"value.bar\" stale 60 s";
    if c.keyword("topic").is_none() {
        return Err(c.expected("'topic'").hint(example));
    }
    let name = one_place(c, "a topic")?;
    let (mut field, mut stale, mut retained) = (None, None, None);
    let (mut scale, mut offset, mut absent) = (None, None, None);
    loop {
        if let Some(span) = c.keyword("absent") {
            c.once(&mut absent, "absent", span, |c| absents(c, None))?;
        } else if let Some(span) = c.keyword("field") {
            c.once(&mut field, "field", span, |c| {
                let field = one_place(c, "a field")?;
                if field.value.split('.').any(str::is_empty) {
                    let message = format!("\"{}\" is not a field", field.value);
                    return Err(Diagnostic::error(field.span, "P0018", message)
                        .hint("names with one dot between them: value.bar"));
                }
                Ok(field.value)
            })?;
        } else if let Some(span) = c.keyword("stale") {
            c.once(&mut stale, "stale", span, Cursor::seconds)?;
            if stale == Some(0.0) {
                let message = "a value that is old at once is never there";
                return Err(Diagnostic::error(span, "P0014", message));
            }
        } else if let Some(span) = c.keyword("retained") {
            c.once(&mut retained, "retained", span, |_| Ok(()))?;
        } else if !scaling(c, &mut scale, &mut offset)? {
            break;
        }
    }
    // a typo in a clause must not be reported as a missing one
    c.finish()?;
    let Some(stale) = stale else {
        return Err(c.expected("'stale' and a time").hint(
            "nobody asks an MQTT device: stale 60 s says after how much silence the value is old",
        ));
    };
    let topic = Topic {
        name: name.value,
        field,
        stale,
        retained: retained.is_some(),
    };
    Ok(SourceRow {
        names,
        point: RowPoint::Topic(At {
            value: topic,
            span: name.span,
        }),
        scale: scale.unwrap_or(1.0),
        offset: offset.unwrap_or(0.0),
        absent: absent.unwrap_or_default(),
    })
}

/// Reads `scale N` or `offset N`; false when neither is there.
fn scaling(c: &mut Cursor, scale: &mut Option<f64>, offset: &mut Option<f64>) -> Parsed<bool> {
    if let Some(span) = c.keyword("scale") {
        c.once(scale, "scale", span, |c| c.number("a scale"))?;
        if *scale == Some(0.0) {
            return Err(Diagnostic::error(span, "P0014", "a scale cannot be 0"));
        }
    } else if let Some(span) = c.keyword("offset") {
        c.once(offset, "offset", span, |c| c.number("an offset"))?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

/// Reads the raw numbers that mean "no value". Without a type they come in the payload of a message.
fn absents(c: &mut Cursor, value_type: Option<ValueType>) -> Parsed<Vec<f64>> {
    let mut out = Vec::new();
    loop {
        let span = c.span();
        let wrong = |message: String, hint: &str| {
            Err(Diagnostic::error(span, "P0014", message).hint(hint.to_string()))
        };
        let found = c.found();
        let raw = match (c.peek().map(|(token, _)| token), value_type) {
            (Some(Token::Number(n)), Some(value_type)) => match in_type(*n, value_type) {
                Some(raw) => raw,
                None => {
                    let message = format!("{found} is no {value_type}");
                    return wrong(message, "0x8000 stands for the bits, whatever the type is");
                }
            },
            (Some(Token::Hex(bits)), Some(value_type)) => match of_bits(*bits, value_type) {
                Some(raw) if raw.is_nan() => {
                    let message = format!("{found} is not a number, which is no value anyway");
                    return wrong(message, "leave it out");
                }
                Some(raw) => raw,
                None => {
                    let message = format!("{found} is longer than the type {value_type}");
                    return wrong(message, "two registers have eight digits: 0x80000000");
                }
            },
            (Some(Token::Number(n)), None) => *n,
            (Some(Token::Hex(_)), None) => {
                return wrong(
                    format!("{found} stands for registers, and a message has none"),
                    "write the number as the device sends it: absent -999",
                );
            }
            _ => {
                return Err(c
                    .expected("the number that means 'no value'")
                    .hint("absent 0x8000, or absent -32768, 32767"));
            }
        };
        c.at += 1;
        out.push(raw);
        if !matches!(c.peek(), Some((Token::Comma, _))) {
            return Ok(out);
        }
        c.at += 1;
    }
}

/// A number as this type holds it, if it can.
fn in_type(number: f64, value_type: ValueType) -> Option<f64> {
    let whole = |low: f64, high: f64| {
        (number.fract() == 0.0 && (low..=high).contains(&number)).then_some(number)
    };
    match value_type {
        ValueType::U16 => whole(0.0, f64::from(u16::MAX)),
        ValueType::I16 => whole(f64::from(i16::MIN), f64::from(i16::MAX)),
        ValueType::U32 => whole(0.0, f64::from(u32::MAX)),
        ValueType::I32 => whole(f64::from(i32::MIN), f64::from(i32::MAX)),
        ValueType::U64 => whole(0.0, u64::MAX as f64),
        ValueType::I64 => whole(i64::MIN as f64, i64::MAX as f64),
        ValueType::F32 => Some(f64::from(number as f32)),
        ValueType::F64 => Some(number),
        ValueType::Bool => None,
    }
}

/// The number that these bits are in this type, if they fit in.
fn of_bits(bits: u64, value_type: ValueType) -> Option<f64> {
    let length = 16 * registers(value_type);
    if length < 64 && bits >> length != 0 {
        return None;
    }
    Some(match value_type {
        ValueType::U16 | ValueType::U32 | ValueType::U64 => bits as f64,
        ValueType::I16 => f64::from(bits as i16),
        ValueType::I32 => f64::from(bits as i32),
        ValueType::I64 => bits as i64 as f64,
        ValueType::F32 => f64::from(f32::from_bits(bits as u32)),
        ValueType::F64 => f64::from_bits(bits),
        ValueType::Bool => return None,
    })
}

fn source_row(c: &mut Cursor, kind: SourceKind) -> Parsed<SourceRow> {
    let names = c.names("a measure or state name")?;
    if matches!(kind, SourceKind::Mqtt | SourceKind::MqttTls) {
        return topic_row(c, names);
    }
    let (area, _) = c.word("a register area")?;
    if !AREAS.contains(&area) {
        c.at -= 1;
        return Err(c.unknown("register area", AREAS.iter().copied()));
    }
    let number = c.whole("an address", 65_535)?;
    let single_bit = matches!(area, "coil" | "discrete");
    let mut bit = None;
    if let Some(span) = c.keyword("bit") {
        if single_bit {
            let message = format!("a {area} address has no bits");
            return Err(Diagnostic::error(span, "P0009", message));
        }
        bit = Some(c.whole("a bit number", 15)?.value as u8);
        if let Some((Token::Word(word), span)) = c.peek()
            && ValueType::from_word(word).is_some()
        {
            let message = format!("a bit has no type, found '{word}'");
            return Err(Diagnostic::error(*span, "P0009", message)
                .hint("leave the type out: input 18 bit 0"));
        }
    }
    let mut value_type = ValueType::Bool;
    if !single_bit && bit.is_none() {
        value_type = c.one_of("a value type", ValueType::from_word, ValueType::ALL)?;
        if value_type == ValueType::Bool {
            c.at -= 1;
            return Err(c
                .unexpected()
                .hint("a bool in a register needs its bit: input 10 bit 3"));
        }
    }
    let (mut order, mut scale, mut offset, mut absent) = (None, None, None, None);
    loop {
        if let Some(span) = c.keyword("absent") {
            if value_type == ValueType::Bool {
                let message = "a single bit always has a value";
                return Err(Diagnostic::error(span, "P0009", message));
            }
            c.once(&mut absent, "absent", span, |c| {
                absents(c, Some(value_type))
            })?;
            continue;
        }
        if let Some(span) = c.keyword("order") {
            if registers(value_type) == 1 {
                let message = "only a value in several registers has an order";
                return Err(Diagnostic::error(span, "P0009", message)
                    .hint("leave 'order' out, or write a type of 32 or 64 bits"));
            }
            c.once(&mut order, "order", span, |c| {
                c.one_of("an order", WordOrder::from_word, WordOrder::ALL)
            })?;
        } else if !scaling(c, &mut scale, &mut offset)? {
            break;
        }
    }
    Ok(SourceRow {
        names,
        point: RowPoint::Register {
            area: area.to_string(),
            number,
            bit,
            value_type,
            order: order.unwrap_or(WordOrder::Abcd),
        },
        scale: scale.unwrap_or(1.0),
        offset: offset.unwrap_or(0.0),
        absent: absent.unwrap_or_default(),
    })
}

/// Reads the tokens of one line.
pub(super) struct Cursor<'a> {
    pub line: &'a Line,
    pub at: usize,
    /// Translations read on the way.
    pub texts: Vec<Translation>,
}

impl<'a> Cursor<'a> {
    pub fn new(line: &'a Line) -> Cursor<'a> {
        Cursor {
            line,
            at: 0,
            texts: Vec::new(),
        }
    }

    pub fn peek(&self) -> Option<&'a (Token, Span)> {
        self.line.tokens.get(self.at)
    }

    pub fn span(&self) -> Span {
        self.peek().map_or(self.line.end, |(_, span)| *span)
    }

    /// How the next token reads, for messages.
    pub fn found(&self) -> String {
        match self.peek() {
            None => "the end of the line".to_string(),
            Some((Token::Word(w), _)) => format!("'{w}'"),
            Some((Token::Number(n), _)) => format!("'{n}'"),
            Some((Token::Hex(bits), _)) => format!("'0x{bits:X}'"),
            Some((Token::Clock(minutes), _)) => format!("'{}'", clock_text(*minutes)),
            Some((Token::Offset(_), _)) => "a time from UTC".to_string(),
            Some((Token::Text(t), _)) => format!("\"{t}\""),
            Some((Token::Comma, _)) => "','".to_string(),
            Some((Token::DotDot, _)) => "'..'".to_string(),
            Some((Token::Op(op), _)) => format!("'{op}'"),
        }
    }

    pub fn expected(&self, what: &str) -> Diagnostic {
        let message = format!("expected {what}, found {}", self.found());
        Diagnostic::error(self.span(), "P0005", message)
    }

    pub fn unexpected(&self) -> Diagnostic {
        Diagnostic::error(self.span(), "P0009", format!("unexpected {}", self.found()))
    }

    /// The next word is not in a closed set.
    pub fn unknown(&self, what: &str, known: impl IntoIterator<Item = &'static str>) -> Diagnostic {
        let known: Vec<&str> = known.into_iter().collect();
        let message = format!("unknown {what} {}", self.found());
        let diagnostic = Diagnostic::error(self.span(), "P0010", message)
            .hint(format!("one of: {}", known.join(", ")));
        match self.peek() {
            Some((Token::Word(word), _)) => diagnostic.suggest(word, known),
            _ => diagnostic,
        }
    }

    /// Everything on the line must have been read.
    pub fn finish(&self) -> Parsed<()> {
        match self.peek() {
            None => Ok(()),
            Some(_) => Err(self.unexpected()),
        }
    }

    pub fn word(&mut self, what: &str) -> Parsed<(&'a str, Span)> {
        match self.peek() {
            Some((Token::Word(word), span)) => {
                self.at += 1;
                Ok((word, *span))
            }
            _ => Err(self.expected(what)),
        }
    }

    /// Takes the next word if it is `word`.
    pub fn keyword(&mut self, word: &str) -> Option<Span> {
        match self.peek() {
            Some((Token::Word(w), span)) if w == word => {
                self.at += 1;
                Some(*span)
            }
            _ => None,
        }
    }

    /// Reads a clause into its slot; a second one of the same kind is an error.
    pub fn once<T>(
        &mut self,
        slot: &mut Option<T>,
        clause: &str,
        span: Span,
        read: impl FnOnce(&mut Self) -> Parsed<T>,
    ) -> Parsed<()> {
        if slot.is_some() {
            let message = format!("'{clause}' is written twice");
            return Err(Diagnostic::error(span, "P0013", message));
        }
        *slot = Some(read(self)?);
        Ok(())
    }

    pub fn text(&mut self, what: &str) -> Parsed<At<String>> {
        match self.peek() {
            Some((Token::Text(text), span)) => {
                self.at += 1;
                Ok(At {
                    value: text.clone(),
                    span: *span,
                })
            }
            _ => Err(self.expected(what)),
        }
    }

    /// Takes a quoted text if one is next.
    pub fn label(&mut self, label: &mut String) -> Parsed<bool> {
        let Some((Token::Text(text), span)) = self.peek() else {
            return Ok(false);
        };
        if !label.is_empty() {
            return Err(Diagnostic::error(*span, "P0013", "a second text in quotes"));
        }
        self.at += 1;
        label.clone_from(text);
        self.translations(text);
        Ok(true)
    }

    /// Takes `tr "Ana pompa"` after a text, for any two-letter language code.
    pub fn translations(&mut self, of: &str) {
        while let [(Token::Word(language), span), (Token::Text(text), _), ..] =
            &self.line.tokens[self.at..]
            && language.len() == 2
            && language.bytes().all(|b| b.is_ascii_lowercase())
            && !CLAUSES.contains(&language.as_str())
        {
            self.at += 2;
            self.texts.push(Translation {
                of: of.to_string(),
                language: At {
                    value: language.clone(),
                    span: *span,
                },
                text: text.clone(),
            });
        }
    }

    pub fn one_of<T: Copy + std::fmt::Display>(
        &mut self,
        what: &str,
        from_word: fn(&str) -> Option<T>,
        all: &[T],
    ) -> Parsed<T> {
        if let Some((Token::Word(word), _)) = self.peek() {
            if let Some(value) = from_word(word) {
                self.at += 1;
                return Ok(value);
            }
            let known: Vec<String> = all.iter().map(T::to_string).collect();
            let what = what.trim_start_matches("an ").trim_start_matches("a ");
            let message = format!("unknown {what} '{word}'");
            return Err(Diagnostic::error(self.span(), "P0010", message)
                .hint(format!("one of: {}", known.join(", ")))
                .suggest(word, known.iter().map(String::as_str)));
        }
        Err(self.expected(what))
    }

    pub fn number(&mut self, what: &str) -> Parsed<f64> {
        match self.peek() {
            Some((Token::Number(number), _)) => {
                self.at += 1;
                Ok(*number)
            }
            _ => Err(self.expected(what)),
        }
    }

    /// A time of the day in quarters of an hour.
    pub fn clock(&mut self, what: &str) -> Parsed<u32> {
        let Some((Token::Clock(minutes), span)) = self.peek() else {
            return Err(self.expected(what).hint("06:00..14:00"));
        };
        if minutes % QUARTER != 0 {
            let message = format!("{} is no quarter of an hour", clock_text(*minutes));
            return Err(Diagnostic::error(*span, "P0014", message)
                .hint("energy is counted in quarters: 06:00, 06:15, 06:30, 06:45"));
        }
        self.at += 1;
        Ok(*minutes)
    }

    pub fn whole(&mut self, what: &str, max: u32) -> Parsed<At<u32>> {
        let span = self.span();
        let number = self.number(what)?;
        if number.fract() != 0.0 || number < 0.0 || number > f64::from(max) {
            let message = format!("{what} is a whole number from 0 to {max}, not {number}");
            return Err(Diagnostic::error(span, "P0014", message));
        }
        Ok(At {
            value: number as u32,
            span,
        })
    }

    /// Takes a unit if one is next.
    pub fn unit(&mut self) -> Option<At<Unit>> {
        let (Token::Word(word), span) = self.peek()? else {
            return None;
        };
        let value = Unit::from_word(word)?;
        self.at += 1;
        Some(At { value, span: *span })
    }

    pub fn amount(&mut self, what: &str) -> Parsed<Amount> {
        let span = self.span();
        let number = self.number(what)?;
        let unit = self.unit();
        Ok(Amount { number, unit, span })
    }

    pub fn limit(&mut self) -> Parsed<Limit> {
        match self.peek() {
            Some((Token::Number(_), _)) => Ok(Limit::Number(self.amount("a limit")?)),
            _ => Ok(Limit::State(self.state_value("a limit")?)),
        }
    }

    pub fn seconds(&mut self) -> Parsed<f64> {
        let amount = self.amount("a time in seconds")?;
        match amount.unit {
            Some(unit) if unit.value != Unit::Second => {
                let message = format!("this time is in s, not {}", unit.value);
                Err(Diagnostic::error(unit.span, "P0010", message))
            }
            _ if amount.number < 0.0 => {
                let message = "a time cannot be negative";
                Err(Diagnostic::error(amount.span, "P0014", message))
            }
            _ => Ok(amount.number),
        }
    }

    pub fn range(&mut self) -> Parsed<Range> {
        let span = self.span();
        let low = self.number("the lowest value")?;
        if !matches!(self.peek(), Some((Token::DotDot, _))) {
            return Err(self.expected("'..'").hint("range 0..200 bar"));
        }
        self.at += 1;
        let high = self.number("the highest value")?;
        if low >= high {
            let message = format!("range {low}..{high} is empty");
            return Err(Diagnostic::error(span, "P0011", message).hint("write the lower end first"));
        }
        let unit = self.unit();
        if unit.is_none()
            && let Some((Token::Word(word), _)) = self.peek()
            && !matches!(word.as_str(), "on" | "range" | "given")
        {
            return Err(self.unknown("unit", Unit::ALL.iter().map(|u| u.word())));
        }
        Ok(Range {
            low,
            high,
            unit,
            span,
        })
    }

    pub fn value(&mut self) -> Parsed<Value> {
        match self.peek() {
            Some((Token::Number(_), _)) => {
                let amount = self.amount("a value")?;
                Ok(Value::Number(amount.number, amount.unit.map(|u| u.value)))
            }
            Some((Token::Text(_), _)) => Ok(Value::Text(self.text("a value")?.value)),
            Some((Token::Word(word), _)) if !CLAUSES.contains(&word.as_str()) => {
                self.at += 1;
                Ok(Value::Word(word.clone()))
            }
            _ => Err(self.expected("a value")),
        }
    }

    /// A name that this line declares.
    pub fn new_name(&mut self, what: &str) -> Parsed<Name> {
        match self.peek() {
            Some((Token::Word(word), _)) if CLAUSES.contains(&word.as_str()) => {
                Err(self.expected(what))
            }
            _ => self.state_value(what),
        }
    }

    /// Like a name, but `on` is allowed: it is what half of all states are called.
    pub fn state_value(&mut self, what: &str) -> Parsed<Name> {
        let (word, span) = self.word(what)?;
        if !is_name(word) {
            let message = format!("'{word}' cannot be a name");
            return Err(Diagnostic::error(span, "P0005", message)
                .hint("a name is a letter followed by letters, digits and _"));
        }
        self.translations(word);
        Ok(At {
            value: word.to_string(),
            span,
        })
    }

    pub fn new_names(&mut self, what: &str) -> Parsed<Vec<Name>> {
        self.list(what, Self::new_name)
    }

    /// Names or paths of things declared somewhere else.
    pub fn names(&mut self, what: &str) -> Parsed<Vec<Name>> {
        self.list(what, |c, what| {
            let (word, span) = match c.peek() {
                Some((Token::Word(word), _)) if CLAUSES.contains(&word.as_str()) => {
                    return Err(c.expected(what));
                }
                _ => c.word(what)?,
            };
            if !word.split('/').all(is_name) {
                let message = format!("'{word}' cannot be a name");
                return Err(Diagnostic::error(span, "P0005", message)
                    .hint("a path is names joined by '/': HPU/PT1"));
            }
            Ok(At {
                value: word.to_string(),
                span,
            })
        })
    }

    /// `P1, P2` and `A1..A4`, mixed.
    pub fn list(
        &mut self,
        what: &str,
        one: impl Fn(&mut Self, &str) -> Parsed<Name>,
    ) -> Parsed<Vec<Name>> {
        let mut names = Vec::new();
        loop {
            let first = one(self, what)?;
            if matches!(self.peek(), Some((Token::DotDot, _))) {
                self.at += 1;
                let last = one(self, "the last name of the range")?;
                names.extend(expand(&first, &last)?);
            } else {
                names.push(first);
            }
            if !matches!(self.peek(), Some((Token::Comma, _))) {
                return Ok(names);
            }
            self.at += 1;
        }
    }
}

/// `A1..A4` → A1, A2, A3, A4; `INV01..INV35` keeps the leading zero.
fn expand(first: &Name, last: &Name) -> Parsed<Vec<Name>> {
    let bad = |message: String| {
        Diagnostic::error(first.span, "P0011", message)
            .hint("a range counts up in the last number: A1..A4")
    };
    let split = |name: &str| {
        let digits = name.len() - name.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let (stem, number) = name.split_at(name.len() - digits);
        (stem.to_string(), number.to_string())
    };
    let (stem, low_text) = split(&first.value);
    let (last_stem, high_text) = split(&last.value);
    let text = format!("{}..{}", first.value, last.value);
    let (Ok(low), Ok(high)) = (low_text.parse::<u32>(), high_text.parse::<u32>()) else {
        return Err(bad(format!("range {text} has no numbers to count")));
    };
    if stem != last_stem {
        return Err(bad(format!("range {text} mixes two names")));
    }
    if low >= high {
        return Err(bad(format!("range {text} is empty")));
    }
    if high - low >= MAX_RANGE {
        return Err(bad(format!("range {text} has more than {MAX_RANGE} names")));
    }
    let width = low_text.len();
    Ok((low..=high)
        .map(|n| At {
            value: format!("{stem}{n:0width$}"),
            span: first.span,
        })
        .collect())
}
