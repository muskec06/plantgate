// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Amounts against what comes out by hand.

use stationowl_energy::{Amount, Gap, Limits, Meter, Millis, SLOT, share, slot, sum};

const SECOND: Millis = 1000;
const MINUTE: Millis = 60 * SECOND;
const HOUR: Millis = 60 * MINUTE;
/// 2027-01-04 00:00 UTC.
const START: Millis = 1_798_977_600_000;
const LIMITS: Limits = Limits {
    most: Some(100.0),
    step: 0.1,
};

fn counter() -> Meter {
    Meter::counter(LIMITS, 5 * MINUTE)
}

/// Minutes after the start with a value, and everything that came of them.
fn run(mut meter: Meter, readings: &[(f64, Option<f64>)]) -> Vec<(Millis, Amount)> {
    for (minute, value) in readings {
        meter.read(START + (minute * MINUTE as f64) as Millis, *value);
    }
    meter.take(Millis::MAX)
}

#[track_caller]
fn near(is: f64, wanted: f64) {
    assert!((is - wanted).abs() < 1e-9, "{is}, not {wanted}");
}

/// A reading in each minute from one to another, at this power from this value.
fn minutes(from: u32, to: u32, value: f64, power: f64) -> Vec<(f64, Option<f64>)> {
    (from..=to)
        .map(|m| {
            (
                f64::from(m),
                Some(value + power * f64::from(m - from) / 60.0),
            )
        })
        .collect()
}

#[test]
fn a_counter_gives_what_it_went_on_by_in_each_quarter() {
    // 60 kW for 40 minutes, from ten past
    let slots = run(counter(), &minutes(10, 50, 5000.0, 60.0));
    let wanted = [(0, 5.0, 5), (1, 15.0, 15), (2, 15.0, 15), (3, 5.0, 5)];
    assert_eq!(slots.len(), 4);
    for ((time, amount), (n, forward, seen)) in slots.iter().zip(wanted) {
        assert_eq!(*time, START + n * SLOT);
        near(amount.forward, forward);
        assert_eq!((amount.seen, amount.restarts), (seen * MINUTE, 0));
        assert_eq!((amount.back, amount.gap), (0.0, None));
    }
    let hour = sum(&slots, START, START + HOUR);
    near(hour.forward, 40.0);
    near(hour.known(), 40.0 / 60.0);
    near(sum(&slots, START + SLOT, START + 2 * SLOT).forward, 15.0);
    assert_eq!(sum(&slots, START, START).known(), 0.0);
}

#[test]
fn an_interval_over_the_border_is_divided() {
    let readings = [(13.0, Some(100.0)), (17.0, Some(104.0))];
    let slots = run(counter(), &readings);
    near(slots[0].1.forward, 2.0);
    near(slots[1].1.forward, 2.0);
}

#[test]
fn power_is_added_up_in_both_directions() {
    let readings = [
        (0.0, Some(60.0)),
        (4.0, Some(-30.0)),
        (8.0, Some(0.0)),
        (12.0, Some(120.0)),
        (16.0, None),
        (20.0, Some(600.0)),
        (21.0, None),
    ];
    let slots = run(Meter::power(5 * MINUTE), &readings);
    near(slots[0].1.forward, 4.0 + 6.0);
    near(slots[0].1.back, 2.0);
    assert_eq!(slots[0].1.seen, 15 * MINUTE);
    // one minute of 120 kW, four of nothing known, one of 600 kW
    near(slots[1].1.forward, 2.0 + 10.0);
    assert_eq!(slots[1].1.seen, 2 * MINUTE);
    assert_eq!(slots[1].1.gap, None);
}

#[test]
fn nobody_invents_what_a_power_was_in_a_gap() {
    let readings = [(0.0, Some(60.0)), (30.0, Some(60.0)), (31.0, Some(60.0))];
    let slots = run(Meter::power(5 * MINUTE), &readings);
    assert_eq!(slots.len(), 1);
    near(slots[0].1.forward, 1.0);
    let day = sum(&slots, START, START + HOUR);
    near(day.known(), 1.0 / 60.0);
}

