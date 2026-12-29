// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! How much room text needs, without a font (D-032).

/// Pixels of one grid unit when a scene is shown in its natural size.
pub const UNIT: i32 = 8;
/// Height of a line of text in grid units.
pub const LINE: i32 = 2;

/// Font sizes in pixels.
pub const NAME_SIZE: i32 = 12;
pub const SMALL_SIZE: i32 = 11;
pub const TITLE_SIZE: i32 = 16;

/// Width of a character in hundredths of the font size, a little wider than in the usual
/// sans-serif fonts in bold.
fn hundredths(c: char) -> i32 {
    match c {
        'i' | 'j' | 'l' | 'ı' | 'İ' | 'I' | '\'' | '|' | '.' | ',' | ':' | ';' | '!' => 34,
        ' ' | 'f' | 't' | 'r' | '(' | ')' | '[' | ']' | '-' | '/' => 42,
        'm' | 'w' | 'M' | 'W' | '%' | '@' | '—' | '…' => 104,
        'a'..='z' | '0'..='9' | 'ç' | 'ğ' | 'ö' | 'ş' | 'ü' => 64,
        'A'..='Z' | 'Ç' | 'Ğ' | 'Ö' | 'Ş' | 'Ü' => 80,
        _ => 100,
    }
}

/// Grid units that a text needs, rounded up.
pub fn width(text: &str, size: i32) -> i32 {
    let sum: i32 = text.chars().map(hundredths).sum();
    (sum * size).div_euclid(100 * UNIT) + 1
}

/// Breaks a text into at most two lines of `most` units, at spaces, and cuts the second one
/// with "…" when that is not enough.
pub fn wrap(text: &str, size: i32, most: i32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let full = lines.len() == 2;
        match lines.last_mut() {
            Some(line) if full || width(&format!("{line} {word}"), size) <= most => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    for line in &mut lines {
        if width(line, size) > most {
            while width(&format!("{line}…"), size) > most && line.pop().is_some() {}
            *line = format!("{}…", line.trim_end());
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_labels_wrap_and_are_cut() {
        let most = 14;
        assert_eq!(wrap("Main pump", SMALL_SIZE, most), ["Main pump"]);
        let two = wrap("Pressure filter of unit", SMALL_SIZE, most);
        assert_eq!(two.len(), 2);
        let cut = wrap(
            "Emergency lubrication oil pump of the thrust bearing",
            SMALL_SIZE,
            most,
        );
        assert_eq!(cut.len(), 2);
        assert!(cut[1].ends_with('…'));
        for line in two
            .iter()
            .chain(&cut)
            .chain(&wrap(&"x".repeat(99), SMALL_SIZE, most))
        {
            assert!(width(line, SMALL_SIZE) <= most, "{line}");
        }
        assert!(wrap("", SMALL_SIZE, most).is_empty());
    }
}
