// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `/api/energy`: the report of `stationowl energy`, for a page, a table or an agent.

use crate::failed;
use crate::http::{Answer, Request};
use crate::json::Json;
use stationowl_core::model::Plant;
use stationowl_energy::report::{Report, label, origin};
use stationowl_energy::tree::{Line, Tree};
use stationowl_runtime::energy::{Question, Trouble, report};
use stationowl_runtime::{Runtime, now};

pub fn energy(runtime: &Runtime, plant: &Plant, request: &Request) -> Answer {
    let Some(folder) = runtime.data() else {
        return Answer::text(404, "this server keeps no history (--data)");
    };
    let get = |key: &str| request.query.get(key).map(String::as_str);
    let question = Question {
        from: get("from"),
        to: get("to"),
        by: get("by").unwrap_or_default(),
        of: get("of").unwrap_or_default(),
    };
    runtime.save_energy();
    let (tree, report) = match report(folder, plant, &question, now()) {
        Ok(found) => found,
        Err(Trouble::Question(text)) => return Answer::text(400, &text),
        Err(Trouble::Disk(e)) => return failed(&e),
    };
    let (kind, body) = match get("format") {
        Some("csv") => ("text/csv; charset=utf-8", report.csv(plant, &tree).to_csv()),
        Some("text") => {
            let table = report.table(plant, &tree).to_text(usize::MAX);
            (
                "text/plain; charset=utf-8",
                format!("{}\n{table}", report.span()),
            )
        }
        _ => ("application/json", told(plant, &tree, &report)),
    };
    Answer::Whole {
        status: 200,
        kind,
        body,
    }
}

fn told(plant: &Plant, tree: &Tree, report: &Report) -> String {
    Json::object(|j| {
        j.whole("from", report.from);
        j.whole("to", report.to);
        j.text("clock", &report.clock.to_string());
        j.flag("shifts", !plant.shifts.is_empty());
        j.flag("tariffs", !plant.tariffs.is_empty());
        j.list("lines", &report.lines, |j, (depth, line)| {
            j.whole("depth", *depth as i64);
            j.text("label", &label(plant, tree, *line));
            j.text("after", &Report::fed_by(tree, *line));
            match line {
                Line::Point(i) => {
                    j.text("id", tree.points[*i].id.as_str());
                    j.text("origin", origin(tree.points[*i].origin));
                }
                Line::Rest(_) => j.text("origin", "rest"),
            }
        });
        let groups = report.groups.iter().zip(&report.sums);
        j.list("groups", groups, |j, (group, sums)| {
            let mut periods = plant.shifts.iter().chain(&plant.tariffs);
            let period = periods.find(|p| p.name == group.period);
            j.text("time", &group.time);
            j.text("period", &group.period);
            j.text("label", period.map_or("", |p| &p.label));
            j.list("sums", sums, |j, sum| {
                // what is behind the third digit is noise
                let round = |v: f64| (v * 1e3).round() / 1e3;
                j.number("taken", round(sum.taken));
                j.number("given", round(sum.given));
                j.number("reactive", sum.reactive.map(round));
                j.number("known", round(sum.known));
                j.number("unsure", round(sum.unsure));
                j.whole("restarts", i64::from(sum.restarts));
            });
        });
    })
}
