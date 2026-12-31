// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! How much work something is, for the tests of this crate and of the simulator. All tests run at
//! the same time, so by the clock on the wall the others would count too.

#![expect(clippy::disallowed_methods, reason = "work is measured")]

use std::time::{Duration, Instant};

/// Processor time of this thread so far, where the system says it.
fn worked() -> Option<Duration> {
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    let nanos = text.split(' ').next()?.parse().ok()?;
    (nanos > 0).then_some(Duration::from_nanos(nanos))
}

/// What comes out and the processor time it took; elsewhere than on Linux the time by the clock.
pub fn effort<T>(work: impl FnOnce() -> T) -> (T, Duration) {
    let (before, begun) = (worked(), Instant::now());
    let out = work();
    let time = match (before, worked()) {
        (Some(before), Some(after)) => after - before,
        _ => begun.elapsed(),
    };
    (out, time)
}
