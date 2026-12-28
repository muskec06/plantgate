// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `plantgate render`: the process screens.

use crate::{print, usage};
use plantgate_core::model::Plant;
use plantgate_layout::screens;
use std::process::ExitCode;

pub fn render(plant: &Plant, settings: &[(&str, &str)], text: bool) -> ExitCode {
    if !text {
        return usage("'render' only knows --text yet");
    }
    let wanted = settings.iter().find(|(key, _)| *key == "--screen");
    let all = screens(plant);
    let chosen: Vec<String> = all
        .iter()
        .filter(|s| wanted.is_none_or(|(_, id)| s.id == *id))
        .map(|s| s.outline())
        .collect();
    if let (Some((_, id)), true) = (wanted, chosen.is_empty()) {
        return usage(&format!("there is no screen '{id}'"));
    }
    print(&chosen.join("\n"))
}
