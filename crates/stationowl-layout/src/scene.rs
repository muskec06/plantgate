// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A screen with a place for everything (D-031): whole grid units, no colours, no fonts.

use stationowl_core::model::{Kind, Medium};
use std::fmt::{self, Write};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

pub type Point = (i32, i32);

/// A drawn screen. Ids are model ids.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub id: String,
    pub title: String,
    pub width: i32,
    pub height: i32,
    pub frames: Vec<Box>,
    pub tiles: Vec<Box>,
    pub symbols: Vec<Symbol>,
    /// Nodes: headers and busbars.
    pub bars: Vec<Box>,
    /// Where a pipe goes on, on another screen.
    pub ends: Vec<PageEnd>,
    pub pipes: Vec<Pipe>,
    /// Where pipes join.
    pub dots: Vec<Point>,
    /// Where pipes cross without joining.
    pub crossings: Vec<Point>,
    pub values: Vec<Value>,
    pub texts: Vec<Text>,
}

/// A place with an id.
#[derive(Clone, Debug, PartialEq)]
pub struct Box {
    pub id: String,
    pub rect: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Symbol {
    pub id: String,
    pub kind: Kind,
    pub rect: Rect,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PageEnd {
    /// The element on the other screen.
    pub id: String,
    pub rect: Rect,
    /// True at the right edge: the flow leaves this screen.
    pub leaves: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pipe {
    pub from: String,
    pub to: String,
    pub medium: Option<Medium>,
    pub directed: bool,
    pub points: Vec<Point>,
}

/// A line with a tag's name on the left and its value on the right.
#[derive(Clone, Debug, PartialEq)]
pub struct Value {
    pub tag: String,
    pub rect: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The screen, a frame, a tile or a table.
    Title,
    /// The short name of an element.
    Name,
    /// Its label.
    Label,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    /// The element it belongs to.
    pub of: String,
    pub role: Role,
    pub text: String,
    /// Titles start at the left side of it, the others stand in its middle.
    pub rect: Rect,
}

impl Rect {
    pub fn right(self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(self) -> i32 {
        self.y + self.h
    }

    /// Whether the insides share anything; touching sides do not.
    pub fn overlaps(self, other: Rect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    pub fn contains(self, other: Rect) -> bool {
        self.x <= other.x
            && self.y <= other.y
            && self.right() >= other.right()
            && self.bottom() >= other.bottom()
    }
}

impl fmt::Display for Rect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{},{} {}x{}", self.x, self.y, self.w, self.h)
    }
}

impl Scene {
    /// Adds everything of another scene, moved.
    pub(crate) fn absorb(&mut self, mut other: Scene, dx: i32, dy: i32) {
        other.shift(dx, dy);
        self.frames.append(&mut other.frames);
        self.tiles.append(&mut other.tiles);
        self.symbols.append(&mut other.symbols);
        self.bars.append(&mut other.bars);
        self.ends.append(&mut other.ends);
        self.pipes.append(&mut other.pipes);
        self.values.append(&mut other.values);
        self.texts.append(&mut other.texts);
    }

    fn shift(&mut self, dx: i32, dy: i32) {
        let boxes = self
            .frames
            .iter_mut()
            .chain(&mut self.tiles)
            .chain(&mut self.bars);
        let rects = boxes
            .map(|b| &mut b.rect)
            .chain(self.symbols.iter_mut().map(|s| &mut s.rect))
            .chain(self.ends.iter_mut().map(|e| &mut e.rect))
            .chain(self.values.iter_mut().map(|v| &mut v.rect))
            .chain(self.texts.iter_mut().map(|t| &mut t.rect));
        for rect in rects {
            rect.x += dx;
            rect.y += dy;
        }
        for (x, y) in self.pipes.iter_mut().flat_map(|p| &mut p.points) {
            *x += dx;
            *y += dy;
        }
    }

    /// One line for each thing, for golden tests and for agents.
    pub fn to_text(&self) -> String {
        let mut out = format!(
            "screen {} \"{}\" {}x{}\n",
            self.id, self.title, self.width, self.height
        );
        // writing to a string cannot fail
        for (word, boxes) in [("frame", &self.frames), ("tile", &self.tiles)] {
            for b in boxes {
                let _ = writeln!(out, "{word} {} {}", b.id, b.rect);
            }
        }
        for s in &self.symbols {
            let _ = writeln!(out, "{} {} {}", s.kind, s.id, s.rect);
        }
        for b in &self.bars {
            let _ = writeln!(out, "node {} {}", b.id, b.rect);
        }
        for e in &self.ends {
            let word = if e.leaves { "to" } else { "from" };
            let _ = writeln!(out, "{word} {} {}", e.id, e.rect);
        }
        for p in &self.pipes {
            let arrow = if p.directed { "->" } else { "--" };
            let medium = p.medium.map_or("pipe", |m| m.word());
            let points: Vec<String> = p.points.iter().map(|(x, y)| format!("{x},{y}")).collect();
            let _ = writeln!(
                out,
                "{medium} {} {arrow} {}: {}",
                p.from,
                p.to,
                points.join(" ")
            );
        }
        for (word, points) in [("dots", &self.dots), ("crossings", &self.crossings)] {
            if !points.is_empty() {
                let points: Vec<String> = points.iter().map(|(x, y)| format!("{x},{y}")).collect();
                let _ = writeln!(out, "{word} {}", points.join(" "));
            }
        }
        for v in &self.values {
            let _ = writeln!(out, "value {} {}", v.tag, v.rect);
        }
        for t in &self.texts {
            let _ = writeln!(
                out,
                "text {:?} of {} {} \"{}\"",
                t.role, t.of, t.rect, t.text
            );
        }
        out
    }
}
