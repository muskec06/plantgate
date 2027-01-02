// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Figures by hand, and against a look at every second.

use stationowl_core::model::calendar::{Clock, day_number};
use stationowl_figures::{Alarm, Figures, Kind, Measure, Of, Outage, State, Value, Watch};
use std::collections::BTreeMap;

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

fn watch(from: i64) -> Watch {
    let mut watch = Watch::new(from);
    let tags = [
        ("P", Some(Kind::Measure)),
        ("?", None),
        ("S", Some(Kind::State)),
    ];
    watch.tags(from, tags);
    watch
}

fn measure(figures: &Figures) -> &Measure {
    match &figures.tags["P"] {
        Of::Measure(m) => m,
        other => panic!("{other:?}"),
    }
}

fn state(figures: &Figures) -> &State {
    match &figures.tags["S"] {
        Of::State(s) => s,
        other => panic!("{other:?}"),
    }
}

fn at(value: f64, time: i64) -> Option<Value> {
    Some(Value { value, time })
}

#[test]
fn a_mean_is_one_over_the_time_that_was_seen() {
    let mut w = watch(0);
    w.value(0, 0, Some(10.0));
    w.value(HOUR, 0, Some(40.0));
    // for two hours the device does not answer, then the program is off for one
    w.value(2 * HOUR, 0, None);
    w.value(4 * HOUR, 0, Some(5.0));
    w.stop(5 * HOUR);
    w.start(6 * HOUR);
    w.value(6 * HOUR, 0, Some(20.0));
    let day = w.cut(8 * HOUR);
    let m = measure(&day);
    assert_eq!(m.lowest, at(5.0, 4 * HOUR));
    assert_eq!(m.highest, at(40.0, HOUR));
    // one hour each of 10, 40 and 5, two hours of 20
    assert_eq!(m.mean(), Some(95.0 / 5.0));
    assert_eq!((m.seen, day.seen), (5 * HOUR, 7 * HOUR));
    assert_eq!(day.known(m.seen), 5.0 / 8.0);
    // what nobody can tell the kind of is not told
    assert_eq!(day.tags.len(), 2);

    // the value of the evening counts in the morning, the peak of yesterday does not
    w.value(9 * HOUR, 0, Some(f64::NAN));
    let next = w.cut(10 * HOUR);
    assert_eq!(measure(&next).lowest, at(20.0, 8 * HOUR));
    assert_eq!(measure(&next).highest, at(20.0, 8 * HOUR));
    assert_eq!(measure(&next).seen, HOUR);
    // nothing was known at all
    let nothing = w.cut(11 * HOUR);
    assert_eq!(measure(&nothing), &Measure::default());
    assert_eq!(measure(&nothing).mean(), None);
}

#[test]
fn a_pump_starts_when_it_did_not_run_before() {
    let mut w = watch(0);
    // that it runs when somebody looks for the first time is no start
    w.value(0, 2, Some(1.0));
    w.value(HOUR, 2, Some(0.0));
    w.value(3 * HOUR, 2, Some(1.0));
    // written again, and after the device was away
    w.value(4 * HOUR, 2, Some(1.0));
    w.value(5 * HOUR, 2, None);
    w.value(6 * HOUR, 2, Some(1.0));
    let first = w.cut(7 * HOUR);
    let wanted = BTreeMap::from([(0, (2 * HOUR, 1)), (1, (4 * HOUR, 1))]);
    assert_eq!(state(&first).values, wanted);
    assert_eq!(state(&first).seen(), 6 * HOUR);
    // a change at midnight belongs to the new day; one while nobody looked is a change too
    w.value(7 * HOUR, 2, Some(0.0));
    w.stop(8 * HOUR);
    w.start(9 * HOUR);
    w.value(9 * HOUR, 2, Some(1.0));
    let second = w.cut(10 * HOUR);
    let wanted = BTreeMap::from([(0, (HOUR, 1)), (1, (HOUR, 1))]);
    assert_eq!(state(&second).values, wanted);
}

