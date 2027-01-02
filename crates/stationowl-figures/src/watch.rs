// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Hears what happens and keeps count.

use crate::{Alarm, Figures, Measure, Millis, Of, Outage, State};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// What a tag is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Measure,
    State,
}

/// Something that goes on. What is before `counted` is counted or was not seen; a clock that is set
/// back does not count a time twice.
#[derive(Clone, Copy, Debug)]
struct Going {
    counted: Millis,
}

impl Going {
    /// How much there is up to a time, and from when.
    fn on(&mut self, time: Millis) -> (Millis, Millis) {
        let from = self.counted;
        self.counted = from.max(time);
        (from, self.counted - from)
    }
}

#[derive(Clone, Debug)]
struct Track {
    id: String,
    going: Going,
    /// The value now, where it is known.
    now: Option<f64>,
    /// The last one that was known.
    last: Option<f64>,
    of: Of,
}

impl Track {
    fn count(&mut self, time: Millis) {
        let (from, length) = self.going.on(time);
        let Some(value) = self.now.filter(|_| length > 0) else {
            return;
        };
        match &mut self.of {
            Of::Measure(m) => {
                m.touch(value, from);
                m.sum += value * length as f64;
                m.seen += length;
            }
            Of::State(s) => s.values.entry(value as i64).or_default().0 += length,
        }
    }

    fn set(&mut self, time: Millis, value: Option<f64>) {
        self.count(time);
        self.now = value.filter(|v| v.is_finite());
        let Some(value) = self.now else {
            return;
        };
        match &mut self.of {
            Of::Measure(m) => m.touch(value, self.going.counted),
            Of::State(s) => {
                let value = value.round();
                self.now = Some(value);
                if self.last.is_some_and(|last| last != value) {
                    s.values.entry(value as i64).or_default().1 += 1;
                }
            }
        }
        self.last = self.now;
    }
}

#[derive(Clone, Debug)]
struct Bell {
    going: Going,
    on: bool,
    /// Since when nobody has acknowledged it.
    waiting: Option<Millis>,
    figures: Alarm,
}

#[derive(Clone, Debug)]
struct Device {
    going: Going,
    away: bool,
    figures: Outage,
}

/// Is told in order of time what happens. Begin with [`start`](Watch::start).
#[derive(Clone, Debug)]
pub struct Watch {
    from: Millis,
    going: Going,
    awake: bool,
    seen: Millis,
    tracks: Vec<Track>,
    places: HashMap<String, usize>,
    /// Which track a tag has by its present position; none where nobody knows what it is.
    order: Vec<Option<usize>>,
    alarms: BTreeMap<String, Bell>,
    devices: BTreeMap<String, Device>,
}

impl Watch {
    pub fn new(from: Millis) -> Watch {
        Watch {
            from,
            going: Going { counted: from },
            awake: false,
            seen: 0,
            tracks: Vec::new(),
            places: HashMap::new(),
            order: Vec::new(),
            alarms: BTreeMap::new(),
            devices: BTreeMap::new(),
        }
    }

    /// The tags from now on, in the order in which their values come. Those that are no longer
    /// there are not known any more.
    pub fn tags<'a>(
        &mut self,
        time: Millis,
        tags: impl IntoIterator<Item = (&'a str, Option<Kind>)>,
    ) {
        self.wake(time);
        let order = tags.into_iter().map(|(id, kind)| {
            let of = match kind? {
                Kind::Measure => Of::Measure(Measure::default()),
                Kind::State => Of::State(State::default()),
            };
            let known = self.places.get(id).copied();
            let same = |t: &Track| std::mem::discriminant(&t.of) == std::mem::discriminant(&of);
            if let Some(i) = known.filter(|i| same(&self.tracks[*i])) {
                return Some(i);
            }
            let track = Track {
                id: id.to_string(),
                going: Going {
                    counted: self.going.counted,
                },
                now: None,
                last: None,
                of,
            };
            if let Some(i) = known {
                self.tracks[i] = track;
                return Some(i);
            }
            self.places.insert(id.to_string(), self.tracks.len());
            self.tracks.push(track);
            Some(self.tracks.len() - 1)
        });
        self.order = order.collect();
        let there: std::collections::HashSet<usize> =
            self.order.iter().flatten().copied().collect();
        for (i, track) in self.tracks.iter_mut().enumerate() {
            if !there.contains(&i) {
                track.set(time, None);
            }
        }
    }

    /// The value of a tag, by its position; `None` where it is not known.
    pub fn value(&mut self, time: Millis, place: usize, value: Option<f64>) {
        self.wake(time);
        if let Some(Some(track)) = self.order.get(place) {
            self.tracks[*track].set(time, value);
        }
    }

    /// The alarms that are not in their normal state, all of them: whether each is on, and since
    /// when it has waited for somebody.
    pub fn alarms<'a>(
        &mut self,
        time: Millis,
        all: impl IntoIterator<Item = (&'a str, bool, Option<Millis>)>,
    ) {
        self.wake(time);
        let mut before: BTreeSet<String> = self.alarms.keys().cloned().collect();
        for (id, on, waiting) in all {
            before.remove(id);
            let bell = self.bell(time, id);
            bell.on = on;
            // the first time since when it waits is the one to count from
            bell.waiting = waiting.map(|new| bell.waiting.map_or(new, |old| old.min(new)));
        }
        for id in &before {
            let bell = self.bell(time, id);
            (bell.on, bell.waiting) = (false, None);
        }
    }

