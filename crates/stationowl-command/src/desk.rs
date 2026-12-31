// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Select, confirm, look. A command is chosen first and confirmed within a time by the same
//! session; its conditions are looked at both times, with values read at that moment; afterwards
//! the state on the equipment tells what became of it.
//!
//! No clock and no device in here: the time and the [`Field`] are given, so every way it can go
//! wrong has a test.

use crate::wire::Refused;
use stationowl_core::model::{Command, Condition, Id, Plant, Tag};
use std::collections::HashMap;
use std::fmt::{self, Display, Formatter};
use std::time::{Duration, Instant};

/// How long a selection waits to be confirmed.
pub const CONFIRM: Duration = Duration::from_secs(20);
/// How long the equipment has to show the effect.
pub const EFFECT: Duration = Duration::from_secs(15);

/// The devices, as far as a command needs them.
pub trait Field {
    /// Asks the devices now. `None` where no good value comes.
    fn read(&mut self, plant: &Plant, tags: &[Id]) -> Vec<Option<f64>>;
    /// Sends it. `look` is what let it through.
    fn write(&mut self, command: &Command, look: &Look) -> Result<(), Refused>;
}

/// Why nothing was sent.
#[derive(Debug)]
pub enum Held {
    /// Somebody else has selected this equipment, or a command to it is under way.
    Taken,
    NotSelected,
    Late,
    /// The command or its conditions are other ones than at the selection.
    Changed,
    /// The conditions that hold it back, a line each.
    Conditions(Vec<Looked>),
    Write(Refused),
}

impl Display for Held {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Held::Taken => f.write_str("another command to this equipment is under way"),
            Held::NotSelected => f.write_str("this command was not selected here"),
            Held::Late => f.write_str("too late; nothing was sent"),
            Held::Changed => f.write_str("the plant was changed meanwhile; nothing was sent"),
            Held::Conditions(why) => {
                let why = why.iter().map(|c| format!("{} ({})", c.why, c.values()));
                write!(f, "held back: {}", why.collect::<Vec<_>>().join("; "))
            }
            Held::Write(refused) => write!(f, "nothing was done: {refused}"),
        }
    }
}

/// What became of a command that was sent.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The state shows it now and did not before.
    Done(String),
    /// The state shows it, and it did so before or nobody knows.
    Same(String),
    /// The state does not show it in time.
    Failed(String),
    /// The plant has no state that could tell.
    Unseen,
}

impl Held {
    /// One word for the journal.
    pub fn word(&self) -> &'static str {
        match self {
            Held::Late => "late",
            Held::Write(_) => "refused",
            _ => "held",
        }
    }
}

impl Outcome {
    /// One word for the journal.
    pub fn word(&self) -> &'static str {
        match self {
            Outcome::Done(_) => "done",
            Outcome::Same(_) => "same",
            Outcome::Failed(_) => "failed",
            Outcome::Unseen => "unseen",
        }
    }

    pub fn is_good(&self) -> bool {
        matches!(self, Outcome::Done(_) | Outcome::Same(_))
    }
}

impl Display for Outcome {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Outcome::Done(state) => write!(f, "done: {state}"),
            Outcome::Same(state) => {
                write!(f, "{state}, which is not new: it changed nothing to see")
            }
            Outcome::Failed(state) => {
                write!(f, "failed: {state} after {} s", EFFECT.as_secs())
            }
            Outcome::Unseen => f.write_str("nothing in the plant shows whether it was done"),
        }
    }
}

/// A condition with the value of that moment.
#[derive(Debug)]
pub struct Looked {
    /// The reason that is written in the plant.
    pub why: String,
    /// `HPU/LT1 > 15 %`
    pub needs: String,
    pub now: String,
    pub holds: bool,
}

impl Looked {
    /// `needs HPU/LT1 > 15 %, now 62.1 %`
    fn values(&self) -> String {
        format!("needs {}, now {}", self.needs, self.now)
    }
}

/// What the devices said when a command was looked at.
#[derive(Debug)]
pub struct Look {
    command: String,
    pub conditions: Vec<Looked>,
    /// The state that will tell, in words.
    state: Option<String>,
    /// Whether it says already what the command is for; `None` without a good value.
    shown: Option<bool>,
}

