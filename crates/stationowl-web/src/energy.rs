// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `/api/energy`: the report of `stationowl energy`, for a page, a table or an agent.

use crate::failed;
use crate::http::{Answer, Request};
use crate::json::Json;
use stationowl_core::model::Plant;
use stationowl_core::model::calendar::Period;
use stationowl_energy::report::{By, Kind, Report, Window, day_text, label, origin};
use stationowl_energy::tree::{Line, Tree};
use stationowl_runtime::energy::{Question, Trouble, report, window};
use stationowl_runtime::{Runtime, now};

pub fn energy(runtime: &Runtime, plant: &Plant, request: &Request) -> Answer {
    let Some(folder) = runtime.data() else {
        return Answer::text(404, "this server keeps no history (--data)");
    };
    let get = |key: &str| request.query.get(key).map(String::as_str);
    let window = (get("span")).map(|span| window(plant, span, get("at"), now()));
    let window = match window.transpose() {
        Ok(window) => window,
        Err(e) => return trouble(&e),
    };
    let days = window.map(|w| (day_text(w.from), day_text(w.after)));
    let question = Question {
        from: days.as_ref().map(|d| d.0.as_str()).or(get("from")),
        to: days.as_ref().map(|d| d.1.as_str()).or(get("to")),
        by: get("by").unwrap_or_default(),
        of: get("of").unwrap_or_default(),
    };
    runtime.save_energy();
    let (tree, report) = match report(folder, plant, &question, now()) {
        Ok(found) => found,
        Err(e) => return trouble(&e),
    };
    let by = By::parse(question.by).unwrap_or_default();
    let (kind, body) = match get("format") {
        Some("csv") => ("text/csv; charset=utf-8", report.csv(plant, &tree).to_csv()),
        Some("text") => {
            let table = report.table(plant, &tree).to_text(usize::MAX);
            (
                "text/plain; charset=utf-8",
                format!("{}\n{table}", report.span()),
            )
        }
        _ => ("application/json", told(plant, &tree, &report, window, by)),
    };
    Answer::Whole {
        status: 200,
        kind,
        body,
    }
}

fn trouble(trouble: &Trouble) -> Answer {
    match trouble {
        Trouble::Question(text) => Answer::text(400, text),
        Trouble::Disk(e) => failed(e),
    }
}

fn told(plant: &Plant, tree: &Tree, report: &Report, window: Option<Window>, by: By) -> String {
    Json::object(|j| {
        if let Some(window) = window {
            let today = report.clock.local(now()).0;
            j.text("at", &day_text(window.from));
            j.text("before", &day_text(window.before));
            if window.after <= today {
                j.text("after", &day_text(window.after));
            }
        }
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
        let periods: &[Period] = match by.period {
            None => &[],
            Some(Kind::Shift) => &plant.shifts,
            Some(Kind::Tariff) => &plant.tariffs,
        };
        j.list("periods", periods, |j, period| {
            j.text("id", &period.name);
            j.text("label", &period.label);
        });
        let groups = report.groups.iter().zip(&report.lengths).zip(&report.sums);
        j.list("groups", groups, |j, ((group, length), sums)| {
            j.text("time", &group.time);
            j.whole("length", *length);
            j.text("period", &group.period);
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