#[test]
fn an_alarm_over_midnight_counts_for_both_days_but_is_raised_once() {
    let mut w = watch(0);
    w.raised(20 * HOUR, "A");
    let first = w.cut(24 * HOUR);
    let wanted = Alarm {
        raised: 1,
        on: 4 * HOUR,
        open: true,
        ..Alarm::default()
    };
    assert_eq!(first.alarms["A"], wanted);
    // the file of the new day tells it again
    w.alarms(24 * HOUR, [("A", true, Some(20 * HOUR))]);
    w.returned(25 * HOUR, "A");
    // again before anybody came: he waits since the first time
    w.raised(26 * HOUR, "A");
    w.acknowledged(27 * HOUR, "A");
    w.returned(28 * HOUR, "A");
    w.acknowledged(28 * HOUR, "A");
    let second = w.cut(48 * HOUR);
    let wanted = Alarm {
        raised: 1,
        on: 3 * HOUR,
        acknowledged: 2,
        waited: 7 * HOUR,
        longest: 7 * HOUR,
        open: false,
    };
    assert_eq!(second.alarms["A"], wanted);
    assert!(w.cut(72 * HOUR).alarms.is_empty());

    let mut both = first;
    both.add(&second);
    let a = &both.alarms["A"];
    assert_eq!((a.raised, a.on, a.open), (2, 7 * HOUR, false));
    assert_eq!((both.from, both.to), (0, 48 * HOUR));
}

#[test]
fn what_ends_at_midnight_is_over() {
    let mut w = watch(0);
    w.raised(20 * HOUR, "A");
    w.lost(20 * HOUR, "D");
    let mut days = w.cut(24 * HOUR);
    assert!(days.alarms["A"].open && days.devices["D"].open);
    w.found(24 * HOUR, "D");
    w.returned(24 * HOUR, "A");
    let next = w.cut(48 * HOUR);
    assert!(next.alarms.is_empty() && next.devices.is_empty());
    days.add(&next);
    assert!(!days.alarms["A"].open && !days.devices["D"].open);
    // a file says since when it is over; it has waited for longer
    w.alarms(48 * HOUR, [("A", false, Some(24 * HOUR))]);
    w.acknowledged(50 * HOUR, "A");
    assert_eq!(w.cut(72 * HOUR).alarms["A"].waited, 30 * HOUR);
}

#[test]
fn an_alarm_is_not_on_while_nobody_looks() {
    let mut w = watch(0);
    w.raised(0, "A");
    w.raised(0, "B");
    w.raised(0, "C");
    w.stop(HOUR);
    w.start(5 * HOUR);
    w.alarms(5 * HOUR, [("A", true, None), ("C", true, Some(0))]);
    w.removed(6 * HOUR, "C");
    let day = w.cut(7 * HOUR);
    let on = |id: &str| (day.alarms[id].on, day.alarms[id].open);
    assert_eq!(on("A"), (3 * HOUR, true));
    // it was over when the program came back
    assert_eq!(on("B"), (HOUR, false));
    assert_eq!(on("C"), (2 * HOUR, false));
}

#[test]
fn a_device_is_away_until_it_answers() {
    let mut w = watch(0);
    w.lost(HOUR, "10.0.0.1:502/1");
    w.found(2 * HOUR, "10.0.0.1:502/1");
    w.lost(3 * HOUR, "10.0.0.1:502/1");
    w.stop(4 * HOUR);
    // the new program has not said anything about it
    w.start(5 * HOUR);
    let day = w.cut(6 * HOUR);
    let wanted = Outage {
        lost: 2,
        away: 2 * HOUR,
        open: false,
    };
    assert_eq!(day.devices["10.0.0.1:502/1"], wanted);
    assert!(w.cut(7 * HOUR).devices.is_empty());
}

#[test]
fn another_plant_has_other_tags() {
    let mut w = watch(0);
    w.value(0, 0, Some(1.0));
    w.value(0, 2, Some(1.0));
    // P is the second one now, S is gone and Q is new
    let tags = [("Q", Some(Kind::Measure)), ("P", Some(Kind::Measure))];
    w.tags(HOUR, tags);
    w.value(2 * HOUR, 1, Some(3.0));
    let day = w.cut(3 * HOUR);
    assert_eq!(measure(&day).sum, 5.0 * HOUR as f64);
    assert_eq!(state(&day).seen(), HOUR);
    let next = w.cut(4 * HOUR);
    let names: Vec<&String> = next.tags.keys().collect();
    assert_eq!(names, ["P", "Q"]);
    w.value(5 * HOUR, 0, Some(7.0));
    w.value(5 * HOUR, 1, Some(4.0));
    let last = w.cut(6 * HOUR);
    assert_eq!(measure(&last).highest, at(4.0, 5 * HOUR));
}

