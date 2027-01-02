// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What is used up of a service, against what one calculates by hand.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::calendar::{Clock, day_number};
use stationowl_core::model::service::{Interval, Service};
use stationowl_figures::{Figures, Measure, Of, State as Times, Value};
use stationowl_service::{Counters, Done, Standing, State, later, order, standing};

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;

fn clock() -> Clock {
    Clock {
        offset: 180,
        summer: false,
    }
}

/// The beginning of a day of 2026 there.
fn start(month: i64, day: i64) -> i64 {
    clock().start(day_number(2026, month, day))
}

/// Of a pump with a counter and a state, and a fan with a state only.
fn service(every: &str) -> Service {
    let text = format!(
        "unit A
  pump P
  measure hours H on P
  state RUN on P values stopped, running
  motor F
  state FAN on F values stopped, running
  service S \"Do it\" on P every {every}
"
    );
    let outcome = compile(&Files::single("t.plant", &text));
    let plant = outcome
        .plant
        .unwrap_or_else(|| panic!("{:?}", outcome.diagnostics));
    plant.services[0].clone()
}

/// A day on which the pump ran so many hours from midnight on, with so many starts.
fn day(from: i64, hours: i64, starts: u32, counter: Option<(f64, f64)>) -> Figures {
    let state = Times {
        values: [
            (0, (DAY - hours * HOUR, starts)),
            (1, (hours * HOUR, starts)),
        ]
        .into(),
    };
    let value = |value, time| Some(Value { value, time });
    let measure = counter.map_or(Measure::default(), |(low, high)| Measure {
        lowest: value(low, from),
        highest: value(high, from + hours * HOUR),
        sum: 0.0,
        seen: DAY,
    });
    Figures {
        from,
        to: from + DAY,
        seen: DAY,
        tags: [
            ("A/RUN".to_string(), Of::State(state.clone())),
            ("A/FAN".to_string(), Of::State(state)),
            ("A/H".to_string(), Of::Measure(measure)),
        ]
        .into(),
        ..Figures::default()
    }
}

/// From the first of March on, ten hours and two starts each day; the counter begins at 5000.
fn march(days: std::ops::Range<i64>) -> Vec<Figures> {
    let one = |n: i64| {
        let before = 5000.0 + 10.0 * n as f64;
        day(start(3, 1) + n * DAY, 10, 2, Some((before, before + 10.0)))
    };
    days.map(one).collect()
}

fn done(at: i64, hours: Option<f64>) -> Done {
    Done {
        number: 1,
        at,
        by: "ada".to_string(),
        hours,
        note: String::new(),
    }
}

fn told(
    every: &str,
    days: &[Figures],
    counter: Option<(i64, f64)>,
    done: Option<&Done>,
    now: i64,
) -> Standing {
    let counters: Counters = counter
        .map(|c| ("A/H".to_string(), c))
        .into_iter()
        .collect();
    standing(&service(every), clock(), days, &counters, done, now)
}

fn used(standing: &Standing) -> Vec<(f64, f64)> {
    let all = standing.limits.iter();
    all.map(|l| (l.used, (l.known * 1000.0).round() / 1000.0))
        .collect()
}

#[test]
fn since_it_was_done_and_without_an_entry_since_the_first_day() {
    let days = march(0..20);
    let now = start(3, 21) + 9 * HOUR;
    let every = "300 h or 50 starts or 1 month";
    let all = told(every, &days, None, None, now);
    // 20 days; the calendar began on the first one and reaches the first of April
    assert_eq!(all.since, Some(start(3, 1)));
    // the counter was read for the last time at midnight, nine hours ago
    assert_eq!(used(&all), [(200.0, 0.982), (40.0, 1.0), (20.0, 1.0)]);
    assert_eq!(all.limits[2].day, Some(day_number(2026, 4, 1)));
    assert_eq!(all.state, State::Ok);
    assert!((all.part() - 0.8).abs() < 1e-9);

    // in the afternoon of the 11th; that day is over for what is counted by days
    let eleventh = done(start(3, 11) + 15 * HOUR, None);
    let all = told(every, &days, Some((now, 5203.0)), Some(&eleventh), now);
    // the counter stood at 5110 since ten, and has gone on this morning
    assert_eq!(used(&all), [(93.0, 1.0), (18.0, 1.0), (10.0, 1.0)]);
    assert_eq!(all.done.as_ref(), Some(&eleventh));

    // somebody looked at the counter
    let read = done(eleventh.at, Some(5108.5));
    let all = told(every, &days, Some((now, 5203.0)), Some(&read), now);
    assert_eq!(used(&all)[0], (94.5, 1.0));
}

#[test]
fn due_and_soon_at_the_first_limit_that_is_reached() {
    let days = march(0..20);
    let now = start(3, 21) + 9 * HOUR;
    let state = |every: &str| told(every, &days, None, None, now).state;
    assert_eq!(state("200 h or 5 years"), State::Due);
    assert_eq!(state("201 h"), State::Soon);
    assert_eq!(state("222 h"), State::Soon);
    assert_eq!(state("223 h"), State::Ok);
    assert_eq!(state("223 h soon 11 %"), State::Soon);
    assert_eq!(state("40 starts"), State::Due);
    // the day is reached when it begins
    assert_eq!(state("20 days"), State::Due);
    assert_eq!(state("21 days"), State::Soon);
    assert_eq!(state("3 weeks"), State::Soon);
    let mut all = ["500 h", "201 h", "150 h", "200 h"].map(|e| told(e, &days, None, None, now));
    all.sort_by(order);
    assert_eq!(all.map(|s| s.limits[0].every.amount), [150, 200, 201, 500]);
}

