// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Tests: every short story of commands to one pump by two sessions. The rules are said here in
//! other words than in the desk.

#[path = "../../../stationowl-runtime/tests/told/mod.rs"]
mod told;

use super::*;
use stationowl_core::lang::{Files, compile};

const PLANT: &str = "\
unit A
  tank T
  pump P from T
  measure level LT on T
  state RUN on P values stopped, running, fault
  command modbus tcp \"d:502\"
    P start coil 0
    P stop coil 1
  condition P start needs LT > 20 % \"Too empty\"
";
/// Positions in `Plant::commands`.
const START: usize = 0;
const STOP: usize = 1;

#[derive(Clone, Copy, Debug)]
enum Story {
    Select(&'static str, usize),
    Confirm(&'static str, usize),
    Leave(&'static str),
    /// Less than any limit, and more than every one.
    Moment,
    Long,
    /// The tank gets empty or full again; the pump runs or stops by itself.
    Level,
    Pump,
    /// The program asks what became of it.
    Look,
}

/// What the device says to a write.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Device {
    Takes,
    IsSilent,
    Refuses,
}

/// The selection that still counts, and the command that was sent and has no outcome.
#[derive(Clone)]
struct Right {
    now: Duration,
    full: bool,
    runs: bool,
    selected: Option<(&'static str, usize, Duration)>,
    under_way: Option<(usize, bool, Duration)>,
    desk: Desk,
    begun: Instant,
}

struct Pump {
    device: Device,
    full: bool,
    runs: bool,
    written: Vec<String>,
}

impl Field for Pump {
    fn read(&mut self, _: &Plant, tags: &[Id]) -> Vec<Option<f64>> {
        let one = |tag: &Id| match (tag.as_str(), self.full, self.runs) {
            ("A/LT", full, _) => Some(if full { 50.0 } else { 10.0 }),
            ("A/RUN", _, runs) => Some(f64::from(u8::from(runs))),
            _ => None,
        };
        tags.iter().map(one).collect()
    }

    fn write(&mut self, command: &Command, _: &Look) -> Result<(), Refused> {
        self.written.push(command.name());
        match self.device {
            Device::Takes => Ok(()),
            Device::IsSilent => Err(Refused::Unsure),
            Device::Refuses => Err(Refused::Device(2)),
        }
    }
}

fn must<T: std::fmt::Debug + PartialEq>(what: &str, is: T, right: T) -> Result<(), String> {
    if is == right {
        return Ok(());
    }
    Err(format!("{what}: {is:?} instead of {right:?}"))
}

/// What was said, in a word: a wrong reason would send somebody to the wrong place.
fn reason<T>(told: &Result<T, Held>) -> &'static str {
    match told {
        Ok(_) => "yes",
        Err(Held::Taken) => "taken",
        Err(Held::NotSelected) => "not selected",
        Err(Held::Late) => "late",
        Err(Held::Changed) => "changed",
        Err(Held::Conditions(_)) => "conditions",
        Err(Held::Write(_)) => "refused",
    }
}

fn step(plant: &Plant, device: Device, right: &mut Right, story: Story) -> Result<(), String> {
    let mut pump = Pump {
        device,
        full: right.full,
        runs: right.runs,
        written: Vec::new(),
    };
    let now = right.begun + right.now;
    let id = &plant.commands[START].equipment;
    // a start needs a full tank, a stop needs nothing
    let good = |order| order == STOP || right.full;
    let mut sent = None;
    match story {
        Story::Moment => right.now += Duration::from_secs(4),
        Story::Long => right.now += Duration::from_secs(21),
        Story::Level => right.full = !right.full,
        Story::Pump => right.runs = !right.runs,
        Story::Select(who, order) => {
            let command = &plant.commands[order];
            let told = right.desk.select(who, plant, command, &mut pump, now);
            let other = right
                .selected
                .is_some_and(|(whose, _, at)| whose != who && right.now < at + CONFIRM);
            if right.under_way.is_some() || other {
                must("select", reason(&told), "taken")?;
            } else {
                let right_answer = if good(order) { "yes" } else { "conditions" };
                must("select", reason(&told), right_answer)?;
                right.selected = good(order).then_some((who, order, right.now));
            }
        }
        Story::Confirm(who, order) => {
            let command = &plant.commands[order];
            let told = right.desk.confirm(who, plant, command, &mut pump, now);
            let own = right.selected.filter(|(whose, ..)| *whose == who);
            let right_answer = match own {
                None if right.under_way.is_some() => "taken",
                Some((_, chosen, _)) if chosen != order => "not selected",
                None => "not selected",
                Some((.., at)) if right.now >= at + CONFIRM => "late",
                Some(_) if !good(order) => "conditions",
                Some(_) if device == Device::Refuses => "refused",
                Some(_) => "yes",
            };
            must("confirm", reason(&told), right_answer)?;
            if matches!(right_answer, "yes" | "refused") {
                sent = Some(command.name());
            }
            if right_answer == "yes" {
                let before = right.runs == (order == START);
                right.under_way = Some((order, before, right.now));
            }
            // whatever came of it, the selection is used up
            if own.is_some() {
                right.selected = None;
            }
        }
        Story::Leave(who) => {
            let own = right.selected.is_some_and(|(whose, ..)| whose == who);
            must("leave", right.desk.leave(who, id), own)?;
            if own {
                right.selected = None;
            }
        }
        Story::Look => {
            let told = right.desk.result(id, &mut pump, now);
            let outcome = right.under_way.and_then(|(order, before, at)| {
                let shows = right.runs == (order == START);
                match (shows, before, right.now >= at + EFFECT) {
                    (true, true, _) => Some("same"),
                    (true, false, _) => Some("done"),
                    (false, _, true) => Some("failed"),
                    (false, _, false) => None,
                }
            });
            must("outcome", told.as_ref().map(Outcome::word), outcome)?;
            if outcome.is_some() {
                right.under_way = None;
            }
        }
    }
    must("sent", pump.written, sent.into_iter().collect())
}

#[test]
#[expect(clippy::disallowed_methods, reason = "a story begins at any moment")]
fn every_short_story_of_a_command_keeps_the_rules() {
    use Story::*;
    let plant = compile(&Files::single("t.plant", PLANT)).plant.unwrap();
    let events = [
        Select("ada", START),
        Select("ada", STOP),
        Select("bob", START),
        Confirm("ada", START),
        Confirm("ada", STOP),
        Confirm("bob", START),
        Leave("ada"),
        Leave("bob"),
        Moment,
        Long,
        Level,
        Pump,
        Look,
    ];
    let start = Right {
        now: Duration::ZERO,
        full: true,
        runs: false,
        selected: None,
        under_way: None,
        desk: Desk::default(),
        begun: Instant::now(),
    };
    for device in [Device::Takes, Device::IsSilent, Device::Refuses] {
        let what = format!("a command, the device {device:?}");
        told::every(&what, 5, &start, &events, |right, story| {
            step(&plant, device, right, story)
        });
    }
}
