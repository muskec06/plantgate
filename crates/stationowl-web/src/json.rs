// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Writes JSON, and reads the one kind that is accepted: a flat object of texts and numbers.

use std::collections::HashMap;
use std::fmt::Write;

/// A JSON text under construction. Commas are its own business.
#[derive(Debug, Default)]
pub struct Json {
    out: String,
    /// Whether the next thing needs a comma in front.
    comma: bool,
}

impl Json {
    pub fn object(build: impl FnOnce(&mut Json)) -> String {
        let mut json = Json::default();
        json.block('{', '}', build);
        json.out
    }

    fn block(&mut self, open: char, close: char, build: impl FnOnce(&mut Json)) {
        self.separate();
        self.out.push(open);
        self.comma = false;
        build(self);
        self.out.push(close);
        self.comma = true;
    }

    fn separate(&mut self) {
        if self.comma {
            self.out.push(',');
        }
        self.comma = true;
    }

    fn string(&mut self, text: &str) {
        self.out.push('"');
        for c in text.chars() {
            match c {
                '"' => self.out.push_str("\\\""),
                '\\' => self.out.push_str("\\\\"),
                // also kept out of the lines of an event stream
                '\u{0}'..='\u{1f}' | '\u{7f}' | '\u{2028}' | '\u{2029}' => {
                    // writing to a string cannot fail
                    let _ = write!(self.out, "\\u{:04x}", c as u32);
                }
                c => self.out.push(c),
            }
        }
        self.out.push('"');
    }

    fn key(&mut self, key: &str) {
        self.separate();
        self.string(key);
        self.out.push(':');
        self.comma = false;
    }

    pub fn text(&mut self, key: &str, value: &str) {
        self.key(key);
        self.string(value);
        self.comma = true;
    }

    /// `null` for `None` and for what is not a number.
    pub fn number(&mut self, key: &str, value: impl Into<Option<f64>>) {
        self.key(key);
        match value.into().filter(|v| v.is_finite()) {
            Some(v) => {
                let _ = write!(self.out, "{v}");
            }
            None => self.out.push_str("null"),
        }
        self.comma = true;
    }

    pub fn whole(&mut self, key: &str, value: impl Into<i128>) {
        self.key(key);
        let _ = write!(self.out, "{}", value.into());
        self.comma = true;
    }

    pub fn flag(&mut self, key: &str, value: bool) {
        self.key(key);
        self.out.push_str(if value { "true" } else { "false" });
        self.comma = true;
    }

    pub fn list<T>(
        &mut self,
        key: &str,
        items: impl IntoIterator<Item = T>,
        mut each: impl FnMut(&mut Json, T),
    ) {
        self.key(key);
        self.block('[', ']', |json| {
            for item in items {
                json.block('{', '}', |json| each(json, item));
            }
        });
    }

    pub fn texts<'a>(&mut self, key: &str, items: impl IntoIterator<Item = &'a str>) {
        self.key(key);
        self.block('[', ']', |json| {
            for item in items {
                json.separate();
                json.string(item);
            }
        });
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    Text(String),
    Number(f64),
}

/// Reads `{"alarm": "A/P/low", "minutes": 30}`. `None` for everything else, nested or not JSON.
pub fn flat(text: &str) -> Option<HashMap<String, Field>> {
    let mut rest = Rest(text);
    let mut out = HashMap::new();
    rest.sign('{')?;
    if rest.sign('}').is_none() {
        loop {
            let key = rest.string()?;
            rest.sign(':')?;
            let value = rest.value()?;
            if out.insert(key, value).is_some() {
                return None;
            }
            if rest.sign(',').is_none() {
                break;
            }
        }
        rest.sign('}')?;
    }
    rest.0.trim_start_matches(SPACE).is_empty().then_some(out)
}

const SPACE: [char; 4] = [' ', '\t', '\r', '\n'];

struct Rest<'a>(&'a str);

