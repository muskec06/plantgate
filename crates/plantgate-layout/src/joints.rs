// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Where pipes join and where they only cross, read from the drawn lines alone.

use crate::scene::{Point, Scene};
use std::collections::{BTreeMap, BTreeSet};

/// The four ways out of a point as bits: right, down, left, up.
const RIGHT: u8 = 1;
const DOWN: u8 = 2;
const LEFT: u8 = 4;
const UP: u8 = 8;

/// For every point that pipes run through: which pipes, and in which directions each goes on.
pub(crate) fn directions(scene: &Scene) -> BTreeMap<Point, Vec<(usize, u8)>> {
    let mut out: BTreeMap<Point, Vec<(usize, u8)>> = BTreeMap::new();
    for (i, pipe) in scene.pipes.iter().enumerate() {
        let mut add = |point: Point, way: u8| {
            let there = out.entry(point).or_default();
            match there.last_mut() {
                Some((pipe, ways)) if *pipe == i => *ways |= way,
                _ => there.push((i, way)),
            }
        };
        for pair in pipe.points.windows(2) {
            let ((mut x, mut y), (ex, ey)) = (pair[0], pair[1]);
            let (dx, dy) = ((ex - x).signum(), (ey - y).signum());
            let (ahead, behind) = match (dx, dy) {
                (1, _) => (RIGHT, LEFT),
                (-1, _) => (LEFT, RIGHT),
                (_, 1) => (DOWN, UP),
                _ => (UP, DOWN),
            };
            while (x, y) != (ex, ey) {
                add((x, y), ahead);
                (x, y) = (x + dx, y + dy);
                add((x, y), behind);
            }
        }
    }
    out
}

/// Fills in the dots and crossings of a scene.
pub(crate) fn mark(scene: &mut Scene) {
    let (mut dots, mut crossings) = (BTreeSet::new(), BTreeSet::new());
    for (point, pipes) in directions(scene) {
        for (i, (_, a)) in pipes.iter().enumerate() {
            for (_, b) in &pipes[i + 1..] {
                if a & b == 0 {
                    crossings.insert(point);
                } else if a != b {
                    // together up to here, or from here on
                    dots.insert(point);
                }
            }
        }
    }
    crossings.retain(|p| !dots.contains(p));
    scene.dots = dots.into_iter().collect();
    scene.crossings = crossings.into_iter().collect();
}