#[test]
fn a_counter_knows_what_went_through_in_a_gap_but_not_when() {
    let mut readings = minutes(0, 10, 1000.0, 60.0);
    readings.push((11.0, None));
    readings.push((12.0, None));
    // 50 kWh later somebody answers again
    readings.extend(minutes(75, 80, 1060.0, 60.0));
    let slots = run(counter(), &readings);
    near(slots[0].1.forward, 10.0);
    assert_eq!(slots[0].1.seen, 11 * MINUTE);
    let (time, last) = slots[1];
    assert_eq!(time, START + 5 * SLOT);
    near(last.forward, 5.0);
    let gap = last.gap.unwrap();
    assert_eq!(gap.since, START + 11 * MINUTE);
    near(gap.forward, 50.0);
    // for the whole time it does not matter when
    let whole = sum(&slots, START, START + 2 * HOUR);
    near(whole.forward, 65.0);
    near(whole.unsure, 0.0);
    // for the second hour it does
    let second = sum(&slots, START + HOUR, START + 2 * HOUR);
    near(second.forward, 5.0);
    near(second.unsure, 50.0);
}

#[test]
fn a_gap_inside_a_quarter_hides_nothing_but_the_time() {
    let readings = [
        (1.0, Some(10.0)),
        (2.0, None),
        (9.0, Some(14.0)),
        (10.0, Some(15.0)),
    ];
    let slots = run(counter(), &readings);
    near(slots[0].1.forward, 5.0);
    assert_eq!((slots[0].1.gap, slots[0].1.seen), (None, 2 * MINUTE));
}

#[test]
fn a_new_beginning_is_told_and_gives_no_amount() {
    // another device that begins with 3 kWh
    let mut readings = minutes(0, 5, 1000.0, 60.0);
    readings.extend(minutes(6, 14, 3.0, 60.0));
    let slots = run(counter(), &readings);
    near(slots[0].1.forward, 5.0 + 8.0);
    assert_eq!(slots[0].1.restarts, 1);
    // and one that stands higher: 100 kW cannot be 8,000 kWh in a minute
    let mut readings = minutes(0, 5, 1000.0, 60.0);
    readings.extend(minutes(6, 14, 9000.0, 60.0));
    // much later the old value would be within reach, and is not taken
    readings.extend(minutes(6000, 6005, 9100.0, 60.0));
    let slots = run(counter(), &readings);
    let total = sum(&slots, START, START + 200 * HOUR);
    near(total.forward, 5.0 + 8.0 + (9100.0 - 9008.0) + 5.0);
    assert_eq!(total.restarts, 1);
    // nor when one wrong reading comes then
    readings.extend([(6006.0, Some(0.0)), (6007.0, Some(9107.0))]);
    let slots = run(counter(), &readings);
    let total = sum(&slots, START, START + 200 * HOUR);
    near(total.forward, 5.0 + 8.0 + (9107.0 - 9008.0));
    assert_eq!(total.restarts, 2);
}

#[test]
fn one_wrong_reading_costs_nothing() {
    for wrong in [0.0, 4_000_000.0] {
        for limits in [
            LIMITS,
            Limits {
                most: None,
                ..LIMITS
            },
        ] {
            if wrong > 0.0 && limits.most.is_none() {
                continue;
            }
            let mut readings = minutes(0, 14, 1000.0, 60.0);
            readings[7].1 = Some(wrong);
            readings[8].1 = Some(wrong);
            let slots = run(Meter::counter(limits, 5 * MINUTE), &readings);
            near(slots[0].1.forward, 14.0);
            assert_eq!(slots[0].1.restarts, 1, "it is still told");
        }
    }
}

#[test]
fn a_counter_with_large_steps_is_no_new_beginning() {
    // 1 MWh at a time, every ten hours at 100 kW, read each minute
    let limits = Limits {
        most: Some(100.0),
        step: 0.0,
    };
    let mut meter = Meter::counter(limits, 5 * MINUTE);
    for minute in 0..3000 {
        let value = f64::from(minute / 600) * 1000.0;
        meter.read(START + Millis::from(minute) * MINUTE, Some(value));
    }
    let total = sum(&meter.take(Millis::MAX), START, START + 50 * HOUR);
    near(total.forward, 4000.0);
    assert_eq!(total.restarts, 0);
    // the first step can come at once
    let limits = Limits {
        step: 1000.0,
        ..limits
    };
    let slots = run(
        Meter::counter(limits, 5 * MINUTE),
        &[(0.0, Some(0.0)), (1.0, Some(1000.0))],
    );
    near(slots[0].1.forward, 1000.0);
}

