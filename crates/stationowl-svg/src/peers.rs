// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Equal units side by side: how far each value is in its range, and which one is not like the
//! others. That is a hint for the eye and no alarm: it has no colour and no memory (D-088).

use crate::flow::covers;
use crate::live::Live;
use stationowl_layout::Scene;
use std::collections::{BTreeMap, HashMap};

/// Fewer than this have no "usual".
const FEW: usize = 3;
/// Part of the range away from the middle one.
const FAR: f64 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Peer {
    /// 0 to 1.
    pub filled: Option<f64>,
    pub odd: bool,
}

/// By tag, for the values in frames of equal units.
pub(crate) fn peers<'a>(scene: &'a Scene, live: &Live) -> HashMap<&'a str, Peer> {
    let mut out = HashMap::new();
    for frame in scene.frames.iter().filter(|f| f.id.contains("..")) {
        let depth = frame.id.matches('/').count() + 1;
        let mut equal: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for value in scene.values.iter().filter(|v| covers(&frame.id, &v.tag)) {
            let own = value.tag.splitn(depth + 1, '/').last().unwrap_or("");
            equal.entry(own).or_default().push(&value.tag);
        }
        for tags in equal.values() {
            let filled = |tag: &str| live.filled.get(tag).copied();
            let text = |tag: &str| live.values.get(tag).map(|s| s.text.as_str());
            let mut known: Vec<f64> = tags.iter().filter_map(|t| filled(t)).collect();
            known.sort_by(f64::total_cmp);
            let middle = known.get(known.len() / 2).copied();
            let mut counts: BTreeMap<_, usize> = BTreeMap::new();
            for tag in tags {
                *counts.entry(text(tag)).or_default() += 1;
            }
            let usual = |tag: &str| match (middle, filled(tag)) {
                (Some(middle), Some(own)) => (own - middle).abs() <= FAR,
                // unknown where most are known
                (Some(_), None) => known.len() * 2 <= tags.len(),
                // a state: what more than half of them say is usual
                (None, _) => (counts.iter()).all(|(t, n)| n * 2 <= tags.len() || *t == text(tag)),
            };
            out.extend(tags.iter().map(|tag| {
                let odd = tags.len() >= FEW && !usual(tag);
                (
                    *tag,
                    Peer {
                        filled: filled(tag),
                        odd,
                    },
                )
            }));
        }
    }
    out
}
