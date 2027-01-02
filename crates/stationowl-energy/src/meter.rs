// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Readings in, slots out.

use crate::{Amount, Gap, Millis, SLOT, slot};
use std::collections::BTreeMap;

const HOUR: f64 = 3_600_000.0;
/// A counter may go faster than the power it is thought to have at most: who refuses too much
/// loses energy that was really there. Another device is off by far more.
const MARGIN: f64 = 4.0;
/// Of a counter that comes as a float of 32 bits, the last digits come and go.
const FLOAT: f64 = 2.5e-7;

/// What a counter can do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// kW. `None` where nobody knows; then only a step back is a new beginning, and one wrong high
    /// reading counts.
    pub most: Option<f64>,
    /// The smallest step of the counter, in kWh.
    pub step: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    time: Millis,
    value: f64,
}

#[derive(Clone, Copy, Debug)]
struct Counter {
    limits: Limits,
    /// When it stood differently for the last time: one with large steps moves seldom.
    moved: Millis,
    /// Where it stood before a step that cannot be. It may come back: then that was no new
    /// beginning but one wrong reading.
    before: Option<Point>,
}

/// What a meter knows, so that another one can go on after it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    /// Time and value, in kW or kWh.
    pub last: Option<(Millis, f64)>,
    /// Whether the value held until now. Not so for one that comes from a disk.
    pub good: bool,
    pub moved: Millis,
    pub before: Option<(Millis, f64)>,
    /// What was not taken yet.
    pub slots: Vec<(Millis, Amount)>,
}

/// One counter or one power. A value holds until the next one is told.
#[derive(Clone, Debug)]
pub struct Meter {
    counter: Option<Counter>,
    /// Longer than this without a word, and nobody has seen what was.
    longest: Millis,
    last: Option<Point>,
    /// Whether the last value still holds.
    good: bool,
    slots: BTreeMap<Millis, Amount>,
}

impl Meter {
    /// Of a counter in kWh. Without a reading for longer than `longest` there is a gap.
    pub fn counter(limits: Limits, longest: Millis) -> Meter {
        Meter {
            counter: Some(Counter {
                limits,
                moved: 0,
                before: None,
            }),
            ..Meter::power(longest)
        }
    }

    /// Of a power in kW, added up.
    pub fn power(longest: Millis) -> Meter {
        Meter {
            counter: None,
            longest,
            last: None,
            good: false,
            slots: BTreeMap::new(),
        }
    }

    pub fn save(&self) -> Saved {
        let pair = |p: Point| (p.time, p.value);
        Saved {
            last: self.last.map(pair),
            good: self.good,
            moved: self.counter.map_or(0, |c| c.moved),
            before: self.counter.and_then(|c| c.before).map(pair),
            slots: self.slots.iter().map(|(time, a)| (*time, *a)).collect(),
        }
    }

    /// Goes on where another one ended.
    pub fn go_on(mut self, saved: &Saved) -> Meter {
        let point = |(time, value): (Millis, f64)| Point { time, value };
        self.last = saved.last.map(point);
        self.good = saved.good;
        self.slots = saved.slots.iter().copied().collect();
        if let Some(counter) = &mut self.counter {
            counter.moved = saved.moved;
            counter.before = saved.before.map(point);
        }
        self
    }

    /// From this time on the value is this, or not known.
    pub fn read(&mut self, time: Millis, value: Option<f64>) {
        let value = value.filter(|v| v.is_finite());
        let Some(last) = self.last else {
            self.begin(time, value);
            return;
        };
        let seen = self.good && time - last.time <= self.longest;
        if seen {
            self.spread(last.time, time, |amount, part| amount.seen += part);
        }
        match (&mut self.counter, value) {
            (Some(counter), Some(value)) => match counter.step(last, Point { time, value }) {
                Some(more) if seen && time > last.time => {
                    let each = more / (time - last.time) as f64;
                    self.spread(last.time, time, |a, part| a.forward += each * part as f64);
                }
                Some(more) => self.gap(last.time, time, more),
                None => self.at(time).restarts += 1,
            },
            (None, _) if seen => {
                let each = last.value / HOUR;
                self.spread(last.time, time, |amount, part| {
                    let went = each * part as f64;
                    match went < 0.0 {
                        true => amount.back -= went,
                        false => amount.forward += went,
                    }
                });
            }
            _ => {}
        }
        self.good = value.is_some();
        match value {
            Some(value) => self.last = Some(Point { time, value }),
            // the old value held until now
            None if seen => self.last = Some(Point { time, ..last }),
            None => {}
        }
    }

    fn begin(&mut self, time: Millis, value: Option<f64>) {
        self.last = value.map(|value| Point { time, value });
        self.good = value.is_some();
        if let Some(counter) = &mut self.counter {
            counter.moved = time;
        }
    }

    fn at(&mut self, time: Millis) -> &mut Amount {
        self.slots.entry(slot(time)).or_default()
    }

    /// Every slot between two times gets its part.
    fn spread(&mut self, from: Millis, to: Millis, mut give: impl FnMut(&mut Amount, Millis)) {
        let mut start = from;
        while start < to {
            let end = (slot(start) + SLOT).min(to);
            give(self.at(start), end - start);
            start = end;
        }
    }

    fn gap(&mut self, since: Millis, time: Millis, forward: f64) {
        // in one slot it does not matter when; and a clock that was set back tells nothing
        let inside = slot(since) >= slot(time);
        let amount = self.at(time);
        match inside {
            true => amount.forward += forward,
            false if forward > 0.0 => amount.add(&Amount {
                gap: Some(Gap { since, forward }),
                ..Amount::default()
            }),
            false => {}
        }
    }

    /// The slots that ended at `time` or before, oldest first; they are given away. After a clock
    /// was set back a slot can come a second time: it is a further part of it.
    pub fn take(&mut self, time: Millis) -> Vec<(Millis, Amount)> {
        let open = self.slots.split_off(&slot(time));
        let done = std::mem::replace(&mut self.slots, open);
        done.into_iter().collect()
    }
}

impl Counter {
    /// What went through since `from`, or `None` if the counter cannot have gone that way.
    fn went(&self, from: Point, since: Millis, to: Point) -> Option<f64> {
        let noise = from.value.abs() * FLOAT;
        let more = to.value - from.value;
        if more < 0.0 {
            return (-more <= noise).then_some(0.0);
        }
        if to.time < since {
            // the clock was set back: nobody knows how long it was
            return Some(more);
        }
        let hours = (to.time - since) as f64 / HOUR;
        let limit = |most: f64| most * MARGIN * hours + self.limits.step + noise;
        (self.limits.most.is_none_or(|most| more <= limit(most))).then_some(more)
    }

    fn step(&mut self, last: Point, now: Point) -> Option<f64> {
        let went = self.went(last, self.moved, now);
        if now.value != last.value {
            self.moved = now.time;
        }
        if let Some(before) = self.before {
            let back = self.went(before, before.time, now);
            // a counter that began anew and passes the old one some day loses one step here
            let returned = last.value < before.value && now.value >= before.value;
            if back.is_some() && (returned || went.is_none()) {
                self.before = None;
                return back;
            }
            if went.is_some_and(|more| more > 0.0) && last.value > before.value {
                // it goes on from there, so it was no wrong reading
                self.before = None;
            }
        }
        if went.is_none() {
            self.before = self.before.or(Some(last));
        }
        went
    }
}
