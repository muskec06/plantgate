// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Text → a tree of lines. A line's children are the lines indented below it.

use super::{Diagnostic, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    /// A keyword, name, path or unit: `pump`, `HPU/P1`, `duty-standby`, `l/min`, `%`.
    Word(String),
    Number(f64),
    /// The bits of a register or of several: `0x8000`.
    Hex(u64),
    /// Minutes of a day: `06:00`, up to `24:00`.
    Clock(u32),
    /// Minutes from UTC: `+03:00`.
    Offset(i32),
    Text(String),
    Comma,
    DotDot,
    /// `<`, `<=`, `>`, `>=`, `==`, `!=`
    Op(&'static str),
}

#[derive(Debug, Default)]
pub struct Line {
    pub tokens: Vec<(Token, Span)>,
    /// Just after the last token.
    pub end: Span,
    pub children: Vec<Line>,
    /// A token could not be read; this was reported, so the line is not parsed.
    pub broken: bool,
}

/// Reads one file.
pub fn lines(file: usize, text: &str, diagnostics: &mut Vec<Diagnostic>) -> Vec<Line> {
    // open[i] is the line that is open at indent depth i, with its indent; open[0] is the file
    let mut open: Vec<(usize, Line)> = vec![(0, Line::default())];
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    for (number, raw) in text.lines().enumerate() {
        let start = Span {
            file,
            line: number as u32 + 1,
            col: 1,
        };
        let chars: Vec<char> = raw.trim_end().chars().collect();
        let indent = chars.iter().take_while(|c| c.is_whitespace()).count();
        if matches!(chars.get(indent), None | Some('#')) {
            continue;
        }
        let mut line = line(&chars, indent, start, diagnostics);
        if chars[..indent].contains(&'\t') {
            diagnostics.push(
                Diagnostic::error(start, "P0002", "tab in the indentation")
                    .hint("indent with spaces"),
            );
            line.broken = true;
        }
        while open.len() > 1 && open[open.len() - 1].0 >= indent {
            close(&mut open);
        }
        // deeper than the parent; the parent's first child sets the depth for the others
        let depth = open.len();
        let siblings = &open[depth - 1].1.children;
        let expected = match siblings.first() {
            Some(first) => first.tokens.first().map(|(_, s)| s.col as usize - 1),
            None if depth == 1 => Some(0),
            None => None,
        };
        if expected.is_some_and(|e| e != indent) {
            let span = Span {
                col: indent as u32 + 1,
                ..start
            };
            diagnostics.push(
                Diagnostic::error(span, "P0003", "indentation matches no line above")
                    .hint("lines that belong together start in the same column"),
            );
            line.broken = true;
        }
        open.push((indent, line));
    }
    while open.len() > 1 {
        close(&mut open);
    }
    open.pop().map(|(_, l)| l.children).unwrap_or_default()
}

fn close(open: &mut Vec<(usize, Line)>) {
    if let Some((_, line)) = open.pop()
        && let Some((_, parent)) = open.last_mut()
    {
        parent.children.push(line);
    }
}

fn line(chars: &[char], mut at: usize, start: Span, diagnostics: &mut Vec<Diagnostic>) -> Line {
    let mut line = Line::default();
    loop {
        while chars.get(at).is_some_and(|c| c.is_whitespace()) {
            at += 1;
        }
        let span = Span {
            col: at as u32 + 1,
            ..start
        };
        line.end = span;
        if matches!(chars.get(at), None | Some('#')) {
            return line;
        }
        match token(chars, at) {
            Ok((token, next)) => {
                line.tokens.push((token, span));
                at = next;
            }
            Err((message, hint)) => {
                let code = if chars[at] == '"' { "P0007" } else { "P0001" };
                diagnostics.push(Diagnostic::error(span, code, message).hint(hint));
                line.broken = true;
                return line;
            }
        }
    }
}

/// `06:30` in minutes.
fn clock(chars: &[char], at: usize) -> Result<(u32, usize), (String, &'static str)> {
    let digits = |from: usize| -> Option<u32> {
        let text: String = chars.get(from..from + 2)?.iter().collect();
        text.parse().ok()
    };
    let more = chars
        .get(at + 5)
        .is_some_and(|c| c.is_alphanumeric() || *c == ':');
    match (digits(at), digits(at + 3)) {
        (Some(h), Some(m)) if m < 60 && h * 60 + m <= 1440 && !more => Ok((h * 60 + m, at + 5)),
        _ => Err((
            "cannot read this time".into(),
            "hours and minutes of two digits: 06:30, up to 24:00",
        )),
    }
}

/// The token at `at` and the position after it, or a message and a hint.
fn token(chars: &[char], at: usize) -> Result<(Token, usize), (String, &'static str)> {
    let c = chars[at];
    let next = chars.get(at + 1).copied();
    let digit = |i: usize| chars.get(i).is_some_and(char::is_ascii_digit);
    if c.is_ascii_alphabetic() {
        let is_part = |c: &&char| c.is_ascii_alphanumeric() || matches!(c, '_' | '/' | '-');
        let end = at + chars[at..].iter().take_while(is_part).count();
        return Ok((Token::Word(chars[at..end].iter().collect()), end));
    }
    if c == '0' && matches!(next, Some('x' | 'X')) {
        let is_part = |c: &&char| c.is_ascii_alphanumeric();
        let digits: String = chars[at + 2..].iter().take_while(is_part).collect();
        return match u64::from_str_radix(&digits, 16) {
            Ok(bits) => Ok((Token::Hex(bits), at + 2 + digits.len())),
            Err(_) => Err((
                format!("cannot read '0x{digits}'"),
                "up to 16 digits 0 to 9 and A to F: 0x8000",
            )),
        };
    }
    let signed = matches!(c, '+' | '-');
    let hour = at + usize::from(signed);
    if digit(hour) && digit(hour + 1) && chars.get(hour + 2) == Some(&':') {
        return clock(chars, hour).map(|(minutes, end)| match c {
            '+' => (Token::Offset(minutes as i32), end),
            '-' => (Token::Offset(-(minutes as i32)), end),
            _ => (Token::Clock(minutes), end),
        });
    }
    if c.is_ascii_digit() || (c == '-' && digit(at + 1)) {
        let mut end = at + 1;
        while digit(end) {
            end += 1;
        }
        if chars.get(end) == Some(&'.') && digit(end + 1) {
            end += 1;
            while digit(end) {
                end += 1;
            }
        }
        let text: String = chars[at..end].iter().collect();
        if chars.get(end) == Some(&',') && digit(end + 1) {
            return Err((
                format!("cannot read the number '{text},…'"),
                "decimals use a point: 0.5",
            ));
        }
        if chars.get(end).is_some_and(|c| c.is_alphanumeric()) {
            let manual = chars[end] == 'h' && text.len() >= 4;
            if manual && !chars.get(end + 1).is_some_and(|c| c.is_alphanumeric()) {
                return Err((
                    format!("cannot read '{text}h'"),
                    "the 8000h of a manual is written 0x8000",
                ));
            }
            return Err((
                format!("letters directly after the number {text}"),
                "put a space before the unit; names start with a letter",
            ));
        }
        return match text.parse() {
            Ok(number) => Ok((Token::Number(number), end)),
            Err(_) => Err((
                format!("cannot read the number '{text}'"),
                "write 12 or 0.5",
            )),
        };
    }
    match (c, next) {
        ('"', _) => {
            let rest = &chars[at + 1..];
            match rest.iter().position(|c| *c == '"') {
                Some(len) => Ok((Token::Text(rest[..len].iter().collect()), at + len + 2)),
                None => Err(("text is not closed".into(), "add a \" at the end")),
            }
        }
        (':', _) => Err((
            "unexpected ':'".into(),
            "a time has two digits for hours and minutes: 06:30",
        )),
        ('%', _) => Ok((Token::Word("%".into()), at + 1)),
        (',', _) => Ok((Token::Comma, at + 1)),
        ('.', Some('.')) => Ok((Token::DotDot, at + 2)),
        ('<', Some('=')) => Ok((Token::Op("<="), at + 2)),
        ('>', Some('=')) => Ok((Token::Op(">="), at + 2)),
        ('=', Some('=')) => Ok((Token::Op("=="), at + 2)),
        ('!', Some('=')) => Ok((Token::Op("!="), at + 2)),
        ('<', _) => Ok((Token::Op("<"), at + 1)),
        ('>', _) => Ok((Token::Op(">"), at + 1)),
        ('=', _) => Err(("unexpected '='".into(), "a condition compares with ==")),
        ('°', _) => Err(("unexpected '°'".into(), "degrees Celsius are written C")),
        _ if c.is_alphabetic() => Err((
            format!("unexpected letter '{c}'"),
            "names use English letters; put other text in quotes",
        )),
        _ => Err((
            format!("unexpected character '{c}'"),
            "put free text in quotes; comments start with #",
        )),
    }
}
