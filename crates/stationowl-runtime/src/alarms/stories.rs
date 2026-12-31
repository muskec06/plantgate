// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Tests: every short story of one alarm with a delay and a deadband. The rules are said here in
//! other words than in the engine.

#[path = "../../tests/told/mod.rs"]
mod told;

use super::*;
use stationowl_core::lang::{Files, compile};
use std::cell::RefCell;

const PLANT: &str = "\
unit A
  tank T
  measure pressure PT on T range 0..200 bar
  alarm PT > 100 bar delay 10 s deadband 5 bar \"High\"
";
const SECOND: Millis = 1000;

#[derive(Clone, Copy, Debug)]
enum Story {
    /// The value is above the limit, below it by less than the deadband, below it, or lost.
    High,
    Near,
    Low,
    Lost,
    /// Less than the delay, the delay, and longer than a shelf.
    Moment,
    Delay,
    Long,
    /// Somebody sets the clock back.
    Back,
    Acknowledge,
    Shelve,
    Unshelve,
}

/// What must be so.
#[derive(Clone)]
struct Right {
    now: Millis,
    value: Option<f64>,
    /// The condition holds, after delay and deadband.
    holds: bool,
    /// It came and nobody has acknowledged it: only a person ends that.
    owed: bool,
    changed: Millis,
    high_since: Option<Millis>,
    shelf: Option<Millis>,
    /// The engine, and one that was only told the written events.
    engine: Status,
    replayed: Status,
}

impl Right {
    /// What a look at the value has to write down.
    fn look(&mut self) -> Vec<(Change, Option<f64>)> {
        let mut out = Vec::new();
        if self.shelf.is_some_and(|end| end <= self.now) {
            self.shelf = None;
            out.push((Change::Unshelved, None));
        }
        let Some(value) = self.value else {
            self.high_since = None;
            return out;
        };
        if self.holds {
            if value + 5.0 <= 100.0 {
                (self.holds, self.changed) = (false, self.now);
                out.push((Change::Returned, self.value));
            }
        } else if value > 100.0 {
            let since = self.high_since.map_or(self.now, |s| s.min(self.now));
            let back = self.high_since.is_some_and(|s| s > self.now);
            self.high_since = Some(if back { self.now } else { since });
            if !back && self.now - since >= 10 * SECOND {
                (self.holds, self.owed, self.changed) = (true, true, self.now);
                self.high_since = None;
                out.push((Change::Raised, self.value));
            }
        } else {
            self.high_since = None;
        }
        out
    }

    fn state(&self) -> AlarmState {
        match (self.holds, self.owed) {
            (true, true) => AlarmState::Active,
            (true, false) => AlarmState::Acknowledged,
            (false, true) => AlarmState::Returned,
            (false, false) => AlarmState::Normal,
        }
    }
}

fn step(engine: &mut Engine, id: &Id, right: &mut Right, story: Story) -> Result<(), String> {
    engine.status[0] = right.engine;
    let now = right.now;
    let mut acted = None;
    match story {
        Story::High => right.value = Some(120.0),
        Story::Near => right.value = Some(98.0),
        Story::Low => right.value = Some(50.0),
        Story::Lost => right.value = None,
        Story::Moment => right.now += 4 * SECOND,
        Story::Delay => right.now += 10 * SECOND,
        Story::Long => right.now += 30 * SECOND,
        Story::Back => right.now -= 4 * SECOND,
        Story::Acknowledge => {
            let done = right.owed.then_some(Change::Acknowledged);
            acted = Some((engine.acknowledge(id, "ada", now), done));
            if done.is_some() {
                (right.owed, right.changed) = (false, now);
            }
        }
        Story::Shelve => {
            let until = now + 25 * SECOND;
            let done = Some(Change::Shelved { until });
            acted = Some((engine.shelve(id, until, "ada", now), done));
            right.shelf = Some(until);
        }
        Story::Unshelve => {
            let done = right.shelf.take().map(|_| Change::Unshelved);
            acted = Some((engine.unshelve(id, "ada", now), done));
        }
    }
    let written = if let Some((told, done)) = acted {
        if told.as_ref().ok().map(|e| e.change) != done {
            return Err(format!("{told:?} instead of {done:?}"));
        }
        told.into_iter().collect()
    } else {
        let reading = right.value.map_or(Reading::default(), |raw| Reading {
            raw,
            quality: Quality::Good,
            time: right.now,
        });
        let must = right.look();
        let written = engine.evaluate(&[reading], right.now);
        let short: Vec<_> = written.iter().map(|e| (e.change, e.value)).collect();
        if short != must {
            return Err(format!("it writes {short:?} instead of {must:?}"));
        }
        // the same again is not news
        let more = engine.evaluate(&[reading], right.now);
        if !more.is_empty() {
            return Err(format!("it writes twice: {more:?}"));
        }
        written
    };
    if let Some(event) = written.iter().find(|e| e.time != right.now) {
        return Err(format!("{event:?} at {}", right.now));
    }
    right.engine = engine.status[0];
    engine.status[0] = right.replayed;
    written.iter().for_each(|event| engine.replay(event));
    right.replayed = engine.status[0];
    let must = (right.state(), right.changed, right.shelf);
    for (who, status) in [("engine", right.engine), ("replayed", right.replayed)] {
        let is = (status.state, status.since, status.shelved_until);
        if is != must {
            return Err(format!("{who}: {is:?} instead of {must:?}"));
        }
    }
    Ok(())
}

#[test]
fn every_short_story_of_an_alarm_keeps_the_rules() {
    use Story::*;
    let plant = compile(&Files::single("t.plant", PLANT)).plant.unwrap();
    let (id, engine) = (&plant.alarms[0].id, RefCell::new(Engine::new(&plant)));
    let start = Right {
        now: 1_000 * SECOND,
        value: None,
        holds: false,
        owed: false,
        changed: 0,
        high_since: None,
        shelf: None,
        engine: Status::default(),
        replayed: Status::default(),
    };
    let events = [
        High,
        Near,
        Low,
        Lost,
        Moment,
        Delay,
        Long,
        Back,
        Acknowledge,
        Shelve,
        Unshelve,
    ];
    told::every("an alarm", 6, &start, &events, |right, story| {
        step(&mut engine.borrow_mut(), id, right, story)
    });
}
