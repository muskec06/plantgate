// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Runs a scenario and compares what happens with what it expects.

use crate::{STEP, Simulation};
use stationowl_core::lang::scenario::{Action, Change, Expectation, Scenario};
use stationowl_core::model::Id;

#[derive(Clone, Debug, Default)]
pub struct Report {
    /// Time and the values of the asked tags.
    pub rows: Vec<(f64, Vec<f64>)>,
    /// At most one per expectation, in their order.
    pub failures: Vec<Failure>,
    /// What was tripped, when, and whether it had run until then.
    pub trips: Vec<(f64, Id, bool)>,
}

/// An expectation that did not hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    /// Index into `Scenario::expectations`.
    pub expectation: usize,
    /// When it was first wrong; the end of the window for `reach`.
    pub time: f64,
    pub value: f64,
}

fn steps(seconds: f64) -> u64 {
    (seconds / STEP).round() as u64
}

/// A scenario in progress. Each [`Run::moment`] stands for one step of time: values are read
/// first, then events happen.
#[derive(Clone, Debug)]
pub struct Run<'a> {
    scenario: &'a Scenario,
    tags: &'a [Id],
    /// Steps between two rows.
    every: u64,
    now: u64,
    end: u64,
    next_event: usize,
    /// Whether each expectation was met (`reach`) or broken (`expect`).
    settled: Vec<bool>,
    pub report: Report,
}

impl<'a> Run<'a> {
    /// A row is kept every `every` seconds and at the end.
    pub fn new(scenario: &'a Scenario, tags: &'a [Id], every: f64) -> Run<'a> {
        Run {
            scenario,
            tags,
            every: steps(every).max(1),
            now: 0,
            end: steps(scenario.duration),
            next_event: 0,
            settled: vec![false; scenario.expectations.len()],
            report: Report::default(),
        }
    }

    /// Reads, acts and moves the simulation on by one step. False when the end was reached; the
    /// simulation then stays at the last moment.
    pub fn moment(&mut self, simulation: &mut Simulation) -> bool {
        let now = self.now;
        for (i, expectation) in self.scenario.expectations.iter().enumerate() {
            if !self.settled[i] {
                let failures = &mut self.report.failures;
                self.settled[i] = judge(simulation, expectation, i, now, failures);
            }
        }
        if now.is_multiple_of(self.every) || now == self.end {
            let values = self
                .tags
                .iter()
                .map(|t| simulation.value(t).unwrap_or(f64::NAN));
            self.report.rows.push((simulation.time(), values.collect()));
        }
        while let Some(event) = self.scenario.events.get(self.next_event)
            && steps(event.time) <= now
        {
            self.next_event += 1;
            match &event.change {
                Change::Act(id, action) => {
                    if *action == Action::Trip
                        && let Some(ran) = simulation.has_run(id)
                    {
                        self.report.trips.push((simulation.time(), id.clone(), ran));
                    }
                    simulation.act(id, *action);
                }
                Change::Hold(tag, value) => {
                    simulation.hold(tag, *value);
                }
                Change::Release(tag) => simulation.release(tag),
            }
        }
        if now >= self.end {
            self.report.failures.sort_by_key(|f| f.expectation);
            return false;
        }
        simulation.step();
        self.now += 1;
        true
    }
}

/// Runs a whole scenario from the present state of the simulation.
pub fn run(simulation: &mut Simulation, scenario: &Scenario, tags: &[Id], every: f64) -> Report {
    let mut run = Run::new(scenario, tags, every);
    while run.moment(simulation) {}
    run.report
}

/// Looks at one expectation now; true when nothing can change its outcome any more.
fn judge(
    simulation: &Simulation,
    expectation: &Expectation,
    index: usize,
    now: u64,
    failures: &mut Vec<Failure>,
) -> bool {
    let (from, to) = (steps(expectation.from), steps(expectation.to));
    if !(from..=to).contains(&now) {
        return false;
    }
    let value = simulation.value(&expectation.tag).unwrap_or(f64::NAN);
    let holds = expectation.holds(value);
    let failed = if expectation.once {
        !holds && now == to
    } else {
        !holds
    };
    if failed {
        failures.push(Failure {
            expectation: index,
            time: simulation.time(),
            value,
        });
    }
    failed || (expectation.once && holds)
}
