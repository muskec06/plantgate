// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What a time was like, in few numbers: lowest, mean and highest values, hours and starts, alarms
//! and devices that did not answer. [`Watch`] is told what happens, in order, and is cut at the end
//! of each day. Nothing is filled in: each figure says how long it was seen. No clock, no disk.

mod figures;
mod watch;

pub use figures::{Alarm, Figures, Measure, Of, Outage, State, Value};
pub use watch::{Kind, Watch};

/// Milliseconds since 1970 in UTC.
pub type Millis = i64;