impl Rest<'_> {
    fn sign(&mut self, sign: char) -> Option<()> {
        self.0 = self.0.trim_start_matches(SPACE).strip_prefix(sign)?;
        Some(())
    }

    fn value(&mut self) -> Option<Field> {
        self.0 = self.0.trim_start_matches(SPACE);
        if self.0.starts_with('"') {
            return self.string().map(Field::Text);
        }
        let end = self
            .0
            .find(|c: char| !matches!(c, '0'..='9' | '-' | '+' | '.' | 'e' | 'E'));
        let (number, rest) = self.0.split_at(end.unwrap_or(self.0.len()));
        self.0 = rest;
        let digits = number.strip_prefix('-').unwrap_or(number);
        // JSON knows no `+5`, `.5` or `05`
        if !digits.starts_with(|c: char| c.is_ascii_digit())
            || digits.len() > 1 && digits.starts_with('0') && digits.as_bytes()[1].is_ascii_digit()
        {
            return None;
        }
        number
            .parse()
            .ok()
            .filter(|n: &f64| n.is_finite())
            .map(Field::Number)
    }

    fn string(&mut self) -> Option<String> {
        self.sign('"')?;
        let mut out = String::new();
        let mut chars = self.0.chars();
        loop {
            match chars.next()? {
                '"' => break,
                '\\' => out.push(match chars.next()? {
                    c @ ('"' | '\\' | '/') => c,
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    'b' => '\u{8}',
                    'f' => '\u{c}',
                    'u' => {
                        let high = hex(&mut chars)?;
                        match high {
                            0xD800..=0xDBFF => {
                                if (chars.next()?, chars.next()?) != ('\\', 'u') {
                                    return None;
                                }
                                let low = hex(&mut chars)?
                                    .checked_sub(0xDC00)
                                    .filter(|l| *l < 0x400)?;
                                char::from_u32(0x10000 + ((high - 0xD800) << 10) + low)?
                            }
                            _ => char::from_u32(high)?,
                        }
                    }
                    _ => return None,
                }),
                c if c < ' ' => return None,
                c => out.push(c),
            }
        }
        self.0 = chars.as_str();
        Some(out)
    }
}

fn hex(chars: &mut std::str::Chars) -> Option<u32> {
    (0..4).try_fold(0, |n, _| Some(n * 16 + chars.next()?.to_digit(16)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_is_written_with_commas_and_escapes() {
        let text = Json::object(|j| {
            j.text("a", "x\"\\\n\u{2028}ö");
            j.number("b", 1.5);
            j.number("c", None);
            j.number("d", f64::NAN);
            j.list("e", [1, 2], |j, n| j.whole("n", n));
            j.texts("f", ["g", "h"]);
            j.list("i", [0; 0], |_, _| ());
            j.flag("k", true);
        });
        let expected = r#"{"a":"x\"\\\u000a\u2028ö","b":1.5,"c":null,"d":null,"e":[{"n":1},{"n":2}],"f":["g","h"],"i":[],"k":true}"#;
        assert_eq!(text, expected);
    }

    #[test]
    fn only_flat_objects_are_read() {
        let read = flat(" { \"a\" : \"x\\u00f6\\ud83d\\ude00\\n\" , \"b\":-1.5e2 } ").unwrap();
        assert_eq!(read["a"], Field::Text("xö😀\n".to_string()));
        assert_eq!(read["b"], Field::Number(-150.0));
        assert_eq!(flat("{}"), Some(HashMap::new()));
        for wrong in [
            "",
            "[]",
            "{",
            "{\"a\"}",
            "{\"a\":}",
            "{\"a\":1,}",
            "{\"a\":1}x",
            "{\"a\":{}}",
            "{\"a\":[1]}",
            "{\"a\":1,\"a\":2}",
            "{\"a\":01}",
            "{\"a\":+1}",
            "{\"a\":1e999}",
            "{\"a\":\"\\ud800\"}",
            "{\"a\":\"\\ud800\\u0041\"}",
            "{\"a\":\"x",
            "{\"a\":\"\n\"}",
            "{a:1}",
            "{\"a\":true}",
            "{\"a\":\"\\u00ğ0\"}",
        ] {
            assert_eq!(flat(wrong), None, "{wrong}");
        }
    }
}
