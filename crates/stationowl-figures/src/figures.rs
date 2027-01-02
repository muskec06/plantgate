// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The numbers themselves. Those of days can be added up to those of a month.

use crate::Millis;
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

/// What a time was like.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Figures {
    pub from: Millis,
    pub to: Millis,
    /// How long somebody looked.
    pub seen: Millis,
    /// By the id of the tag; also those of which nothing was known.
    pub tags: BTreeMap<String, Of>,
    /// By the id of the alarm; only those of which there is something to tell.
    pub alarms: BTreeMap<String, Alarm>,
    /// By the place of the device; only those that did not answer.
    pub devices: BTreeMap<String, Outage>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Of {
    Measure(Measure),
    State(State),
}

/// A value and when it was there for the first time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Value {
    pub value: f64,
    pub time: Millis,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Measure {
    pub lowest: Option<Value>,
    pub highest: Option<Value>,
    /// Value times milliseconds, so that days can be added up.
    pub sum: f64,
    /// How long it was known.
    pub seen: Millis,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// For each value how long it was there and how often it came after another one.
    pub values: BTreeMap<i64, (Millis, u32)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Alarm {
    pub raised: u32,
    /// How long it was on while somebody looked.
    pub on: Millis,
    /// How often somebody acknowledged it, and how long it had waited for that: all together and
    /// the longest time. A wait belongs to the time in which it ended.
    pub acknowledged: u32,
    pub waited: Millis,
    pub longest: Millis,
    /// Whether it was on at the end.
    pub open: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outage {
    pub lost: u32,
    pub away: Millis,
    /// Whether it was away at the end.
    pub open: bool,
}

impl Figures {
    /// Puts those of the time that follows behind these.
    pub fn add(&mut self, next: &Figures) {
        self.to = next.to;
        self.seen += next.seen;
        for (id, of) in &next.tags {
            match self.tags.entry(id.clone()) {
                Entry::Vacant(place) => {
                    place.insert(of.clone());
                }
                Entry::Occupied(mut place) => match (place.get_mut(), of) {
                    (Of::Measure(a), Of::Measure(b)) => a.add(b),
                    (Of::State(a), Of::State(b)) => a.add(b),
                    // it became something else: what it is now counts
                    (a, b) => *a = b.clone(),
                },
            }
        }
        // what is not told of the next time had ended before it
        self.alarms.values_mut().for_each(|a| a.open = false);
        for (id, b) in &next.alarms {
            let a = self.alarms.entry(id.clone()).or_default();
            a.raised += b.raised;
            a.on += b.on;
            a.acknowledged += b.acknowledged;
            a.waited += b.waited;
            a.longest = a.longest.max(b.longest);
            a.open = b.open;
        }
        self.devices.values_mut().for_each(|d| d.open = false);
        for (id, b) in &next.devices {
            let a = self.devices.entry(id.clone()).or_default();
            a.lost += b.lost;
            a.away += b.away;
            a.open = b.open;
        }
    }

    /// How much of the time was seen, 0 to 1.
    pub fn known(&self, seen: Millis) -> f64 {
        match self.to - self.from {
            ..=0 => 0.0,
            length => seen as f64 / length as f64,
        }
    }
}

impl Measure {
    /// Over the time in which it was known.
    pub fn mean(&self) -> Option<f64> {
        (self.seen > 0).then_some(self.sum / self.seen as f64)
    }

    pub(crate) fn touch(&mut self, value: f64, time: Millis) {
        let new = Some(Value { value, time });
        if self.lowest.is_none_or(|old| value < old.value) {
            self.lowest = new;
        }
        if self.highest.is_none_or(|old| value > old.value) {
            self.highest = new;
        }
    }

    fn add(&mut self, next: &Measure) {
        for value in [next.lowest, next.highest].into_iter().flatten() {
            self.touch(value.value, value.time);
        }
        self.sum += next.sum;
        self.seen += next.seen;
    }
}

impl State {
    /// How long any value was known.
    pub fn seen(&self) -> Millis {
        self.values.values().map(|(time, _)| time).sum()
    }

    fn add(&mut self, next: &State) {
        for (value, (time, came)) in &next.values {
            let own = self.values.entry(*value).or_default();
            own.0 += time;
            own.1 += came;
        }
    }
}
