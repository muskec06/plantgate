// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl plan`: what a changed model does to a plant that has been running with the old one.

use crate::remote::Running;
use crate::{Checked, count, tell, verify};
use stationowl_core::lists::{Table, names};
use stationowl_core::model::Plant;
use stationowl_core::model::diff::{Change, Difference, diff};
use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

/// What a change means that no single difference tells: `alarm`, `review` or `requirement`.
type Notes = Vec<(&'static str, String)>;

/// Prints the plan; the number of requirements that are not met.
pub fn plan(
    old: &Checked,
    new: &Checked,
    path: Option<&str>,
    running: Option<&Running>,
    csv: bool,
    limit: usize,
) -> Result<usize, ExitCode> {
    let mut differences = diff(&old.plant, &new.plant);
    differences.extend(screens(&old.plant, &new.plant));
    differences.sort_by_key(|d| d.change);

    let there: BTreeSet<_> = new.plant.alarms.iter().map(|a| &a.id).collect();
    let gone = old.plant.alarms.iter().filter(|a| !there.contains(&a.id));
    let missed: Notes = gone
        .filter_map(|a| Some(("alarm", running?.concern(a)?)))
        .collect();
    let before: Vec<String> = old.findings().into_iter().map(|d| d.message).collect();
    let findings = new.findings().into_iter().map(|d| d.message);
    let findings = findings.filter(|m| !before.contains(m));
    let mut later: Notes = findings.map(|m| ("review", m)).collect();
    let mut unmet = Vec::new();
    if let Some(path) = path {
        unmet = verify::unmet(&new.plant, path)?;
    }
    let faults = unmet.len();
    later.extend(unmet.into_iter().map(|one| ("requirement", one)));
    if csv {
        tell(&table(&differences, &missed, &later).to_csv())?;
        return Ok(faults);
    }
    if differences.is_empty() && later.is_empty() {
        tell(if old.plant == new.plant {
            "plan: no difference\n"
        } else {
            "plan: only the order of the lines or the templates differ\n"
        })?;
        return Ok(faults);
    }

    let mut means: Vec<String> = missed.into_iter().map(|(_, text)| text).collect();
    means.extend(differences.iter().filter_map(|d| d.meaning.clone()));
    means.extend(later.into_iter().map(|(kind, text)| match kind {
        "requirement" => format!("requirement not met: {text}"),
        _ => format!("{kind}: {text}"),
    }));
    let mut out = String::new();
    let mut list = |title: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            out += &format!("{title}\n");
            for line in lines.iter().take(limit) {
                out += &format!("  {line}\n");
            }
            if lines.len() > limit {
                out += &format!("  … {} more (--all)\n", lines.len() - limit);
            }
        }
    };
    let consequences = means.len();
    list("what it means", means);
    list(
        "what is different",
        differences.iter().map(ToString::to_string).collect(),
    );
    let of = |change| differences.iter().filter(|d| d.change == change).count();
    tell(&format!(
        "{out}plan: {} added, {} removed, {} changed, {}\n",
        of(Change::Added),
        of(Change::Removed),
        of(Change::Changed),
        count(consequences, "consequence")
    ))?;
    Ok(faults)
}

/// Screens that come, go or look different.
fn screens(old: &Plant, new: &Plant) -> Vec<Difference> {
    let drawn = |plant: &Plant| -> BTreeMap<_, _> {
        let all = stationowl_layout::screens(plant);
        let scene = stationowl_layout::scene;
        all.iter().map(|s| (s.id.clone(), scene(s))).collect()
    };
    let (before, after) = (drawn(old), drawn(new));
    let ids: BTreeSet<_> = before.keys().chain(after.keys()).collect();
    let change = |id: &String| match (before.get(id), after.get(id)) {
        (Some(a), Some(b)) => (a != b).then_some(Change::Changed),
        (Some(_), None) => Some(Change::Removed),
        (None, _) => Some(Change::Added),
    };
    let difference = |id: &String| {
        Some(Difference {
            change: change(id)?,
            kind: "screen",
            id: id.clone(),
            fields: Vec::new(),
            meaning: None,
        })
    };
    ids.into_iter().filter_map(difference).collect()
}

/// One row per changed field; notes stand in the last column.
fn table(differences: &[Difference], missed: &Notes, later: &Notes) -> Table {
    let note = |(kind, text): &(&str, String)| {
        let mut row = vec![String::new(); 7];
        row[0] = "note".into();
        row[1] = kind.to_string();
        row[6].clone_from(text);
        row
    };
    let mut rows: Vec<Vec<String>> = missed.iter().map(note).collect();
    for d in differences {
        let change = match d.change {
            Change::Removed => "removed",
            Change::Added => "added",
            Change::Changed => "changed",
        };
        let row = |field: &str, before: &str, after: &str| {
            let meaning = d.meaning.clone().unwrap_or_default();
            let cells = [change, d.kind, &d.id, field, before, after];
            let mut cells: Vec<String> = cells.iter().map(ToString::to_string).collect();
            cells.push(meaning);
            cells
        };
        if d.fields.is_empty() {
            rows.push(row("", "", ""));
        }
        rows.extend(d.fields.iter().map(|(field, a, b)| row(field, a, b)));
    }
    rows.extend(later.iter().map(note));
    Table {
        columns: names(&[
            "change", "kind", "id", "field", "before", "after", "meaning",
        ]),
        rows,
    }
}
