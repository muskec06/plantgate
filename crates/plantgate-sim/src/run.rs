// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Runs a scenario and compares what happens with what it expects.

use crate::{STEP, Simulation};
use plantgate_core::lang::scenario::{Change, Expectation, Scenario};
use plantgate_core::model::Id;

#[derive(Clone, Debug, Default)]
pub struct Report {
    /// Time and the values of the asked tags.
    pub rows: Vec<(f64, Vec<f64>)>,
    /// At most one per expectation, in their order.
    pub failures: Vec<Failure>,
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

/// Runs from the present state of the simulation, with a row every `every` seconds and at the
/// end. At one moment values are read first, then events happen.
pub fn run(simulation: &mut Simulation, scenario: &Scenario, tags: &[Id], every: f64) -> Report {
    let mut report = Report::default();
    let end = steps(scenario.duration);
    let every = steps(every).max(1);
    // whether each expectation was met (`reach`) or broken (`expect`)
    let mut settled = vec![false; scenario.expectations.len()];
    let mut events = scenario.events.iter().peekable();
    for now in 0..=end {
        for (i, expectation) in scenario.expectations.iter().enumerate() {
            if !settled[i] {
                settled[i] = judge(simulation, expectation, i, now, &mut report.failures);
            }
        }
        if now % every == 0 || now == end {
            let values = tags.iter().map(|t| simulation.value(t).unwrap_or(f64::NAN));
            report.rows.push((simulation.time(), values.collect()));
        }
        while let Some(event) = events.next_if(|e| steps(e.time) <= now) {
            match &event.change {
                Change::Act(id, action) => {
                    simulation.act(id, *action);
                }
                Change::Hold(tag, value) => {
                    simulation.hold(tag, *value);
                }
                Change::Release(tag) => simulation.release(tag),
            }
        }
        if now < end {
            simulation.step();
        }
    }
    report.failures.sort_by_key(|f| f.expectation);
    report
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