impl Look {
    /// The state and the conditions with their values, for the journal.
    pub fn values(&self) -> String {
        let state = self.state.iter().cloned();
        let conditions = self.conditions.iter().map(Looked::values);
        state.chain(conditions).collect::<Vec<_>>().join("; ")
    }

    pub fn at(plant: &Plant, command: &Command, field: &mut impl Field) -> Look {
        let conditions: Vec<&Condition> = plant.conditions_of(command).collect();
        let effect = plant.effect_of(command);
        let mut tags: Vec<Id> = conditions.iter().map(|c| c.tag.clone()).collect();
        tags.extend(effect.iter().map(|e| e.state.id.clone()));
        let values = match tags.is_empty() {
            true => Vec::new(),
            false => field.read(plant, &tags),
        };
        let value = |i: usize| values.get(i).copied().flatten();
        let conditions = conditions.iter().enumerate().map(|(i, condition)| {
            let known = plant.tag(&condition.tag).zip(value(i));
            let holds = known.is_some_and(|(tag, raw)| condition.holds(tag, raw));
            let now = known.map_or("no good value".to_string(), |(tag, raw)| said(tag, raw));
            Looked {
                why: condition.text.clone(),
                needs: condition.needs(),
                now,
                holds,
            }
        });
        let conditions = conditions.collect();
        let raw = value(tags.len().saturating_sub(1)).filter(|_| effect.is_some());
        Look {
            command: command.name(),
            conditions,
            state: effect.as_ref().map(|e| state(plant, &e.state.id, raw)),
            shown: effect.zip(raw).map(|(e, raw)| shows(&e.values, raw)),
        }
    }

    fn passed(self) -> Result<Look, Held> {
        if self.conditions.iter().all(|c| c.holds) {
            return Ok(self);
        }
        let held = self.conditions.into_iter().filter(|c| !c.holds);
        Err(Held::Conditions(held.collect()))
    }
}

impl Display for Look {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.command)?;
        if let Some(state) = &self.state {
            write!(f, "\n  now: {state}")?;
        }
        for condition in &self.conditions {
            write!(f, "\n  {}", condition.values())?;
        }
        Ok(())
    }
}

fn shows(values: &[usize], raw: f64) -> bool {
    values.iter().any(|v| *v as f64 == raw)
}

/// `12.5 %`, `running`
fn said(tag: &Tag, raw: f64) -> String {
    match tag {
        Tag::Measure(m) => format!("{} {}", tag.show(raw), m.unit),
        Tag::State(_) => tag.show(raw),
    }
}

fn state(plant: &Plant, id: &Id, raw: Option<f64>) -> String {
    match plant.tag(id).zip(raw) {
        Some((tag, raw)) => format!("{id} is {}", said(tag, raw)),
        None => format!("{id} has no good value"),
    }
}

/// How far a command to an equipment has come.
#[cfg_attr(test, derive(Clone))]
enum Stage {
    Selected {
        session: String,
        command: Command,
        conditions: Vec<Condition>,
        until: Instant,
    },
    Sent {
        plant: Box<Plant>,
        command: Command,
        /// What the state said just before.
        before: Option<bool>,
        until: Instant,
    },
}

/// One command at a time for an equipment.
#[derive(Default)]
#[cfg_attr(test, derive(Clone))]
pub struct Desk {
    stages: HashMap<Id, Stage>,
}

impl Desk {
    /// The first of the two steps. Another selection of the same session replaces the last one.
    pub fn select(
        &mut self,
        session: &str,
        plant: &Plant,
        command: &Command,
        field: &mut impl Field,
        now: Instant,
    ) -> Result<Look, Held> {
        match self.stages.get(&command.equipment) {
            Some(Stage::Sent { .. }) => return Err(Held::Taken),
            Some(Stage::Selected {
                session: other,
                until,
                ..
            }) if other != session && now < *until => return Err(Held::Taken),
            _ => {}
        }
        self.stages.remove(&command.equipment);
        let look = Look::at(plant, command, field).passed()?;
        let selected = Stage::Selected {
            session: session.to_string(),
            command: command.clone(),
            conditions: plant.conditions_of(command).cloned().collect(),
            until: now + CONFIRM,
        };
        self.stages.insert(command.equipment.clone(), selected);
        Ok(look)
    }

