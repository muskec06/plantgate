// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `/api/reports`: which reports there are, and one of them for a page, a table or an agent.

use crate::failed;
use crate::http::{Answer, Request};
use crate::json::Json;
use stationowl_energy::report::{Report, day_text, label, local_text, origin};
use stationowl_energy::tree::{Line, Tree};
use stationowl_figures::Value;
use stationowl_runtime::energy::Trouble;
use stationowl_runtime::report::{Measured, Notable, Sheet, list, sheet};
use stationowl_runtime::services::What;
use stationowl_runtime::{Runtime, now};

/// Rows of each table for an agent, unless it asks for `all=1`.
const SHOWN: usize = 20;

pub fn reports(runtime: &Runtime, request: &Request) -> Answer {
    let Some(folder) = runtime.data() else {
        return Answer::text(404, "this server keeps no history (--data)");
    };
    let get = |key: &str| request.query.get(key).map(String::as_str);
    let plant = runtime.plant();
    let language = get("lang").unwrap_or_default();
    let format = get("format");
    let (kind, body) = match get("name") {
        None => {
            let told = plant.in_language(language);
            let table = match list(folder, &told) {
                Ok(table) => table,
                Err(e) => return failed(&e),
            };
            match format {
                Some("csv") => ("text/csv; charset=utf-8", table.to_csv()),
                Some("text") => ("text/plain; charset=utf-8", table.to_text(usize::MAX)),
                _ => {
                    let keys = ["name", "label", "each", "first", "last"];
                    let all = Json::object(|j| {
                        j.list("reports", &table.rows, |j, row| {
                            for (key, cell) in keys.iter().zip(row) {
                                j.text(key, cell);
                            }
                        });
                    });
                    ("application/json", all)
                }
            }
        }
        Some(name) => {
            let sheet = match sheet(folder, plant, language, name, get("at"), now()) {
                Ok(sheet) => sheet,
                Err(Trouble::Question(text)) => return Answer::text(400, &text),
                Err(Trouble::Disk(e)) => return failed(&e),
            };
            let limit = match get("all") {
                None | Some("0") => SHOWN,
                _ => usize::MAX,
            };
            match format {
                Some("csv") => ("text/csv; charset=utf-8", sheet.csv(plant).to_csv()),
                Some("text") => ("text/plain; charset=utf-8", sheet.text(plant, limit)),
                _ => ("application/json", told(runtime, language, &sheet)),
            }
        }
    };
    Answer::Whole {
        status: 200,
        kind,
        body,
    }
}

/// What is behind the third digit is noise.
fn round(value: f64) -> f64 {
    (value * 1e3).round() / 1e3
}

fn told(runtime: &Runtime, language: &str, sheet: &Sheet) -> String {
    let plant = runtime.plant().in_language(language);
    let when = |time| local_text(sheet.clock, time);
    Json::object(|j| {
        j.text("name", &sheet.report.name);
        j.text("label", &sheet.report.label);
        j.text("each", sheet.report.each.word());
        j.text("at", &day_text(sheet.window.from));
        if sheet.before {
            j.text("before", &day_text(sheet.window.before));
        }
        if sheet.after {
            j.text("after", &day_text(sheet.window.after));
        }
        j.text("from", &when(sheet.from));
        j.text("to", &when(sheet.to));
        j.text("clock", &sheet.clock.to_string());
        j.flag("whole", sheet.whole);
        j.number("known", round(sheet.known));
        j.list("notable", &sheet.notable, notable);
        let lines = sheet.energy.as_ref().map_or(Vec::new(), |(tree, energy)| {
            let sums = energy.sums.first().into_iter().flatten();
            let lines = energy.lines.iter().zip(sums);
            lines
                .map(|((depth, line), sum)| (tree, *depth, *line, *sum))
                .collect()
        });
        j.list(
            "energy",
            lines,
            |j, (tree, depth, line, sum): (&Tree, usize, Line, _)| {
                j.whole("depth", depth as i64);
                j.text("label", &label(&plant, tree, line));
                j.text("after", &Report::fed_by(tree, line));
                match line {
                    Line::Point(i) => {
                        j.text("id", tree.points[i].id.as_str());
                        j.text("origin", origin(tree.points[i].origin));
                    }
                    Line::Rest(_) => j.text("origin", "rest"),
                }
                j.number("taken", round(sum.taken));
                j.number("given", round(sum.given));
                j.number("reactive", sum.reactive.map(round));
                j.number("known", round(sum.known));
                j.number("unsure", round(sum.unsure));
            },
        );
        j.list("alarms", &sheet.alarms, |j, alarm| {
            j.text("id", &alarm.id);
            j.text("text", &alarm.label);
            j.text("priority", &alarm.priority);
            j.whole("raised", i64::from(alarm.of.raised));
            j.whole("on", alarm.of.on);
            j.whole("acknowledged", i64::from(alarm.of.acknowledged));
            j.whole("waited", alarm.of.waited);
            j.whole("longest", alarm.of.longest);
            j.flag("open", alarm.of.open);
        });
        j.list("machines", &sheet.machines, |j, machine| {
            j.text("id", &machine.id);
            j.text("label", &machine.label);
            j.whole("ran", machine.ran);
            j.whole("starts", i64::from(machine.starts));
            j.number("known", round(machine.known));
        });
        j.list("devices", &sheet.devices, |j, (place, outage)| {
            j.text("place", place);
            j.whole("lost", i64::from(outage.lost));
            j.whole("away", outage.away);
            j.flag("open", outage.open);
        });
        j.list("values", &sheet.values, |j, value| {
            measured(j, value, &|time| when(time));
        });
        j.list("services", &sheet.services, |j, one| {
            j.text("id", one.service.id.as_str());
            j.text("text", &one.service.text);
            match &one.what {
                What::Due { open } => j.flag("open", *open),
                What::Done(done) => {
                    j.text("at", &when(done.at));
                    j.text("by", &done.by);
                    j.text("note", &done.note);
                }
            }
        });
    })
}

fn notable(j: &mut Json, one: &Notable) {
    match one {
        Notable::Unseen(part) => {
            j.text("what", "unseen");
            j.number("part", round(*part));
        }
        Notable::Often(id, n) => {
            j.text("what", "often");
            j.text("id", id);
            j.whole("times", i64::from(*n));
        }
        Notable::Long(id, time) => {
            j.text("what", "long");
            j.text("id", id);
            j.whole("time", *time);
        }
        Notable::Open(n) => {
            j.text("what", "open");
            j.whole("times", *n as i64);
        }
        Notable::Due(n) => {
            j.text("what", "due");
            j.whole("times", *n as i64);
        }
        Notable::Away(place, time) => {
            j.text("what", "away");
            j.text("id", place);
            j.whole("time", *time);
        }
    }
}

fn measured(j: &mut Json, value: &Measured, when: &dyn Fn(i64) -> String) {
    j.text("id", &value.id);
    j.text("label", &value.label);
    j.text("unit", &value.unit);
    j.whole("digits", value.digits as i64);
    let mut extreme = |keys: [&str; 2], value: Option<Value>| {
        if let Some(value) = value {
            j.number(keys[0], value.value);
            j.text(keys[1], &when(value.time));
        }
    };
    extreme(["lowest", "lowest_at"], value.lowest);
    extreme(["highest", "highest_at"], value.highest);
    j.number("mean", value.mean);
    j.number("known", round(value.known));
}
