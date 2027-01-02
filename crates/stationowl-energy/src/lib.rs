// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! How much energy went through, in quarters of an hour: from a counter, or added up from a power
//! where there is no counter. Nothing is filled in: each amount says how much of the time was seen,
//! what went through while nobody looked, and whether a counter began anew. No clock, no disk.

mod amount;
mod meter;
mod plant;
pub mod report;
pub mod tree;

pub use amount::{Amount, Gap, Total, share, sum};
pub use meter::{Limits, Meter, Saved};
pub use plant::{Origin, Source, sources};

/// Milliseconds since 1970 in UTC.
pub type Millis = i64;

/// A quarter of an hour. Every time zone is off UTC by a whole number of them, so hours, days and
/// shifts of any place can be put together from them.
pub const SLOT: Millis = 15 * 60 * 1000;

/// When the slot began in which a time lies.
pub fn slot(time: Millis) -> Millis {
    time.div_euclid(SLOT) * SLOT
}
