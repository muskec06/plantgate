// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Every transition of an alarm, and delay and deadband at their exact limits.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Id;
use stationowl_runtime::{
    AlarmState, Change, Engine, Event, LONGEST_SHELF, Quality, Reading, Refusal, Subject,
};

const TEXT: &str = "
unit A
  measure pressure P range 0..200 bar
  state S values stopped, running, fault
  alarm P < 100 bar delay 2 s deadband 5 bar priority high \"Pressure low\"
  alarm P > 150 bar deadband 5 bar \"Pressure high\"
  alarm S == fault \"Fault\"
  source modbus tcp \"d:502\" station 3
    P input 0 u16
    S input 1 u16
";

struct Bench {
    engine: Engine,
    readings: Vec<Reading>,
}

impl Bench {
    fn new() -> Bench {
        let plant = compile(&Files::single("t.plant", TEXT)).plant.unwrap();
        let good = |raw| Reading {
            raw,
            time: 0,
            quality: Quality::Good,
        };
        Bench {
            engine: Engine::new(&plant),
            readings: vec![good(120.0), good(1.0)],
        }
    }

    /// Sets the pressure and returns what happens at this time, as short words.
    fn pressure(&mut self, bar: f64, time: i64) -> Vec<String> {
        self.readings[0].raw = bar;
        self.look(time)
    }

    fn look(&mut self, time: i64) -> Vec<String> {
        let events = self.engine.evaluate(&self.readings, time);
        let word = |e: &Event| match &e.subject {
            Subject::Alarm(i) => format!("{} {}", ["low", "high", "fault"][*i], e.change.word()),
            Subject::Station(device, station) => format!("{device}/{station} {}", e.change.word()),
            Subject::Person(name) | Subject::Service(name) => {
                format!("{name} {}", e.change.word())
            }
        };
        events.iter().map(word).collect()
    }

    fn state(&self, alarm: usize) -> AlarmState {
        self.engine.status()[alarm].state
    }
}

fn id(text: &str) -> Id {
    Id::parse(text).unwrap()
}

const NOTHING: [&str; 0] = [];

#[test]
fn the_delay_counts_without_a_break_and_the_deadband_holds() {
    let mut bench = Bench::new();
    assert_eq!(bench.pressure(100.0, 0), NOTHING);
    assert_eq!(bench.pressure(99.9, 1000), NOTHING);
    assert_eq!(bench.pressure(99.9, 2999), NOTHING);
    // a moment above the limit starts the delay again
    assert_eq!(bench.pressure(100.0, 2999), NOTHING);
    assert_eq!(bench.pressure(99.0, 3000), NOTHING);
    assert_eq!(bench.pressure(99.0, 4999), NOTHING);
    assert_eq!(bench.pressure(99.0, 5000), ["low raised"]);
    assert_eq!(bench.pressure(99.0, 6000), NOTHING);
    assert_eq!(bench.pressure(104.9, 7000), NOTHING);
    assert_eq!(bench.pressure(105.0, 8000), ["low returned"]);
    assert_eq!(bench.engine.status()[0].since, 8000);
    // the clock is set back while the delay runs
    assert_eq!(bench.pressure(99.0, 9_000_000), NOTHING);
    assert_eq!(bench.pressure(99.0, 8500), NOTHING);
    assert_eq!(bench.pressure(99.0, 10_500), ["low raised"]);
    assert_eq!(bench.pressure(110.0, 10_501), ["low returned"]);
    // without a delay at once
    assert_eq!(bench.pressure(150.0, 10_600), NOTHING);
    assert_eq!(bench.pressure(150.1, 10_601), ["high raised"]);
    assert_eq!(bench.pressure(145.1, 10_602), NOTHING);
    assert_eq!(bench.pressure(145.0, 10_603), ["high returned"]);
}

#[test]
fn acknowledging_before_and_after_the_return() {
    let mut bench = Bench::new();
    let high = id("A/P/high");
    let ack = |bench: &mut Bench, time| bench.engine.acknowledge(&high, "ada", time);
    assert_eq!(ack(&mut bench, 0), Err(Refusal::NothingToAcknowledge));
    bench.pressure(160.0, 1);
    assert_eq!(bench.state(1), AlarmState::Active);
    let event = ack(&mut bench, 2).unwrap();
    assert_eq!(
        (event.change, event.by.as_deref()),
        (Change::Acknowledged, Some("ada"))
    );
    assert_eq!(bench.state(1), AlarmState::Acknowledged);
    assert_eq!(ack(&mut bench, 3), Err(Refusal::NothingToAcknowledge));
    assert_eq!(bench.pressure(120.0, 4), ["high returned"]);
    assert_eq!(bench.state(1), AlarmState::Normal);

    bench.pressure(160.0, 5);
    bench.pressure(120.0, 6);
    assert_eq!(bench.state(1), AlarmState::Returned);
    // again before anybody has seen the first one
    assert_eq!(bench.pressure(160.0, 7), ["high raised"]);
    bench.pressure(120.0, 8);
    ack(&mut bench, 9).unwrap();
    assert_eq!(bench.state(1), AlarmState::Normal);
    assert_eq!(
        bench.engine.acknowledge(&id("A/P/x"), "ada", 9),
        Err(Refusal::Unknown)
    );
}