#[test]
fn a_clock_that_was_set_back_counts_no_hour_twice() {
    let mut w = watch(0);
    w.value(0, 0, Some(1.0));
    w.value(2 * HOUR, 0, Some(2.0));
    w.value(HOUR, 0, Some(4.0));
    let day = w.cut(3 * HOUR);
    // the hour that came again belongs to what was there first
    assert_eq!(measure(&day).seen, 3 * HOUR);
    assert_eq!(measure(&day).sum, (2.0 + 4.0) * HOUR as f64);
    assert_eq!(measure(&day).highest, at(4.0, 2 * HOUR));
}

#[test]
fn days_on_which_the_clock_is_changed_have_their_own_length() {
    let clock = Clock {
        offset: 60,
        summer: true,
    };
    for (month, day, hours) in [(3, 28, 23), (3, 29, 24), (10, 31, 25)] {
        let day = day_number(2027, month, day);
        let (from, to) = (clock.start(day), clock.start(day + 1));
        let mut w = watch(from);
        w.value(from, 2, Some(1.0));
        let figures = w.cut(to);
        assert_eq!(state(&figures).seen(), hours * HOUR);
        assert_eq!(figures.known(figures.seen), 1.0);
    }
}

/// Numbers that look like chance and are the same each time.
struct Chance(u64);

impl Chance {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

/// Seconds in which everything is told; the days have 500 of them.
const SECONDS: i64 = 5_000;

/// What happens in a second.
fn step(w: &mut Watch, time: i64, what: u64, chance: &mut Chance) {
    match what {
        0..=3 => w.value(time, 0, Some(chance.below(50) as f64)),
        4..=5 => w.value(time, 2, Some(chance.below(3) as f64)),
        6 => w.value(time, 0, None),
        7 => w.raised(time, "A"),
        8 => w.returned(time, "A"),
        9 => w.acknowledged(time, "A"),
        10 => w.lost(time, "D"),
        11 => w.found(time, "D"),
        12 => w.stop(time),
        _ => {}
    }
}

#[test]
fn a_month_out_of_its_days_is_the_month() {
    for seed in 0..40 {
        let (mut whole, mut parts) = (watch(0), watch(0));
        let mut sum: Option<Figures> = None;
        let (mut a, mut b) = (Chance(seed), Chance(seed));
        // a look at every second: value, state, when somebody looked
        let (mut value, mut pump, mut looks) = (None, None, true);
        let (mut total, mut seen, mut ran, mut looked) = (0.0, 0, 0, 0);
        for second in 0..SECONDS {
            let time = second * 1000;
            if second > 0 && second % 500 == 0 {
                let day = parts.cut(time);
                match &mut sum {
                    Some(sum) => sum.add(&day),
                    None => sum = Some(day),
                }
            }
            let what = a.below(60);
            assert_eq!(what, b.below(60));
            let peek = Chance(a.0).below(if what < 4 { 50 } else { 3 });
            step(&mut whole, time, what, &mut a);
            step(&mut parts, time, what, &mut b);
            match what {
                0..=3 => value = Some(peek as f64),
                4..=5 => pump = Some(peek),
                6 => value = None,
                12 => (value, pump) = (None, None),
                _ => {}
            }
            looks = if what < 12 { true } else { looks && what != 12 };
            total += value.unwrap_or(0.0) * 1000.0;
            seen += if value.is_some() { 1000 } else { 0 };
            ran += if pump == Some(1) { 1000 } else { 0 };
            looked += if looks { 1000 } else { 0 };
        }
        let whole = whole.cut(SECONDS * 1000);
        let mut sum = sum.unwrap();
        sum.add(&parts.cut(SECONDS * 1000));
        assert_eq!(sum, whole, "{seed}");
        assert_eq!((measure(&whole).sum, measure(&whole).seen), (total, seen));
        let one = state(&whole).values.get(&1).map_or(0, |v| v.0);
        assert_eq!((one, whole.seen), (ran, looked));
    }
}
