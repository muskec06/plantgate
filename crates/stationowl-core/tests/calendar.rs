// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Local days and periods, also on the two days when the clock is changed.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Plant;
use stationowl_core::model::calendar::{Clock, Period, date, day_number, period_at, weekday};

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
const BERLIN: Clock = Clock {
    offset: 60,
    summer: true,
};

fn plant(text: &str) -> Plant {
    let outcome = compile(&Files::single("t.plant", text));
    (outcome.plant).unwrap_or_else(|| panic!("{:?}", outcome.diagnostics))
}

#[test]
fn days_are_numbered_and_named() {
    assert_eq!(day_number(1970, 1, 1), 0);
    assert_eq!(day_number(2000, 2, 29), 11_016);
    // 2027-01-04 is a Monday
    assert_eq!(weekday(day_number(2027, 1, 4)), 0);
    assert_eq!(weekday(-1), 2);
    for day in -200_000..200_000 {
        let (y, m, d) = date(day);
        assert_eq!(day_number(y, m, d), day);
    }
}

#[test]
fn the_clock_is_changed_on_the_last_sundays() {
    // from the tables of the EU
    for (year, march, october) in [
        (2024, 31, 27),
        (2026, 29, 25),
        (2027, 28, 31),
        (2029, 25, 28),
    ] {
        let spring = day_number(year, 3, march) * DAY + HOUR;
        let autumn = day_number(year, 10, october) * DAY + HOUR;
        for (time, ahead) in [
            (spring - 1, 60),
            (spring, 120),
            (autumn - 1, 120),
            (autumn, 60),
        ] {
            assert_eq!(BERLIN.ahead(time), ahead, "{year}");
        }
    }
    let ankara = Clock {
        offset: 180,
        summer: false,
    };
    assert_eq!(ankara.ahead(day_number(2027, 7, 1) * DAY), 180);
}

#[test]
fn a_day_has_23_24_or_25_hours() {
    for offset in [0, 60, 120] {
        let clock = Clock {
            offset,
            summer: true,
        };
        for day in day_number(2026, 1, 1)..day_number(2029, 1, 1) {
            let start = clock.start(day);
            assert_eq!(clock.local(start), (day, 0));
            assert_eq!(clock.local(start - 1), (day - 1, 1439));
            let hours = match date(day) {
                (2026, 3, 29) | (2027, 3, 28) | (2028, 3, 26) => 23,
                (2026, 10, 25) | (2027, 10, 31) | (2028, 10, 29) => 25,
                _ => 24,
            };
            assert_eq!(
                clock.start(day + 1) - start,
                hours * HOUR,
                "{:?}",
                date(day)
            );
        }
    }
    let west = Clock {
        offset: -210,
        summer: false,
    };
    assert_eq!(west.start(0), 210 * 60_000);
    assert_eq!(west.local(0), (-1, 1230));
}

/// Hours of each shift in the night to this day, by name and the day it belongs to.
fn hours(plant: &Plant, periods: &[Period], day: i64) -> Vec<(String, i64, f64)> {
    let clock = plant.clock.unwrap();
    let mut out: Vec<(String, i64, f64)> = Vec::new();
    let mut time = clock.start(day - 1) + 12 * HOUR;
    while time < clock.start(day) + 12 * HOUR {
        let (local, minute) = clock.local(time);
        if let Some((i, belongs)) = period_at(periods, local, minute) {
            let name = &periods[i].name;
            match out.last_mut() {
                Some(last) if last.0 == *name && last.1 == belongs => last.2 += 0.25,
                _ => out.push((name.clone(), belongs, 0.25)),
            }
        }
        time += HOUR / 4;
    }
    out
}

#[test]
fn a_night_belongs_to_the_day_on_which_it_began() {
    let plant = plant(
        "plant \"W\"
time utc +01:00 summer eu
shift EARLY 06:00..14:00 mon..fri
shift NIGHT 22:00..06:00 sat..thu
",
    );
    let night = |day, long| ("NIGHT".to_string(), day, long);
    let early = |day| ("EARLY".to_string(), day, 6.0);
    // Monday: the night of Sunday, then the first hours of the early shift
    let monday = day_number(2027, 1, 4);
    let wanted = [night(monday - 1, 8.0), early(monday)];
    assert_eq!(hours(&plant, &plant.shifts, monday), wanted);
    // no night begins on a Friday
    let friday = ("EARLY".to_string(), monday + 4, 2.0);
    assert_eq!(hours(&plant, &plant.shifts, monday + 5), [friday]);
    // the clock is changed on a Sunday
    for (sunday, long) in [
        (day_number(2027, 3, 28), 7.0),
        (day_number(2027, 10, 31), 9.0),
    ] {
        assert_eq!(
            hours(&plant, &plant.shifts, sunday),
            [night(sunday - 1, long)]
        );
    }
}
