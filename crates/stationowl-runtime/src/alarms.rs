// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Alarms with a memory: raised, acknowledged, returned, shelved (D-014). Time comes from
//! outside, so a simulated hour needs no clock.

use crate::Millis;
use crate::store::{Quality, Reading};
use stationowl_core::model::{Id, Op, Plant, Tag};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Longest time an alarm can be shelved in one go: a shift and a bit. Nobody shall forget one.
pub const LONGEST_SHELF: Millis = 24 * 3_600_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlarmState {
    #[default]
    Normal,
    /// The condition holds and nobody has acknowledged it.
    Active,
    /// The condition holds; somebody knows.
    Acknowledged,
    /// The condition is over, but nobody has acknowledged that it was there.
    Returned,
}

impl AlarmState {
    pub fn word(self) -> &'static str {
        match self {
            AlarmState::Normal => "normal",
            AlarmState::Active => "active",
            AlarmState::Acknowledged => "acknowledged",
            AlarmState::Returned => "returned",
        }
    }

    /// Whether the condition holds.
    pub fn is_on(self) -> bool {
        matches!(self, AlarmState::Active | AlarmState::Acknowledged)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Status {
    pub state: AlarmState,
    /// When the state last changed; 0 for never.
    pub since: Millis,
    /// Still watched and recorded, but it does not call for attention until then.
    pub shelved_until: Option<Millis>,
    /// False while the value is bad or offline: the state is the last one known.
    pub known: bool,
    /// Since when the condition holds without a break, while the delay runs.
    pending: Option<Millis>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Subject {
    /// Position in `Plant::alarms`.
    Alarm(usize),
    /// A device address and a station; a broker and 0.
    Station(String, u32),
    /// Somebody at the door; `?` for a name that nobody has.
    Person(String),
    /// What has to be done on an equipment, by its id.
    Service(String),
}

/// `10.0.0.5:502/1`; a broker is one device without stations.
pub(crate) fn place(device: &str, station: u32) -> String {
    match station {
        0 => device.to_string(),
        n => format!("{device}/{n}"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Raised,
    Returned,
    Acknowledged,
    Shelved {
        until: Millis,
    },
    Unshelved,
    /// The plant has it no longer.
    Removed,
    /// Of a station: it does not answer.
    Lost,
    /// Of a station: it answers again.
    Found,
    /// Of a person, as the ones below.
    SignedIn,
    SignedOut,
    /// A wrong password.
    Refused,
    /// Of a person: a changed plant runs now; the value is its revision.
    Applied,
    /// Of a service: somebody wrote down that it was done; the value is the number of the entry.
    Served,
    /// Of a service: the entry with this number was wrong.
    TakenBack,
}

impl Change {
    pub fn word(self) -> &'static str {
        match self {
            Change::Raised => "raised",
            Change::Returned => "returned",
            Change::Acknowledged => "acknowledged",
            Change::Shelved { .. } => "shelved",
            Change::Unshelved => "unshelved",
            Change::Lost => "lost",
            Change::Found => "found",
            Change::SignedIn => "signed_in",
            Change::SignedOut => "signed_out",
            Change::Refused => "refused",
            Change::Removed => "removed",
            Change::Applied => "applied",
            Change::Served => "served",
            Change::TakenBack => "taken_back",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub time: Millis,
    pub subject: Subject,
    pub change: Change,
    /// The raw value of the tag, where one caused the change.
    pub value: Option<f64>,
    /// Who did it, where somebody did.
    pub by: Option<String>,
}

/// Why something cannot be done with an alarm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unknown,
    NothingToAcknowledge,
    /// In the past or too far ahead.
    WrongTime,
    NotShelved,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Refusal::Unknown => "there is no such alarm",
            Refusal::NothingToAcknowledge => "there is nothing to acknowledge",
            Refusal::WrongTime => "an alarm can be shelved for up to 24 hours",
            Refusal::NotShelved => "the alarm is not shelved",
        })
    }
}

#[derive(Clone, Debug)]
struct Station {
    subject: Subject,
    /// Positions of its tags.
    tags: Vec<usize>,
    lost: bool,
}

#[derive(Clone, Debug)]
pub struct Engine {
    plant: Plant,
    /// Position of the tag of each alarm.
    tags: Vec<usize>,
    status: Vec<Status>,
    stations: Vec<Station>,
}

impl Engine {
    pub fn new(plant: &Plant) -> Engine {
        let places: BTreeMap<&Id, usize> = plant
            .tags
            .iter()
            .enumerate()
            .map(|(i, t)| (t.id(), i))
            .collect();
        let mut stations: BTreeMap<(&str, u32), Vec<usize>> = BTreeMap::new();
        for source in &plant.sources {
            if let Some(place) = places.get(&source.tag) {
                // a broker has no stations; everything it tells is one
                let station = source.register().map_or(0, |r| r.station);
                let key = (source.device.as_str(), station);
                stations.entry(key).or_default().push(*place);
            }
        }
        let stations = stations
            .into_iter()
            .map(|((device, station), tags)| Station {
                subject: Subject::Station(device.to_string(), station),
                tags,
                lost: false,
            });
        // the resolver lets no alarm through without its tag
        let tags = plant
            .alarms
            .iter()
            .map(|a| places.get(&a.tag).copied().unwrap_or(usize::MAX));
        Engine {
            tags: tags.collect(),
            status: vec![Status::default(); plant.alarms.len()],
            stations: stations.collect(),
            plant: plant.clone(),
        }
    }

    /// The engine of a changed plant, which goes on where this one is: states, shelving, and a
    /// delay that runs, where its alarm is still the same.
    pub fn go_on(&self, plant: &Plant) -> Engine {
        let mut out = Engine::new(plant);
        let old: BTreeMap<&Id, usize> = (self.plant.alarms.iter().zip(0..))
            .map(|(a, i)| (&a.id, i))
            .collect();
        for (alarm, status) in plant.alarms.iter().zip(&mut out.status) {
            if let Some(&i) = old.get(&alarm.id) {
                *status = self.status[i];
                let was = &self.plant.alarms[i];
                let same =
                    (&was.op, &was.limit, was.delay) == (&alarm.op, &alarm.limit, alarm.delay);
                if !same {
                    status.pending = None;
                }
            }
        }
        for station in &mut out.stations {
            let same = |s: &&Station| s.subject == station.subject;
            station.lost = self.stations.iter().find(same).is_some_and(|s| s.lost);
        }
        out
    }

    /// Alarms that called for somebody, or were shelved, and are not in the changed plant.
    pub fn missed(&self, plant: &Plant, time: Millis) -> Vec<Event> {
        let there: BTreeSet<&Id> = plant.alarms.iter().map(|a| &a.id).collect();
        let quiet = |s: &Status| s.state == AlarmState::Normal && s.shelved_until.is_none();
        let all = self.plant.alarms.iter().zip(&self.status).enumerate();
        all.filter(|(_, (alarm, status))| !quiet(status) && !there.contains(&alarm.id))
            .map(|(i, _)| Event {
                time,
                subject: Subject::Alarm(i),
                change: Change::Removed,
                value: None,
                by: None,
            })
            .collect()
    }

    /// The status of each alarm, in the order of `Plant::alarms`.
    pub fn status(&self) -> &[Status] {
        &self.status
    }

    /// Looks at all values at one moment and says what has changed: stations first, then alarms
    /// in the order of the plant. `readings` are in the order of `Plant::tags`.
    pub fn evaluate(&mut self, readings: &[Reading], time: Millis) -> Vec<Event> {
        let mut out = Vec::new();
        let event = |subject: Subject, change, value| Event {
            time,
            subject,
            change,
            value,
            by: None,
        };
        for station in &mut self.stations {
            let mut qualities = station
                .tags
                .iter()
                .filter_map(|t| readings.get(*t))
                .map(|r| r.quality);
            let lost = match station.lost {
                false => qualities.all(|q| q == Quality::Offline) && !station.tags.is_empty(),
                true => !qualities.any(|q| matches!(q, Quality::Good | Quality::Bad)),
            };
            if lost != station.lost {
                station.lost = lost;
                let change = if lost { Change::Lost } else { Change::Found };
                out.push(event(station.subject.clone(), change, None));
            }
        }
        for (i, status) in self.status.iter_mut().enumerate() {
            if status.shelved_until.is_some_and(|until| time >= until) {
                status.shelved_until = None;
                out.push(event(Subject::Alarm(i), Change::Unshelved, None));
            }
            let reading = readings.get(self.tags[i]).copied().unwrap_or_default();
            let alarm = &self.plant.alarms[i];
            let (Some(raw), Some(tag)) = (reading.good(), self.plant.tags.get(self.tags[i])) else {
                // neither raised nor returned by a value nobody knows; a delay starts again
                status.known = false;
                status.pending = None;
                continue;
            };
            status.known = true;
            if status.state.is_on() {
                // it returns only when the value is back by the deadband
                let deadband = alarm.deadband.unwrap_or(0.0);
                let eased = match alarm.op {
                    Op::Lt | Op::Le => raw - deadband,
                    Op::Gt | Op::Ge => raw + deadband,
                    Op::Eq | Op::Ne => raw,
                };
                if !alarm.is_met(tag, eased) {
                    status.returned(time);
                    out.push(event(Subject::Alarm(i), Change::Returned, Some(raw)));
                }
            } else if alarm.is_met(tag, raw) {
                // a clock that was set back starts the delay again instead of stretching it
                let since = status.pending.filter(|s| *s <= time).unwrap_or(time);
                status.pending = Some(since);
                let delay = (alarm.delay.unwrap_or(0.0) * 1000.0).round() as Millis;
                if time - since >= delay {
                    status.raised(time);
                    out.push(event(Subject::Alarm(i), Change::Raised, Some(raw)));
                }
            } else {
                status.pending = None;
            }
        }
        out
    }

    fn find(&self, alarm: &Id) -> Result<usize, Refusal> {
        self.plant
            .alarms
            .iter()
            .position(|a| a.id == *alarm)
            .ok_or(Refusal::Unknown)
    }

    /// Somebody has seen it.
    pub fn acknowledge(&mut self, alarm: &Id, by: &str, time: Millis) -> Result<Event, Refusal> {
        let i = self.find(alarm)?;
        if !matches!(
            self.status[i].state,
            AlarmState::Active | AlarmState::Returned
        ) {
            return Err(Refusal::NothingToAcknowledge);
        }
        Ok(self.act(i, Change::Acknowledged, by, time))
    }

    /// Silences an alarm for a while; it is still watched.
    pub fn shelve(
        &mut self,
        alarm: &Id,
        until: Millis,
        by: &str,
        time: Millis,
    ) -> Result<Event, Refusal> {
        let i = self.find(alarm)?;
        if until <= time || until - time > LONGEST_SHELF {
            return Err(Refusal::WrongTime);
        }
        Ok(self.act(i, Change::Shelved { until }, by, time))
    }

    pub fn unshelve(&mut self, alarm: &Id, by: &str, time: Millis) -> Result<Event, Refusal> {
        let i = self.find(alarm)?;
        if self.status[i].shelved_until.is_none() {
            return Err(Refusal::NotShelved);
        }
        Ok(self.act(i, Change::Unshelved, by, time))
    }

    fn act(&mut self, i: usize, change: Change, by: &str, time: Millis) -> Event {
        let subject = Subject::Alarm(i);
        let event = Event {
            time,
            subject,
            change,
            value: None,
            by: Some(by.to_string()),
        };
        self.replay(&event);
        event
    }

    /// Every alarm is normal, as at the beginning.
    pub(crate) fn forget(&mut self) {
        self.status.fill(Status::default());
    }

    /// Takes over a recorded state; an alarm that the plant no longer has is left out.
    pub(crate) fn restore(
        &mut self,
        alarm: &Id,
        state: AlarmState,
        since: Millis,
        shelved: Option<Millis>,
    ) {
        if let Ok(i) = self.find(alarm) {
            self.status[i] = Status {
                state,
                since,
                shelved_until: shelved,
                ..Status::default()
            };
        }
    }

    /// Takes over a recorded event, to continue after a restart where it stopped.
    pub fn replay(&mut self, event: &Event) {
        match &event.subject {
            Subject::Alarm(i) => {
                let Some(status) = self.status.get_mut(*i) else {
                    return;
                };
                match event.change {
                    Change::Raised => status.raised(event.time),
                    Change::Returned => status.returned(event.time),
                    Change::Acknowledged => {
                        status.state = match status.state {
                            AlarmState::Active | AlarmState::Acknowledged => {
                                AlarmState::Acknowledged
                            }
                            AlarmState::Returned | AlarmState::Normal => AlarmState::Normal,
                        };
                        status.since = event.time;
                    }
                    Change::Shelved { until } => status.shelved_until = Some(until),
                    Change::Unshelved => status.shelved_until = None,
                    // not of an alarm
                    _ => {}
                }
            }
            subject @ Subject::Station(..) => {
                for station in self.stations.iter_mut().filter(|s| s.subject == *subject) {
                    station.lost = event.change == Change::Lost;
                }
            }
            Subject::Person(_) | Subject::Service(_) => {}
        }
    }

    /// One line about an event, without its time.
    pub fn describe(&self, event: &Event) -> String {
        let by = event
            .by
            .as_ref()
            .map_or(String::new(), |by| format!(" by {by}"));
        let change = event.change.word();
        match &event.subject {
            Subject::Station(device, station) => {
                format!("{} {change}{by}", place(device, *station))
            }
            Subject::Person(name) => format!("{name} {change}"),
            Subject::Service(id) => format!("{id} {change}{by}"),
            Subject::Alarm(i) => {
                let Some(alarm) = self.plant.alarms.get(*i) else {
                    return change.to_string();
                };
                let shown = event.value.zip(self.plant.tags.get(self.tags[*i]));
                let value = shown.map_or(String::new(), |(raw, tag)| match tag {
                    Tag::Measure(m) => format!(" at {} {}", tag.show(raw), m.unit),
                    Tag::State(_) => format!(" at {}", tag.show(raw)),
                });
                let (id, priority, text) = (&alarm.id, alarm.priority, &alarm.text);
                format!("{id} {change}{value}{by} ({priority}) \"{text}\"")
            }
        }
    }
}

impl Status {
    fn raised(&mut self, time: Millis) {
        self.state = AlarmState::Active;
        self.since = time;
        self.pending = None;
    }

    fn returned(&mut self, time: Millis) {
        self.state = match self.state {
            AlarmState::Active | AlarmState::Returned => AlarmState::Returned,
            AlarmState::Acknowledged | AlarmState::Normal => AlarmState::Normal,
        };
        self.since = time;
        self.pending = None;
    }
}

#[cfg(test)]
mod stories;