#[test]
fn a_shelved_alarm_is_watched_and_comes_back_by_itself() {
    let mut bench = Bench::new();
    let high = id("A/P/high");
    let shelve = |bench: &mut Bench, until, time| bench.engine.shelve(&high, until, "ada", time);
    assert_eq!(shelve(&mut bench, 10, 10), Err(Refusal::WrongTime));
    assert_eq!(
        shelve(&mut bench, LONGEST_SHELF + 11, 10),
        Err(Refusal::WrongTime)
    );
    shelve(&mut bench, LONGEST_SHELF + 10, 10).unwrap();
    shelve(&mut bench, 1000, 10).unwrap();
    assert_eq!(bench.pressure(160.0, 500), ["high raised"]);
    assert_eq!(bench.look(999), NOTHING);
    assert_eq!(bench.look(1000), ["high unshelved"]);
    assert_eq!(bench.state(1), AlarmState::Active);
    assert_eq!(
        bench.engine.unshelve(&high, "ada", 1001),
        Err(Refusal::NotShelved)
    );
    shelve(&mut bench, 5000, 1002).unwrap();
    bench.engine.unshelve(&high, "ada", 1003).unwrap();
    assert_eq!(bench.look(6000), NOTHING);
}

#[test]
fn unknown_values_neither_raise_nor_clear() {
    let mut bench = Bench::new();
    bench.readings[1].raw = 2.0;
    assert_eq!(bench.look(0), ["fault raised"]);
    bench.pressure(90.0, 1000);
    // one tag bad: its alarms stay as they are, and the delay starts again
    bench.readings[0].quality = Quality::Bad;
    assert_eq!(bench.look(5000), NOTHING);
    assert!(!bench.engine.status()[0].known);
    bench.readings[0].quality = Quality::Good;
    assert_eq!(bench.look(6000), NOTHING);
    assert_eq!(bench.look(8000), ["low raised"]);

    // the whole station gone: one event, no alarm changes, even with other values in memory
    for reading in &mut bench.readings {
        *reading = Reading {
            raw: 1.0,
            quality: Quality::Offline,
            ..*reading
        };
    }
    assert_eq!(bench.look(9000), ["d:502/3 lost"]);
    assert_eq!(bench.look(10_000), NOTHING);
    assert_eq!(bench.state(2), AlarmState::Active);
    bench.readings[1].quality = Quality::Good;
    assert_eq!(bench.look(11_000), ["d:502/3 found", "fault returned"]);
}

#[test]
fn a_new_engine_continues_from_the_recorded_events() {
    let mut bench = Bench::new();
    let mut record = Vec::new();
    bench.readings[1].raw = 2.0;
    for (bar, time) in [(160.0, 0), (120.0, 1), (90.0, 2), (90.0, 3000)] {
        bench.readings[0].raw = bar;
        record.extend(bench.engine.evaluate(&bench.readings, time));
    }
    record.push(
        bench
            .engine
            .acknowledge(&id("A/P/low"), "ada", 3001)
            .unwrap(),
    );
    record.push(
        bench
            .engine
            .shelve(&id("A/S/fault"), 9000, "ada", 3002)
            .unwrap(),
    );
    let mut fresh = Bench::new();
    for event in &record {
        fresh.engine.replay(event);
    }
    let seen = |b: &Bench| -> Vec<_> {
        b.engine
            .status()
            .iter()
            .map(|s| (s.state, s.since, s.shelved_until))
            .collect()
    };
    assert_eq!(seen(&fresh), seen(&bench));
    fresh.readings.clone_from(&bench.readings);
    assert_eq!(fresh.look(4000), NOTHING);
    let line = bench.engine.describe(&record[0]);
    assert_eq!(
        line,
        "A/P/high raised at 160.0 bar (medium) \"Pressure high\""
    );
}