    /// The second one: looks again and sends. Whatever holds it back ends the selection.
    pub fn confirm(
        &mut self,
        session: &str,
        plant: &Plant,
        command: &Command,
        field: &mut impl Field,
        now: Instant,
    ) -> Result<(), Held> {
        let id = &command.equipment;
        match self.stages.get(id) {
            None => return Err(Held::NotSelected),
            Some(Stage::Sent { .. }) => return Err(Held::Taken),
            Some(Stage::Selected { session: other, .. }) if other != session => {
                return Err(Held::NotSelected);
            }
            Some(Stage::Selected { .. }) => {}
        }
        let Some(Stage::Selected {
            command: chosen,
            conditions,
            until,
            ..
        }) = self.stages.remove(id)
        else {
            return Err(Held::NotSelected);
        };
        if chosen.order != command.order {
            return Err(Held::NotSelected);
        }
        if now >= until {
            return Err(Held::Late);
        }
        if chosen != *command || !conditions.iter().eq(plant.conditions_of(command)) {
            return Err(Held::Changed);
        }
        let look = Look::at(plant, command, field).passed()?;
        match field.write(command, &look) {
            // the state will tell
            Ok(()) | Err(Refused::Unsure) => {}
            Err(refused) => return Err(Held::Write(refused)),
        }
        let sent = Stage::Sent {
            plant: Box::new(plant.clone()),
            command: command.clone(),
            before: look.shown,
            until: now + EFFECT,
        };
        self.stages.insert(id.clone(), sent);
        Ok(())
    }

    /// Ends a selection of this session; false where there is none.
    pub fn leave(&mut self, session: &str, id: &Id) -> bool {
        let own = matches!(self.stages.get(id),
            Some(Stage::Selected { session: other, .. }) if other == session);
        own && self.stages.remove(id).is_some()
    }

    /// Looks what became of the command that was sent; `None` while there is still time. The
    /// equipment is free for another command after an outcome.
    pub fn result(&mut self, id: &Id, field: &mut impl Field, now: Instant) -> Option<Outcome> {
        let Some(Stage::Sent {
            plant,
            command,
            before,
            until,
        }) = self.stages.get(id)
        else {
            return None;
        };
        let outcome = match plant.effect_of(command) {
            None => Outcome::Unseen,
            Some(effect) => {
                let tag = effect.state.id.clone();
                let raw = field.read(plant, std::slice::from_ref(&tag));
                let raw = raw.first().copied().flatten();
                let text = state(plant, &tag, raw);
                match raw.is_some_and(|raw| shows(&effect.values, raw)) {
                    true if *before == Some(false) => Outcome::Done(text),
                    true => Outcome::Same(text),
                    false if now >= *until => Outcome::Failed(text),
                    false => return None,
                }
            }
        };
        self.stages.remove(id);
        Some(outcome)
    }
}

#[cfg(test)]
mod stories;

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "a test begins at any moment")]
mod tests {
    use super::*;
    use stationowl_core::lang::{Files, compile};

    const PLANT: &str = "\
unit A
  tank T
  pump P, Q from T
  valve V from P
  measure level LT on T
  state RUN on P values stopped, running, fault
  state OPEN on V values closed, open
  command modbus tcp \"d:502\"
    P start coil 0
    P stop coil 1
    Q start coil 2
  condition P start needs LT > 20 % \"Too empty\"
  condition P start needs OPEN != closed \"The way is shut\"
";

    fn plant(text: &str) -> Plant {
        compile(&Files::single("t.plant", text)).plant.unwrap()
    }

    /// Values by the end of the id, and what was written.
    struct Fake {
        values: HashMap<&'static str, f64>,
        written: Vec<String>,
        answer: fn() -> Result<(), Refused>,
    }

    impl Fake {
        fn new() -> Fake {
            Fake {
                values: HashMap::from([("A/LT", 50.0), ("A/OPEN", 1.0), ("A/RUN", 0.0)]),
                written: Vec::new(),
                answer: || Ok(()),
            }
        }
    }

    impl Field for Fake {
        fn read(&mut self, _: &Plant, tags: &[Id]) -> Vec<Option<f64>> {
            let one = |t: &Id| self.values.get(t.as_str()).copied();
            tags.iter().map(one).collect()
        }