#[test]
fn the_last_digit_of_a_float_is_no_new_beginning() {
    let values = [12_345_678.0, 12_345_677.0, 12_345_679.0].map(|v: f64| f64::from(v as f32));
    let readings = [0, 1, 2].map(|i| (f64::from(i), Some(values[i as usize])));
    let slots = run(counter(), &readings);
    assert_eq!(slots[0].1.restarts, 0);
    assert!(slots[0].1.forward <= 2.0);
}

#[test]
fn a_clock_that_is_set_back_counts_nothing_twice() {
    let mut readings = minutes(0, 40, 1000.0, 60.0);
    // ten minutes back, and the counter goes on
    readings.extend(minutes(31, 50, 1041.0, 60.0));
    let total = sum(&run(counter(), &readings), START, START + HOUR);
    near(total.forward, 60.0);
    assert_eq!(total.restarts, 0);
    let power: Vec<_> = readings.iter().map(|(m, _)| (*m, Some(60.0))).collect();
    let total = sum(&run(Meter::power(5 * MINUTE), &power), START, START + HOUR);
    near(total.forward, 40.0 + 19.0);
}

#[test]
fn what_is_no_number_is_not_known() {
    for nothing in [f64::NAN, f64::INFINITY] {
        let readings = [(0.0, Some(60.0)), (1.0, Some(nothing)), (2.0, Some(60.0))];
        let slots = run(Meter::power(5 * MINUTE), &readings);
        near(slots[0].1.forward, 1.0);
        assert_eq!(slots[0].1.seen, MINUTE);
    }
}

#[test]
fn slots_are_given_away_when_they_are_over_and_parts_are_added() {
    let mut meter = counter();
    assert_eq!(meter.take(START), []);
    for (minute, value) in minutes(0, 20, 0.0, 60.0) {
        meter.read(START + minute as Millis * MINUTE, value);
    }
    assert_eq!(meter.take(START + SLOT - 1), []);
    let first = meter.take(START + 20 * MINUTE);
    assert_eq!(first.len(), 1);
    let rest = meter.take(START + 2 * SLOT);
    near(rest[0].1.forward, 5.0);
    let mut both = Amount {
        gap: Some(Gap {
            since: 7,
            forward: 1.0,
        }),
        ..first[0].1
    };
    both.add(&Amount {
        gap: Some(Gap {
            since: 5,
            forward: 2.0,
        }),
        back: 3.0,
        restarts: 1,
        ..rest[0].1
    });
    near(both.forward, 20.0);
    assert_eq!((both.back, both.restarts, both.seen), (3.0, 1, 20 * MINUTE));
    assert_eq!(
        both.gap,
        Some(Gap {
            since: 5,
            forward: 3.0
        })
    );
}

#[test]
fn slots_begin_at_quarters_and_a_share_needs_something_active() {
    assert_eq!(slot(START + SLOT - 1), START);
    assert_eq!(slot(-1), -SLOT);
    assert_eq!(share(200.0, 50.0), Some(0.25));
    assert_eq!(share(0.0, 50.0), None);
}

/// However the readings lie, the quarters together give what the counter went on by.
#[test]
fn nothing_is_lost_between_the_quarters() {
    let mut random = 7u64;
    let mut next = |most: u64| {
        random = random
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (random >> 33) % most
    };
    for _ in 0..200 {
        let mut meter = counter();
        let (mut time, mut value) = (START + next(900_000) as Millis, 500.0);
        let (begin, mut slots) = (value, Vec::new());
        meter.read(time, Some(value));
        for _ in 0..200 {
            let length = 1 + next(1_200_000) as Millis;
            time += length;
            value += 90.0 * length as f64 / HOUR as f64;
            let known = next(4) > 0;
            meter.read(time, known.then_some(value));
            slots.extend(meter.take(time));
        }
        meter.read(time + 1, Some(value));
        slots.extend(meter.take(Millis::MAX));
        let total = sum(&slots, 0, Millis::MAX);
        assert!((total.forward - (value - begin)).abs() < 1e-6);
        assert!(total.restarts == 0 && slots.iter().all(|(_, a)| a.seen <= SLOT));
    }
}
