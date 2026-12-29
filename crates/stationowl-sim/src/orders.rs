// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! How a simulated device takes commands. It accepts what the plant declares and nothing else, and
//! says that it is the simulator, so that `stationowl-command` never writes to anything else (D-072).

use crate::{Action, Device, Simulation};
use stationowl_core::model::{Command, Id, Order};
use stationowl_modbus::{Exception, Other};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Commands that may wait for the next step.
const MANY: usize = 100;
/// "Busy" in the protocol.
const BUSY: Exception = Exception::Other(6);

/// The commands of one simulated device, taken by its server and carried out by the simulation.
#[derive(Debug, Default)]
pub struct Orders(Mutex<State>);

#[derive(Debug, Default)]
struct State {
    known: Vec<Command>,
    waiting: Vec<(Id, Order)>,
}

impl Orders {
    pub fn new(device: &Device) -> Orders {
        let orders = Orders::default();
        orders.change(device);
        orders
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes the commands of a changed plant from now on.
    pub fn change(&self, device: &Device) {
        self.state().known = device.commands().to_vec();
    }

    /// What came since the last time, oldest first.
    pub fn take(&self) -> Vec<(Id, Order)> {
        std::mem::take(&mut self.state().waiting)
    }

    /// For [`stationowl_modbus::Server::start_with`].
    pub fn answers(self: Arc<Orders>) -> Other {
        Box::new(move |station, body| self.answer(station, body))
    }

    fn answer(&self, station: u8, body: &[u8]) -> Result<Vec<u8>, Exception> {
        match body {
            [0x2B, 0x0E, 1, _] => Ok(identity()),
            [function @ (5 | 6), a, b, c, d] => {
                let place = (u32::from(station), u16::from_be_bytes([*a, *b]));
                let value = u16::from_be_bytes([*c, *d]);
                let (area, value) = match (function, value) {
                    (6, value) => ("holding", value),
                    (_, 0xFF00) => ("coil", 1),
                    (_, 0) => ("coil", 0),
                    _ => return Err(Exception::IllegalValue),
                };
                self.put(area, place, value)?;
                Ok(body.to_vec())
            }
            _ => Err(Exception::IllegalFunction),
        }
    }

    fn put(&self, area: &str, place: (u32, u16), value: u16) -> Result<(), Exception> {
        let mut state = self.state();
        if state.known.is_empty() {
            return Err(Exception::IllegalFunction);
        }
        let here = |c: &&Command| {
            c.address.area == area && (c.station, c.address.number) == (place.0, place.1.into())
        };
        let mut at = state.known.iter().filter(here).peekable();
        at.peek().ok_or(Exception::IllegalAddress)?;
        let command = at.find(|c| c.value == value);
        let command = command.ok_or(Exception::IllegalValue)?;
        let order = (command.equipment.clone(), command.order);
        if state.waiting.len() >= MANY {
            return Err(BUSY);
        }
        state.waiting.push(order);
        Ok(())
    }
}

/// The answer to "who are you": vendor, product and revision.
fn identity() -> Vec<u8> {
    let mut out = vec![0x2B, 0x0E, 1, 1, 0, 0, 3];
    for (id, text) in ["stationowl", "simulator", "1"].iter().enumerate() {
        out.extend([id as u8, text.len() as u8]);
        out.extend(text.as_bytes());
    }
    out
}

impl Simulation {
    /// Does what a simulated PLC does with a command. After `start`, `stop`, `open` and `close` the
    /// equipment is in hand: automatic control leaves it alone. `reset` clears a fault and gives it
    /// back, except when it was switched off by hand: a reset never starts anything that a person
    /// has stopped (D-077).
    pub fn order(&mut self, id: &Id, order: Order) -> bool {
        let action = match order {
            Order::Start => Action::Start,
            Order::Stop => Action::Stop,
            Order::Open => Action::Open,
            Order::Close => Action::Close,
            Order::Reset => Action::Reset,
        };
        let done = self.act(id, action);
        if done && order == Order::Reset {
            let machine = &mut self.machines[self.machine_of[id]];
            machine.manual &= !machine.active;
        }
        done
    }

    /// Goes on with what was done by hand and with the faults of `old`, for a changed plant that
    /// has just been led through the same time.
    pub fn take_over(&mut self, old: &Simulation) {
        for (id, &index) in &self.machine_of {
            let Some(&before) = old.machine_of.get(id) else {
                continue;
            };
            let (new, before) = (&mut self.machines[index], &old.machines[before]);
            if new.kind != before.kind {
                continue;
            }
            new.fault = before.fault;
            new.manual = before.manual;
            if before.manual {
                new.active = before.active;
            }
        }
    }
}
