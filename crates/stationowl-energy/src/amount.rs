// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What went through in a slot, and the sum of slots.

use crate::{Millis, SLOT};

/// What a counter went on by while nobody looked. Nobody knows when in that time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    /// When the counter had been known for the last time. This is before the slot in which the
    /// gap is told, which is the one where it ended.
    pub since: Millis,
    pub forward: f64,
}

/// In kWh, or in kvarh for a reactive energy.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Amount {
    /// With the sign of the measured power; what a counter counts.
    pub forward: f64,
    /// Against it. A counter only counts forward.
    pub back: f64,
    /// How long the value was known.
    pub seen: Millis,
    /// Began before this slot and ended in it; not in `forward`.
    pub gap: Option<Gap>,
    /// How often the counter began anew: another device, a reset, its end reached. What went
    /// through between the last reading before it and the first one after it is not known.
    pub restarts: u32,
}

impl Amount {
    /// Takes in another part of the same slot; a clock that was set back gives two.
    pub fn add(&mut self, other: &Amount) {
        self.forward += other.forward;
        self.back += other.back;
        self.seen += other.seen;
        self.restarts += other.restarts;
        self.gap = match (self.gap, other.gap) {
            (Some(a), Some(b)) => Some(Gap {
                since: a.since.min(b.since),
                forward: a.forward + b.forward,
            }),
            (a, b) => a.or(b),
        };
    }
}

/// What went through from one time to another.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Total {
    pub forward: f64,
    pub back: f64,
    /// Went through in a gap that had begun before: some of it belongs to the time before.
    pub unsure: f64,
    pub seen: Millis,
    /// How long it was. Less was seen when something is missing.
    pub length: Millis,
    pub restarts: u32,
}

impl Total {
    /// The part of the time in which the value was known, 0 to 1.
    pub fn known(&self) -> f64 {
        match self.length {
            ..=0 => 0.0,
            length => (self.seen as f64 / length as f64).min(1.0),
        }
    }
}

/// The sum of the slots that begin at `from` or later and before `to`. A gap that lies inside
/// is counted like everything else: when it was does not matter then.
pub fn sum<'a>(
    slots: impl IntoIterator<Item = &'a (Millis, Amount)>,
    from: Millis,
    to: Millis,
) -> Total {
    let mut total = Total {
        length: (to - from).max(0),
        ..Total::default()
    };
    for (start, amount) in slots {
        if *start < from || *start >= to {
            continue;
        }
        total.forward += amount.forward;
        total.back += amount.back;
        total.seen += amount.seen.min(SLOT);
        total.restarts += amount.restarts;
        match amount.gap {
            Some(gap) if gap.since >= from => total.forward += gap.forward,
            Some(gap) => total.unsure += gap.forward,
            None => {}
        }
    }
    total
}

/// Reactive by active energy. `None` where no active energy went through.
pub fn share(active: f64, reactive: f64) -> Option<f64> {
    (active > 0.0).then_some(reactive / active)
}