#[test]
fn what_nobody_saw_is_told_and_a_counter_goes_on_meanwhile() {
    // the server was off from the 6th to the 15th
    let days: Vec<_> = march(0..5).into_iter().chain(march(15..20)).collect();
    let now = start(3, 21);
    let all = told("300 h or 300 starts", &days, None, None, now);
    assert_eq!(used(&all), [(200.0, 1.0), (20.0, 0.5)]);
    assert!(all.limits[0].is_whole() && !all.limits[1].is_whole());
    // by the state of the pump half of it is not known
    let all = told("300 h of RUN", &days, None, None, now);
    assert_eq!(used(&all), [(100.0, 0.5)]);

    // done before there was a record
    let before = done(start(2, 9) + 12 * HOUR, None);
    let all = told("300 h of RUN", &days, None, Some(&before), now);
    assert_eq!(used(&all), [(100.0, 0.256)]);

    // a counter tells it from the first time on that somebody looked: 20 of 39.5 days
    let all = told("300 h", &days, None, Some(&before), now);
    assert_eq!(used(&all), [(100.0 + 100.0, 0.506)]);
    // and all of it when it was written down what it showed
    let read = done(before.at, Some(4990.0));
    let all = told("300 h", &days, None, Some(&read), now);
    assert_eq!(used(&all), [(210.0, 1.0)]);
    // and one that was not there for the last five days could be anywhere
    let mut silent = march(0..20);
    for day in &mut silent[15..] {
        day.tags
            .insert("A/H".to_string(), Of::Measure(Measure::default()));
    }
    let all = told("300 h", &silent, None, None, now);
    assert_eq!(used(&all), [(150.0, 0.75)]);

    // off since the sixth: nothing is known of the time since then
    let days = march(0..5);
    let fifth = done(start(3, 5) + 12 * HOUR, None);
    let all = told("300 h of RUN", &days, None, Some(&fifth), start(4, 1));
    assert_eq!((used(&all), all.state), (vec![(0.0, 0.0)], State::Unknown));
    // and yesterday is not closed yet, a minute after midnight
    let all = told(
        "300 h of RUN",
        &days,
        None,
        Some(&fifth),
        start(3, 7) + 60_000,
    );
    assert_eq!((used(&all), all.state), (vec![(0.0, 1.0)], State::Ok));

    // nothing at all
    let all = told("300 h or 1 year", &[], None, None, now);
    assert_eq!((all.state, all.since), (State::Unknown, None));
    let all = told("300 h or 1 year", &[], None, Some(&fifth), start(3, 6));
    assert_eq!(
        (used(&all), all.state),
        (vec![(0.0, 0.0), (1.0, 1.0)], State::Unknown)
    );
}

#[test]
fn another_device_loses_no_hours_and_a_wrong_reading_makes_none() {
    let mut days = march(0..10);
    // on the 11th another one: it was at 5100 and begins at 0, and it runs two hours that day
    let first = start(3, 11);
    days.push(day(first, 2, 1, Some((0.0, 2.0))));
    days.extend((1..10).map(|n| {
        let before = 2.0 + 10.0 * (n - 1) as f64;
        day(first + n * DAY, 10, 2, Some((before, before + 10.0)))
    }));
    let now = start(3, 21);
    let all = told("300 h", &days, None, None, now);
    assert_eq!((all.limits[0].used, all.limits[0].jumps), (192.0, 1));
    // one that had run elsewhere
    for day in &mut days[10..] {
        if let Some(Of::Measure(m)) = day.tags.get_mut("A/H") {
            m.lowest.as_mut().unwrap().value += 40_000.0;
            m.highest.as_mut().unwrap().value += 40_000.0;
        }
    }
    let all = told("300 h", &days, None, None, now);
    assert_eq!((all.limits[0].used, all.limits[0].jumps), (192.0, 1));

    // a single 0 in between, and a single number that is far too high
    for wrong in [0.0, 65_535.0] {
        let mut days = march(0..20);
        let time = days[7].from + 5 * HOUR;
        if let Some(Of::Measure(m)) = days[7].tags.get_mut("A/H") {
            let value = Value { value: wrong, time };
            match wrong == 0.0 {
                true => m.lowest = Some(value),
                false => m.highest = Some(value),
            }
        }
        let all = told("300 h", &days, None, None, now);
        assert_eq!(
            (all.limits[0].used, all.limits[0].jumps),
            (200.0, 0),
            "{wrong}"
        );
    }
    // one that shows whole hours has just gone on
    let read = done(now, Some(5200.0));
    let half = now + HOUR / 2;
    let all = told(
        "300 h",
        &march(0..20),
        Some((half, 5201.0)),
        Some(&read),
        half,
    );
    assert_eq!((all.limits[0].used, all.limits[0].jumps), (1.0, 0));
    // somebody has typed a digit too few
    let typed = done(start(3, 11), Some(510.0));
    let all = told("300 h", &march(0..20), None, Some(&typed), now);
    assert_eq!((all.limits[0].used, all.limits[0].jumps), (90.0, 1));
}

#[test]
fn months_end_where_a_month_ends() {
    let day = |y, m, d| day_number(y, m, d);
    let cases = [
        (day(2026, 1, 31), 1, Interval::Months, day(2026, 2, 28)),
        (day(2027, 12, 31), 2, Interval::Months, day(2028, 2, 29)),
        (day(2028, 2, 29), 1, Interval::Years, day(2029, 2, 28)),
        (day(2026, 11, 15), 14, Interval::Months, day(2028, 1, 15)),
        (day(2026, 12, 30), 3, Interval::Weeks, day(2027, 1, 20)),
        (day(2026, 12, 30), 3, Interval::Days, day(2027, 1, 2)),
    ];
    for (from, amount, interval, to) in cases {
        assert_eq!(later(from, amount, interval), to, "{amount} {interval}");
    }
}
