// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The running side of stationowl: values from the devices with time and quality. It only reads
//! (D-010, D-028). Threads of the standard library, one per device (D-037).

mod alarms;
mod collector;
pub mod date;
pub mod history;
mod listener;
mod plan;
mod record;
mod runtime;
mod store;

pub use alarms::{AlarmState, Change, Engine, Event, LONGEST_SHELF, Refusal, Status, Subject};
pub use collector::{Addresses, Collector, Load, ask, scan_once};
pub use history::History;
pub use listener::{unprotected, variables};
pub use runtime::{Act, Options, Runtime};
pub use store::{Quality, Reading, Store};

use std::time::{SystemTime, UNIX_EPOCH};

/// Milliseconds since 1970 in UTC.
pub type Millis = i64;

#[expect(
    clippy::disallowed_methods,
    reason = "the one place that asks for the time of day"
)]
pub fn now() -> Millis {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    // a clock before 1970 is wrong anyway
    since.map_or(0, |d| d.as_millis() as Millis)
}
