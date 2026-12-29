// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Process screens derived from the plant: what is on which screen, where it stands and how the
//! pipes run. The author never writes a coordinate (D-005).

mod build;
mod cards;
mod graph;
mod joints;
mod quality;
mod scene;
mod screens;
pub mod text;

pub use build::scene;
pub use cards::cards;
pub use quality::{Quality, quality};
pub use scene::{Box, PageEnd, Pipe, Point, Rect, Role, Scene, Symbol, Text, Value};
pub use screens::{Content, End, Link, OVERVIEW, Part, Screen, screens};