        fn write(&mut self, command: &Command, _: &Look) -> Result<(), Refused> {
            self.written.push(command.name());
            (self.answer)()
        }
    }

    /// A desk with `A/P start` selected by "ada" at the returned time.
    fn selected(plant: &Plant, field: &mut Fake) -> (Desk, Instant) {
        let (mut desk, now) = (Desk::default(), Instant::now());
        desk.select("ada", plant, &plant.commands[0], field, now)
            .unwrap();
        (desk, now)
    }

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn a_command_is_selected_confirmed_and_seen() {
        let (plant, mut field) = (plant(PLANT), Fake::new());
        let start = &plant.commands[0];
        let (mut desk, now) = (Desk::default(), Instant::now());
        let look = desk.select("ada", &plant, start, &mut field, now).unwrap();
        assert_eq!(
            look.to_string(),
            "A/P start\n  now: A/RUN is stopped\n  \
             needs A/LT > 20 %, now 50.0 %\n  \
             needs A/OPEN != closed, now open"
        );
        assert!(field.written.is_empty(), "a selection sends nothing");
        // given up, but by nobody else
        assert!(!desk.leave("bob", &start.equipment));
        assert!(desk.leave("ada", &start.equipment));
        let held = desk.confirm("ada", &plant, start, &mut field, now);
        assert!(matches!(held, Err(Held::NotSelected)));
        desk.select("ada", &plant, start, &mut field, now).unwrap();
        desk.confirm("ada", &plant, start, &mut field, now + SECOND)
            .unwrap();
        assert_eq!(field.written, ["A/P start"]);
        let mut result =
            |field: &mut Fake, s| desk.result(&start.equipment, field, now + s * SECOND);
        assert_eq!(result(&mut field, 2), None);
        field.values.insert("A/RUN", 1.0);
        let done = Outcome::Done("A/RUN is running".to_string());
        assert_eq!(result(&mut field, 3), Some(done));
        assert_eq!(result(&mut field, 4), None, "told once");
        assert_eq!(field.written.len(), 1, "sent once");
    }

    #[test]
    fn too_late_or_twice_sends_nothing() {
        let (plant, mut field) = (plant(PLANT), Fake::new());
        let start = &plant.commands[0];
        let (mut desk, now) = selected(&plant, &mut field);
        let mut confirm = |at| desk.confirm("ada", &plant, start, &mut field, at);
        assert!(matches!(confirm(now + CONFIRM), Err(Held::Late)));
        // it does not come back
        assert!(matches!(confirm(now), Err(Held::NotSelected)));
        assert!(field.written.is_empty());
    }

    #[test]
    fn another_session_neither_confirms_nor_selects_beside_it() {
        let (plant, mut field) = (plant(PLANT), Fake::new());
        let [start, stop, other] = &plant.commands[..] else {
            panic!()
        };
        let (mut desk, now) = selected(&plant, &mut field);
        let held = desk.confirm("bob", &plant, start, &mut field, now);
        assert!(matches!(held, Err(Held::NotSelected)));
        let held = desk.select("bob", &plant, stop, &mut field, now);
        assert!(matches!(held, Err(Held::Taken)));
        desk.select("bob", &plant, other, &mut field, now).unwrap();
        // another order than the selected one is not confirmed by it
        let held = desk.confirm("ada", &plant, stop, &mut field, now);
        assert!(matches!(held, Err(Held::NotSelected)));
        assert!(field.written.is_empty());
        // a selection that nobody confirms gives way
        let (mut desk, now) = selected(&plant, &mut field);
        desk.select("bob", &plant, stop, &mut field, now + CONFIRM)
            .unwrap();
        let held = desk.confirm("ada", &plant, start, &mut field, now + CONFIRM);
        assert!(matches!(held, Err(Held::NotSelected)));
        assert!(field.written.is_empty());
    }