    pub fn raised(&mut self, time: Millis, alarm: &str) {
        let bell = self.bell(time, alarm);
        bell.on = true;
        bell.figures.raised += 1;
        bell.waiting.get_or_insert(time);
    }

    pub fn returned(&mut self, time: Millis, alarm: &str) {
        self.bell(time, alarm).on = false;
    }

    pub fn acknowledged(&mut self, time: Millis, alarm: &str) {
        let bell = self.bell(time, alarm);
        bell.figures.acknowledged += 1;
        if let Some(since) = bell.waiting.take() {
            let waited = (time - since).max(0);
            bell.figures.waited += waited;
            bell.figures.longest = bell.figures.longest.max(waited);
        }
    }

    /// The plant has the alarm no longer.
    pub fn removed(&mut self, time: Millis, alarm: &str) {
        let bell = self.bell(time, alarm);
        (bell.on, bell.waiting) = (false, None);
    }

    /// A device does not answer.
    pub fn lost(&mut self, time: Millis, device: &str) {
        let device = self.device(time, device);
        device.away = true;
        device.figures.lost += 1;
    }

    pub fn found(&mut self, time: Millis, device: &str) {
        self.device(time, device).away = false;
    }

    /// Nobody looks from now on, until something is told again. No value is known until it comes.
    pub fn stop(&mut self, time: Millis) {
        self.count(time);
        self.awake = false;
        for track in &mut self.tracks {
            track.now = None;
        }
    }

    /// Another program looks now: it asks each device anew.
    pub fn start(&mut self, time: Millis) {
        self.wake(time);
        for device in self.devices.values_mut() {
            device.away = false;
        }
    }

    /// Ends a time and begins the next one. Tell everything before it first.
    pub fn cut(&mut self, time: Millis) -> Figures {
        if self.awake {
            self.count(time);
        }
        let mut out = Figures {
            from: self.from,
            to: time,
            seen: std::mem::take(&mut self.seen),
            ..Figures::default()
        };
        self.from = time;
        self.going.on(time);
        for track in &mut self.tracks {
            track.going.on(time);
            let empty = match track.of {
                Of::Measure(_) => Of::Measure(Measure::default()),
                Of::State(_) => Of::State(State::default()),
            };
            let of = std::mem::replace(&mut track.of, empty);
            out.tags.insert(track.id.clone(), of);
        }
        for (id, bell) in &mut self.alarms {
            bell.going.on(time);
            let mut figures = std::mem::take(&mut bell.figures);
            figures.open = bell.on;
            if figures != Alarm::default() {
                out.alarms.insert(id.clone(), figures);
            }
        }
        self.alarms.retain(|_, b| b.on || b.waiting.is_some());
        for (id, device) in &mut self.devices {
            device.going.on(time);
            let mut figures = std::mem::take(&mut device.figures);
            figures.open = device.away;
            if figures != Outage::default() {
                out.devices.insert(id.clone(), figures);
            }
        }
        self.devices.retain(|_, d| d.away);
        // a tag that the plant has no longer is not told of the next time
        let there: Vec<bool> = {
            let mut there = vec![false; self.tracks.len()];
            self.order.iter().flatten().for_each(|i| there[*i] = true);
            there
        };
        if there.contains(&false) {
            let mut moved = vec![None; there.len()];
            let mut kept = Vec::new();
            for (i, track) in std::mem::take(&mut self.tracks).into_iter().enumerate() {
                if there[i] {
                    moved[i] = Some(kept.len());
                    kept.push(track);
                }
            }
            self.places = kept
                .iter()
                .enumerate()
                .map(|(i, t): (usize, &Track)| (t.id.clone(), i))
                .collect();
            self.tracks = kept;
            for place in &mut self.order {
                *place = place.and_then(|i| moved[i]);
            }
        }
        out
    }

    /// Takes what goes on up to a time into the figures.
    fn count(&mut self, time: Millis) {
        if !self.awake {
            return;
        }
        self.seen += self.going.on(time).1;
        self.tracks.iter_mut().for_each(|t| t.count(time));
        for bell in self.alarms.values_mut() {
            let length = bell.going.on(time).1;
            bell.figures.on += if bell.on { length } else { 0 };
        }
        for device in self.devices.values_mut() {
            let length = device.going.on(time).1;
            device.figures.away += if device.away { length } else { 0 };
        }
    }

    /// What was not seen is passed over.
    fn wake(&mut self, time: Millis) {
        if self.awake {
            return;
        }
        self.awake = true;
        self.going.on(time);
        self.alarms.values_mut().for_each(|b| _ = b.going.on(time));
        self.devices.values_mut().for_each(|d| _ = d.going.on(time));
    }

    /// An alarm, counted up to a time.
    fn bell(&mut self, time: Millis, id: &str) -> &mut Bell {
        self.wake(time);
        let going = Going {
            counted: self.from.max(time),
        };
        let bell = self.alarms.entry(id.to_string()).or_insert(Bell {
            going,
            on: false,
            waiting: None,
            figures: Alarm::default(),
        });
        let length = bell.going.on(time).1;
        bell.figures.on += if bell.on { length } else { 0 };
        bell
    }

    fn device(&mut self, time: Millis, id: &str) -> &mut Device {
        self.wake(time);
        let going = Going {
            counted: self.from.max(time),
        };
        let device = self.devices.entry(id.to_string()).or_insert(Device {
            going,
            away: false,
            figures: Outage::default(),
        });
        let length = device.going.on(time).1;
        device.figures.away += if device.away { length } else { 0 };
        device
    }
}
