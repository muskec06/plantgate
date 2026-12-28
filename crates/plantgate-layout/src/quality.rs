// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Is a scene readable? Faults must not happen; the other numbers should be low.

use crate::joints::directions;
use crate::scene::{Rect, Scene};
use std::fmt;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Quality {
    /// Things on top of each other, pipes through things, pipes that seem joined and are not.
    pub faults: Vec<String>,
    /// Texts that did not fit and end in "…". A shorter label in the plant repairs them.
    pub cut: Vec<String>,
    pub crossings: usize,
    pub bends: usize,
    /// Sum of all pipes in grid units.
    pub length: i32,
    pub width: i32,
    pub height: i32,
}

impl fmt::Display for Quality {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} faults, {} crossings, {} bends, length {}, {}x{}",
            self.faults.len(),
            self.crossings,
            self.bends,
            self.length,
            self.width,
            self.height
        )
    }
}

pub fn quality(scene: &Scene) -> Quality {
    let mut out = Quality {
        cut: (scene.texts.iter().filter(|t| t.text.ends_with('…')))
            .map(|t| format!("label of {} is cut: \"{}\"", t.of, t.text))
            .collect(),
        crossings: scene.crossings.len(),
        width: scene.width,
        height: scene.height,
        ..Quality::default()
    };
    let faults = &mut out.faults;
    let page = Rect {
        x: 0,
        y: 0,
        w: scene.width,
        h: scene.height,
    };

    // solid things: nothing may lie on them. The id says whose pipes may touch them.
    let mut solid: Vec<(String, &str, Rect)> = Vec::new();
    solid.extend(
        scene
            .symbols
            .iter()
            .map(|s| (format!("symbol {}", s.id), s.id.as_str(), s.rect)),
    );
    solid.extend(
        scene
            .bars
            .iter()
            .map(|b| (format!("node {}", b.id), b.id.as_str(), b.rect)),
    );
    solid.extend(
        scene
            .ends
            .iter()
            .map(|e| (format!("end {}", e.id), e.id.as_str(), e.rect)),
    );
    solid.extend(
        scene
            .values
            .iter()
            .map(|v| (format!("value {}", v.tag), "", v.rect)),
    );
    solid.extend(
        scene
            .texts
            .iter()
            .map(|t| (format!("text \"{}\"", t.text), "", t.rect)),
    );
    let boxes = || scene.frames.iter().chain(&scene.tiles);
    for (i, (name, _, rect)) in solid.iter().enumerate() {
        if !page.contains(*rect) {
            faults.push(format!("{name} is not on the screen"));
        }
        for (other, _, there) in &solid[i + 1..] {
            if rect.overlaps(*there) {
                faults.push(format!("{name} lies on {other}"));
            }
        }
        for b in boxes() {
            if b.rect.overlaps(*rect) && !b.rect.contains(*rect) {
                faults.push(format!("{name} is half inside {}", b.id));
            }
        }
    }
    let all: Vec<_> = boxes().collect();
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            let nested = a.rect.contains(b.rect) || b.rect.contains(a.rect);
            if a.rect.overlaps(b.rect) && !nested {
                faults.push(format!("{} lies on {}", a.id, b.id));
            }
        }
    }

    for pipe in &scene.pipes {
        let name = format!("pipe {} to {}", pipe.from, pipe.to);
        out.bends += pipe.points.len().saturating_sub(2);
        for pair in pipe.points.windows(2) {
            let ((a, b), (c, d)) = (pair[0], pair[1]);
            out.length += (a - c).abs() + (b - d).abs();
            if a != c && b != d {
                faults.push(format!("{name} is not at right angles"));
            }
            // a line touches the inside of a box when it runs between its sides
            let (x, y) = ((a.min(c), a.max(c)), (b.min(d), b.max(d)));
            let through = |r: Rect| x.0 < r.right() && x.1 > r.x && y.0 < r.bottom() && y.1 > r.y;
            for (thing, id, rect) in &solid {
                // a pipe may end inside the thin bar of a node
                let own = (*id == pipe.from || *id == pipe.to) && rect.w == 1;
                if through(*rect) && !own {
                    faults.push(format!("{name} runs through {thing}"));
                }
            }
            for tile in &scene.tiles {
                if through(tile.rect) {
                    faults.push(format!("{name} runs through tile {}", tile.id));
                }
            }
            for frame in &scene.frames {
                let inside = |id: &str| id.starts_with(&format!("{}/", frame.id));
                if through(frame.rect) && !inside(&pipe.from) && !inside(&pipe.to) {
                    faults.push(format!("{name} runs through frame {}", frame.id));
                }
            }
        }
        if !page_holds(page, &pipe.points) {
            faults.push(format!("{name} leaves the screen"));
        }
    }

    // two pipes on one line must have an end in common, or they would look joined
    for ((x, y), pipes) in directions(scene) {
        for (i, (p, a)) in pipes.iter().enumerate() {
            for (q, b) in &pipes[i + 1..] {
                let (p, q) = (&scene.pipes[*p], &scene.pipes[*q]);
                let joined = p.from == q.from || p.to == q.to || p.from == q.to || p.to == q.from;
                // opposite ways straight across are a crossing; a corner that touches is not
                let across = matches!((a, b), (5, 10) | (10, 5));
                if !joined && !across {
                    faults.push(format!(
                        "pipe {} to {} touches pipe {} to {} at {x},{y}",
                        p.from, p.to, q.from, q.to
                    ));
                }
            }
        }
    }
    faults.sort();
    faults.dedup();
    out
}

fn page_holds(page: Rect, points: &[(i32, i32)]) -> bool {
    points
        .iter()
        .all(|(x, y)| (0..=page.w).contains(x) && (0..=page.h).contains(y))
}
