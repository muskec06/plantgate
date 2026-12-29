// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Dates in UTC from milliseconds, without a library.

use crate::Millis;

pub const DAY: Millis = 86_400_000;

/// Year, month and day of a number of days since 1970-01-01 in the Gregorian calendar.
fn civil(days: i64) -> (i64, i64, i64) {
    // days since 0000-03-01, in eras of 400 years, so that leap days come last
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let of_era = shifted.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let day = of_year - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    (year + era * 400 + i64::from(month <= 2), month, day)
}

/// `2026-12-28`
pub fn day(time: Millis) -> String {
    let (year, month, day) = civil(time.div_euclid(DAY));
    format!("{year:04}-{month:02}-{day:02}")
}

/// `2026-12-28T14:03:05.250Z`
pub fn iso(time: Millis) -> String {
    let rest = time.rem_euclid(DAY);
    let (h, m, s, ms) = (
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000,
    );
    format!("{}T{h:02}:{m:02}:{s:02}.{ms:03}Z", day(time))
}

/// Reads `2026-12-28`, `2026-12-28T14:03`, `…:05`, `….250` with or without a `Z`, always as UTC.
pub fn parse(text: &str) -> Option<Millis> {
    let text = text.strip_suffix('Z').unwrap_or(text);
    let (date, clock) = text.split_once('T').unwrap_or((text, "00:00"));
    let number = |text: &str, length: usize| {
        let digits = text.len() == length && text.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| text.parse::<i64>().ok()).flatten()
    };
    let mut parts = date.split('-');
    let year = number(parts.next()?, 4)?;
    let (month, of_month) = (number(parts.next()?, 2)?, number(parts.next()?, 2)?);
    // near enough that a few days to either side contain it
    let near = (year - 1970) * 146_097 / 400 + (month - 1) * 30 + of_month;
    let days = (near - 5..near + 10).find(|d| civil(*d) == (year, month, of_month))?;
    let (clock, ms) = clock.split_once('.').unwrap_or((clock, "000"));
    let mut fields = clock.split(':');
    let (h, m) = (number(fields.next()?, 2)?, number(fields.next()?, 2)?);
    let s = fields.next().map_or(Some(0), |s| number(s, 2))?;
    let whole = parts.next().is_none() && fields.next().is_none() && h < 24 && m < 60 && s < 60;
    whole.then_some(days * DAY + ((h * 60 + m) * 60 + s) * 1000 + number(ms, 3)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_dates() {
        assert_eq!(iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(-1), "1969-12-31T23:59:59.999Z");
        assert_eq!(iso(951_827_696_789), "2000-02-29T12:34:56.789Z");
        assert_eq!(day(1_735_689_599_999), "2024-12-31");
        assert_eq!(day(1_735_689_600_000), "2025-01-01");
        assert_eq!(day(4_107_542_400_000), "2100-03-01");
        assert_eq!(day(4_107_542_400_000 - 1), "2100-02-28");
    }

    #[test]
    fn dates_are_read_back() {
        // every day of 400 years and a bit
        for n in -800..146_097 {
            let time = n * DAY + (n * 7_919).rem_euclid(DAY);
            assert_eq!(parse(&iso(time)), Some(time), "{}", iso(time));
        }
        assert_eq!(parse("2026-12-28"), parse("2026-12-28T00:00:00.000Z"));
        assert_eq!(parse("2026-12-28T14:03"), parse("2026-12-28T14:03:00"));
        for wrong in [
            "",
            "2026-02-29",
            "2026-13-01",
            "2026-1-1",
            "2026-12-28T25:00",
            "28.12.2026",
            "2026-12-28T1:2",
            "2026-12-28-1",
        ] {
            assert_eq!(parse(wrong), None, "{wrong}");
        }
    }
}
