// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl stats`: what a plant consists of, in a few lines.

use stationowl_core::lang::Files;
use stationowl_core::lists::{Table, names};
use stationowl_core::model::{Kind, Plant, Priority, Tag};
use std::collections::HashMap;
use std::process::ExitCode;
use std::time::Duration;

/// `high 2, low 1`, without the zeros.
fn by_word<T: Copy + ToString>(all: &[T], count: impl Fn(T) -> usize) -> String {
    let counted = all.iter().map(|t| (t.to_string(), count(*t)));
    let words: Vec<String> = (counted.filter(|(_, n)| *n > 0))
        .map(|(word, n)| format!("{word} {n}"))
        .collect();
    words.join(", ")
}

pub fn print(plant: &Plant, files: &Files, time: Duration, limit: usize) -> ExitCode {
    let source_lines = (files.iter().flat_map(|(_, text)| text.lines()))
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .count();
    let measures = plant.tags.iter().filter(|t| matches!(t, Tag::Measure(_)));
    let measures = measures.count();
    let kinds = by_word(Kind::ALL, |k| plant.equipment_by_kind(k).count());
    let priorities = by_word(Priority::ALL, |p| {
        plant.alarms.iter().filter(|a| a.priority == p).count()
    });
    let mut lines = vec![
        format!("plant: {}", plant.label),
        format!("source lines: {source_lines}"),
        format!("units: {}", plant.units.len()),
        format!("nodes: {}", plant.nodes.len()),
        format!("equipment: {} ({kinds})", plant.equipment.len()),
        format!("connections: {}", plant.connections.len()),
        format!(
            "tags: {} (measure {measures}, state {})",
            plant.tags.len(),
            plant.tags.len() - measures
        ),
        format!("alarms: {} ({priorities})", plant.alarms.len()),
        format!("sources: {}", plant.sources.len()),
        format!("resolved in: {:.1} ms", time.as_secs_f64() * 1000.0),
    ];
    let labels = plant.labels();
    for language in plant.texts.keys() {
        let done = |text: &&&str| plant.translate(language, text) != **text;
        let done = labels.iter().filter(done).count();
        lines.push(format!("texts in {language}: {done} of {}", labels.len()));
    }
    for line in &mut lines {
        *line = line.replace(" ()", "").trim_end().to_string();
    }
    crate::print(&(lines.join("\n") + "\n\n" + &units(plant).to_text(limit)))
}

/// What each unit holds directly, nested units apart.
fn units(plant: &Plant) -> Table {
    let mut counts: HashMap<String, [usize; 3]> = HashMap::new();
    let equipment = plant.equipment.iter().map(|e| (&e.id, 0));
    let tags = plant.tags.iter().map(|t| (t.id(), 1));
    let alarms = plant.alarms.iter().map(|a| (&a.tag, 2));
    for (id, column) in equipment.chain(tags).chain(alarms) {
        if let Some(unit) = id.parent() {
            counts.entry(unit.to_string()).or_default()[column] += 1;
        }
    }
    let row = |id: String, label: String| {
        let n = counts.get(&id).copied().unwrap_or_default();
        let [equipment, tags, alarms] = n.map(|n| n.to_string());
        vec![id, equipment, tags, alarms, label]
    };
    Table {
        columns: names(&["unit", "equipment", "tags", "alarms", "label"]),
        rows: (plant.units.iter())
            .map(|u| row(u.id.to_string(), u.label.clone()))
            .collect(),
    }
}
