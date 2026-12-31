// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Every sequence of events up to a length, for the tests of the alarm engine and of the command
//! desk. A failure prints the shortest sequence that shows it, as it can be given to [`tell`].
//! `STORY_LONGER=1` tells stories that are one event longer.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use std::fmt::Debug;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

type Told = Result<(), String>;

/// One story from its beginning.
#[allow(dead_code, reason = "for a story that a failure has printed")]
pub fn tell<S, E: Copy>(mut state: S, story: &[E], step: impl Fn(&mut S, E) -> Told) -> Told {
    story.iter().try_for_each(|event| step(&mut state, *event))
}

/// The first story of exactly `length` more events that breaks a rule, and which rule.
fn broken<S: Clone, E: Copy>(
    state: &S,
    events: &[E],
    length: usize,
    story: &mut Vec<E>,
    step: &impl Fn(&mut S, E) -> Told,
) -> Option<String> {
    if length == 0 {
        return None;
    }
    for event in events {
        let mut next = state.clone();
        story.push(*event);
        let told = catch_unwind(AssertUnwindSafe(|| step(&mut next, *event)));
        let fault = match told {
            Ok(Ok(())) => broken(&next, events, length - 1, story, step),
            Ok(Err(fault)) => Some(fault),
            Err(_) => Some("it panics".to_string()),
        };
        if fault.is_some() {
            return fault;
        }
        story.pop();
    }
    None
}

/// All stories of `length` events, and with them all shorter ones.
pub fn every<S: Clone, E: Copy + Debug>(
    what: &str,
    length: usize,
    start: &S,
    events: &[E],
    step: impl Fn(&mut S, E) -> Told,
) {
    let longer = std::env::var("STORY_LONGER").map_or(0, |n| n.parse().expect("a number"));
    let (length, begun) = (length + longer, Instant::now());
    if broken(start, events, length, &mut Vec::new(), &step).is_some() {
        for length in 1..=length {
            let mut story = Vec::new();
            if let Some(fault) = broken(start, events, length, &mut story, &step) {
                panic!("{what}: {fault}; story &{story:?}");
            }
        }
    }
    let count = events.len().pow(length as u32);
    let time = begun.elapsed().as_secs_f32();
    println!("stories: {what}, {count} of {length} events in {time:.1} s");
}