    #[test]
    fn a_condition_holds_back_both_times() {
        let plant = plant(PLANT);
        let start = &plant.commands[0];
        // too low, lost, no number, and outside of what the sensor can say
        for (tag, value) in [
            ("A/LT", Some(20.0)),
            ("A/LT", None),
            ("A/LT", Some(f64::NAN)),
            ("A/LT", Some(300.0)),
            ("A/OPEN", Some(0.0)),
            ("A/OPEN", Some(7.0)),
            ("A/OPEN", None),
        ] {
            let mut field = Fake::new();
            let (mut desk, now) = selected(&plant, &mut field);
            match value {
                Some(value) => field.values.insert(tag, value),
                None => field.values.remove(tag),
            };
            let held = desk.confirm("ada", &plant, start, &mut field, now);
            let Err(Held::Conditions(why)) = held else {
                panic!("{tag} {value:?}: {held:?}")
            };
            assert_eq!(why.len(), 1);
            assert!(why[0].needs.contains(tag), "{why:?}");
            let held = desk.select("ada", &plant, start, &mut field, now);
            assert!(matches!(held, Err(Held::Conditions(_))));
            let held = desk.confirm("ada", &plant, start, &mut field, now);
            assert!(matches!(held, Err(Held::NotSelected)));
            assert!(field.written.is_empty(), "{tag} {value:?}");
        }
        // stopping has no condition: a lost level does not keep anybody from it
        let mut field = Fake::new();
        field.values.clear();
        let (mut desk, now) = (Desk::default(), Instant::now());
        let stop = &plant.commands[1];
        desk.select("ada", &plant, stop, &mut field, now).unwrap();
        desk.confirm("ada", &plant, stop, &mut field, now).unwrap();
        assert_eq!(field.written, ["A/P stop"]);
    }

    #[test]
    fn a_plant_that_was_changed_in_between_is_noticed() {
        let first = plant(PLANT);
        for (old, new) in [("start coil 0", "start coil 5"), ("> 20 %", "> 10 %")] {
            let mut field = Fake::new();
            let (mut desk, now) = selected(&first, &mut field);
            let other = plant(&PLANT.replace(old, new));
            let held = desk.confirm("ada", &other, &other.commands[0], &mut field, now);
            assert!(matches!(held, Err(Held::Changed)), "{new}");
            assert!(field.written.is_empty());
        }
    }

    #[test]
    fn a_command_without_the_expected_effect_failed() {
        let plant = plant(PLANT);
        let [start, stop, other] = &plant.commands[..] else {
            panic!()
        };
        for (after, told) in [
            (Some(0.0), "A/RUN is stopped"),
            (Some(2.0), "A/RUN is fault"),
            (None, "A/RUN has no good value"),
        ] {
            let mut field = Fake::new();
            // no answer to the write: the state still tells
            field.answer = || Err(Refused::Unsure);
            let (mut desk, now) = selected(&plant, &mut field);
            desk.confirm("ada", &plant, start, &mut field, now).unwrap();
            field.values.remove("A/RUN");
            field.values.extend(after.map(|v| ("A/RUN", v)));
            let id = &start.equipment;
            assert_eq!(desk.result(id, &mut field, now + EFFECT - SECOND), None);
            // nobody commands it meanwhile
            let held = desk.select("ada", &plant, stop, &mut field, now + CONFIRM);
            assert!(matches!(held, Err(Held::Taken)));
            let failed = Outcome::Failed(told.to_string());
            assert!(!failed.is_good());
            assert_eq!(desk.result(id, &mut field, now + EFFECT), Some(failed));
            desk.select("ada", &plant, stop, &mut field, now + CONFIRM)
                .unwrap();
        }
        // what was so before proves nothing, and neither does an equipment without a state
        let (mut field, now) = (Fake::new(), Instant::now());
        let mut desk = Desk::default();
        for (command, told) in [
            (stop, Outcome::Same("A/RUN is stopped".to_string())),
            (other, Outcome::Unseen),
        ] {
            desk.select("ada", &plant, command, &mut field, now)
                .unwrap();
            desk.confirm("ada", &plant, command, &mut field, now)
                .unwrap();
            assert_eq!(desk.result(&command.equipment, &mut field, now), Some(told));
        }
        // refused by the device: nothing to wait for
        field.answer = || Err(Refused::Device(2));
        desk.select("ada", &plant, stop, &mut field, now).unwrap();
        let held = desk.confirm("ada", &plant, stop, &mut field, now);
        assert!(matches!(held, Err(Held::Write(_))));
        desk.select("bob", &plant, stop, &mut field, now).unwrap();
    }
}
