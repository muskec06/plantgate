// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What hangs on what: an incomer and its feeders measure the same energy twice, and what goes in
//! without coming out at the next meter is measured by none.

use crate::{Origin, sources};
use stationowl_core::model::{Id, Medium, Plant};
use std::collections::{HashMap, HashSet};

/// A place where energy is measured: an equipment, or a node or unit that has a measure.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub id: Id,
    pub origin: Origin,
    /// The tags. Of two that count the same the first one in the plant is taken.
    pub taken: Option<Id>,
    /// A counter of its own for the other direction; a power tells both.
    pub given: Option<Id>,
    pub reactive: Option<Id>,
    /// The zone that it takes from, and the one that it feeds.
    pub above: Option<usize>,
    pub below: Option<usize>,
}

/// What is connected without a meter between, such as a busbar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zone {
    /// Points that feed it.
    pub into: Vec<usize>,
    pub out: Vec<usize>,
    /// Nothing feeds it that is not measured, so that the difference tells something.
    pub whole: bool,
}

impl Zone {
    /// Whether something follows from what goes in and comes out.
    pub fn has_rest(&self) -> bool {
        self.whole && !self.into.is_empty() && !self.out.is_empty()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tree {
    pub points: Vec<Point>,
    pub zones: Vec<Zone>,
}

/// A line of the report, in the order in which energy flows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Point(usize),
    /// What goes into a zone and comes out at no meter.
    Rest(usize),
}

/// Groups of things that are joined.
struct Groups(Vec<usize>);

impl Groups {
    fn of(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.of(a), self.of(b));
        // the first one stands for all, so that the order is that of the plant
        self.0[a.max(b)] = a.min(b);
    }
}

fn points(plant: &Plant) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::new();
    for source in sources(plant) {
        let at = out.iter().position(|p| p.id == source.owner);
        let at = at.unwrap_or_else(|| {
            out.push(Point {
                id: source.owner.clone(),
                origin: source.origin,
                taken: None,
                given: None,
                reactive: None,
                above: None,
                below: None,
            });
            out.len() - 1
        });
        let place = match (source.reactive, source.given) {
            (false, false) => &mut out[at].taken,
            (false, true) => &mut out[at].given,
            (true, false) => &mut out[at].reactive,
            (true, true) => continue,
        };
        if place.is_none() {
            *place = Some(source.tag);
            if !source.reactive {
                out[at].origin = source.origin;
            }
        }
    }
    // a reactive energy alone is not what is asked here
    out.retain(|p| p.taken.is_some() || p.given.is_some());
    out
}

pub fn tree(plant: &Plant) -> Tree {
    let mut points = points(plant);
    let place: HashMap<&Id, usize> = plant
        .equipment
        .iter()
        .map(|e| &e.id)
        .chain(plant.nodes.iter().map(|n| &n.id))
        .zip(0..)
        .collect();
    let metered: HashMap<Id, usize> = points.iter().map(|p| p.id.clone()).zip(0..).collect();
    // what is not measured has one end, a meter has two: where it takes and where it gives
    let count = place.len();
    let mut groups = Groups((0..2 * count).collect());
    let nodes: HashSet<&Id> = plant.nodes.iter().map(|n| &n.id).collect();
    let is_meter = |id: &Id| metered.contains_key(id) && !nodes.contains(id);
    let cables = plant.connections.iter().filter(|c| {
        let ends = place.contains_key(&c.from) && place.contains_key(&c.to);
        c.medium == Some(Medium::Power) && ends
    });
    let (mut fed, mut feeds, mut wired) = (HashSet::new(), HashSet::new(), HashSet::new());
    for cable in cables {
        let (from, to) = (place[&cable.from], place[&cable.to]);
        let gives = cable.directed && is_meter(&cable.from);
        let from = if gives { count + from } else { from };
        groups.join(from, to);
        wired.extend([from, to]);
        if cable.directed {
            feeds.insert(from);
            fed.insert(to);
        }
    }
    let mut zones: Vec<Zone> = Vec::new();
    let mut numbers: HashMap<usize, usize> = HashMap::new();
    let mut ends: Vec<usize> = wired.iter().copied().collect();
    ends.sort_unstable();
    for &end in &ends {
        let group = groups.of(end);
        numbers.entry(group).or_insert_with(|| {
            zones.push(Zone {
                whole: true,
                ..Zone::default()
            });
            zones.len() - 1
        });
    }
    let ids: Vec<&Id> = {
        let mut all: Vec<_> = place.iter().collect();
        all.sort_by_key(|(_, place)| **place);
        all.into_iter().map(|(id, _)| *id).collect()
    };
    for &end in &ends {
        // something that only gives and that nobody measures
        if end < count && feeds.contains(&end) && !fed.contains(&end) && !is_meter(ids[end]) {
            zones[numbers[&groups.of(end)]].whole = false;
        }
    }
    for (i, point) in points.iter_mut().enumerate() {
        let Some(&at) = place.get(&point.id).filter(|_| !nodes.contains(&point.id)) else {
            continue;
        };
        let mut zone = |end: usize| {
            let wired = wired.contains(&end);
            wired.then(|| numbers[&groups.of(end)])
        };
        (point.above, point.below) = (zone(at), zone(count + at));
        if let Some(above) = point.above {
            zones[above].out.push(i);
        }
        if let Some(below) = point.below {
            zones[below].into.push(i);
        }
    }
    Tree { points, zones }
}

impl Tree {
    /// Every point once behind what feeds it, with its depth; after the points of a zone its rest.
    pub fn lines(&self) -> Vec<(usize, Line)> {
        let mut out = Vec::new();
        let mut seen = vec![false; self.points.len()];
        let mut done = vec![false; self.zones.len()];
        let first = |i: &usize| {
            let above = self.points[*i].above;
            above.is_none_or(|zone| self.zones[zone].into.is_empty())
        };
        let all = 0..self.points.len();
        // in a ring nobody is the first
        let begin: Vec<usize> = all.clone().filter(first).chain(all).collect();
        for i in begin {
            self.follow(i, 0, &mut seen, &mut done, &mut out);
        }
        out
    }

    fn follow(
        &self,
        point: usize,
        depth: usize,
        seen: &mut [bool],
        done: &mut [bool],
        out: &mut Vec<(usize, Line)>,
    ) {
        if std::mem::replace(&mut seen[point], true) {
            return;
        }
        out.push((depth, Line::Point(point)));
        let Some(zone) = self.points[point].below else {
            return;
        };
        // a coupler feeds a busbar too: what hangs on it stands behind the last one that does
        let waits = self.zones[zone].into.iter().any(|i| !seen[*i]);
        if waits || std::mem::replace(&mut done[zone], true) {
            return;
        }
        for &next in &self.zones[zone].out {
            self.follow(next, depth + 1, seen, done, out);
        }
        if self.zones[zone].has_rest() {
            out.push((depth + 1, Line::Rest(zone)));
        }
    }
}
