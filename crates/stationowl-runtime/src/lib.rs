// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The running side of stationowl: values from the devices with time and quality. It only reads
//! (D-010, D-028). Threads of the standard library, one per device (D-037).

mod alarms;
mod chain;
#[cfg(not(target_family = "wasm"))]
mod collector;
pub mod date;
#[cfg(not(target_family = "wasm"))]
pub mod days;
#[cfg(not(target_family = "wasm"))]
pub mod energy;
pub mod figures;
pub mod history;
#[cfg(not(target_family = "wasm"))]
mod listener;
#[cfg(not(target_family = "wasm"))]
pub mod past;
#[cfg(not(target_family = "wasm"))]
mod plan;
mod record;
#[cfg(not(target_family = "wasm"))]
pub mod report;
#[cfg(not(target_family = "wasm"))]
mod runtime;
#[cfg(not(target_family = "wasm"))]
pub mod services;
mod store;

pub use alarms::{AlarmState, Change, Engine, Event, LONGEST_SHELF, Refusal, Status, Subject};
#[cfg(not(target_family = "wasm"))]
pub use collector::{Addresses, Collector, Load, ask, scan_once};
#[cfg(not(target_family = "wasm"))]
pub use energy::Ledger;
pub use history::History;
#[cfg(not(target_family = "wasm"))]
pub use listener::{PLAIN, unprotected, variables};
#[cfg(not(target_family = "wasm"))]
pub use runtime::{Act, Options, Runtime};
pub use store::{Quality, Reading, Store};

use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since 1970 in UTC.
pub type Millis = i64;

/// Some day in 2200: no clock is later, and a year has four digits.
#[cfg(not(target_family = "wasm"))]
const LAST: Millis = 7_258_118_400_000;

#[expect(
    clippy::disallowed_methods,
    reason = "the one place that asks for the time of day"
)]
pub fn now() -> Millis {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    // a clock before 1970 is wrong anyway
    since.map_or(0, |d| d.as_millis() as Millis)
}
