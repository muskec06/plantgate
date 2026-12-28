// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `plantgate plan`: what a changed model does to a plant that has been running with the old one.

use crate::{Checked, count, print, verify};
use plantgate_core::model::diff::{Change, diff};
use std::process::ExitCode;

pub fn plan(old: &Checked, new: &Checked, path: &str, limit: usize) -> ExitCode {
    let differences = diff(&old.plant, &new.plant);
    let mut means: Vec<String> = differences
        .iter()
        .filter_map(|d| d.meaning.clone())
        .collect();
    let before: Vec<String> = old.findings().into_iter().map(|d| d.message).collect();
    let findings = new.findings().into_iter().map(|d| d.message);
    means.extend(
        findings
            .filter(|m| !before.contains(m))
            .map(|m| format!("review: {m}")),
    );
    match verify::unmet(&new.plant, path) {
        Ok(unmet) => means.extend(
            unmet
                .into_iter()
                .map(|one| format!("requirement not met: {one}")),
        ),
        Err(code) => return code,
    }
    if differences.is_empty() && means.is_empty() {
        return print(if old.plant == new.plant {
            "plan: no difference\n"
        } else {
            "plan: only the order of the lines or the templates differ\n"
        });
    }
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
    print(&format!(
        "{out}plan: {} added, {} removed, {} changed, {}\n",
        of(Change::Added),
        of(Change::Removed),
        of(Change::Changed),
        count(consequences, "consequence")
    ))
}
