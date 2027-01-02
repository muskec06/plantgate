// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `/api/services`: what has to be done on the machines, and writing down that it was.

use crate::http::{Answer, Request};
use crate::json::{Field, Json};
use crate::{Who, acting, failed, fields, json, text};
use stationowl_core::model::Plant;
use stationowl_core::model::service::Service;
use stationowl_energy::report::{day_text, local_text};
use stationowl_runtime::energy::Trouble;
use stationowl_runtime::services::{self, Book, Said, Standing, State};
use stationowl_runtime::{Runtime, now};

const DONE: &str = "/api/services/done";
const BACK: &str = "/api/services/take-back";
/// Rows for an agent, unless it asks for `all=1`.
const SHOWN: usize = 20;
/// Entries of an equipment for the page, the newest.
const ENTRIES: usize = 200;

pub fn is_act(path: &str) -> bool {
    [DONE, BACK].contains(&path)
}

pub fn services(runtime: &Runtime, plant: &Plant, request: &Request) -> Answer {
    if runtime.data().is_none() {
        return Answer::text(404, "this server keeps no history (--data)");
    }
    let get = |key: &str| request.query.get(key).map(String::as_str);
    let (mut all, book) = match runtime.services(plant) {
        Ok(found) => found,
        Err(e) => return failed(&e),
    };
    let of = get("of");
    if let Some(of) = of {
        all.retain(|(s, _)| s.id.as_str() == of || s.equipment.as_str() == of);
        if all.is_empty() && get("format").is_some() {
            return Answer::text(404, &format!("there are no services of '{of}'"));
        }
    }
    let count = |state| all.iter().filter(|(_, s)| s.state == state).count() as i128;
    let (due, soon) = (count(State::Due), count(State::Soon));
    let (kind, body) = match get("format") {
        Some("csv") => (
            "text/csv; charset=utf-8",
            services::csv(plant, &all).to_csv(),
        ),
        Some("text") => {
            let limit = match get("all") {
                None | Some("0") => SHOWN,
                _ => usize::MAX,
            };
            let mut out = services::table(plant, &all).to_text(limit);
            for (service, _) in all.iter().filter(|_| of.is_some()) {
                let entries = services::entries(plant, &book, service.id.as_str());
                if !entries.rows.is_empty() {
                    out += &format!("\n{}\n{}", service.id, entries.to_text(limit));
                }
            }
            ("text/plain; charset=utf-8", out)
        }
        _ => {
            return json(Json::object(|j| {
                j.whole("due", due);
                j.whole("soon", soon);
                if get("count").is_some() {
                    return;
                }
                let clock = plant.clock.unwrap_or_default();
                j.text("today", &day_text(clock.local(now()).0));
                j.text("clock", &clock.to_string());
                j.list("services", &all, |j, (service, standing)| {
                    told(j, runtime, plant, service, standing);
                });
                if of.is_some() {
                    entries(j, plant, &book, &all);
                }
            }));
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

fn told(j: &mut Json, runtime: &Runtime, plant: &Plant, service: &Service, standing: &Standing) {
    let clock = plant.clock.unwrap_or_default();
    j.text("id", service.id.as_str());
    j.text("equipment", service.equipment.as_str());
    j.text("text", &service.text);
    j.text("state", standing.state.word());
    if let Some(since) = standing.since {
        j.text("since", &local_text(clock, since));
    }
    if let Some(done) = &standing.done {
        j.whole("entry", done.number as i128);
        j.text("by", &done.by);
    }
    if let Some(counter) = services::counter(service) {
        // for whoever writes down what it shows
        let store = runtime.store();
        let now = store.place(counter).and_then(|at| {
            let (_, readings) = store.snapshot();
            readings.get(at)?.good()
        });
        j.number("counter", now);
    }
    j.list("limits", &standing.limits, |j, used| {
        j.whole("amount", used.every.amount);
        j.text("interval", &used.every.interval.to_string());
        j.number("used", round(used.used));
        j.number("part", round(used.part()));
        j.number("known", round(used.known));
        j.whole("jumps", used.jumps);
        if let Some(day) = used.day {
            j.text("day", &day_text(day));
        }
    });
}

/// Of these services, the newest first.
fn entries(j: &mut Json, plant: &Plant, book: &Book, all: &[(Service, Standing)]) {
    let clock = plant.clock.unwrap_or_default();
    let ours = |id: &str| all.iter().any(|(s, _)| s.id.as_str() == id);
    let mut own: Vec<_> = (book.entries.iter()).filter(|e| ours(&e.service)).collect();
    own.sort_by_key(|e| std::cmp::Reverse((e.done.at, e.done.number)));
    own.truncate(ENTRIES);
    j.list("entries", own, |j, entry| {
        j.whole("entry", entry.done.number as i128);
        j.text("service", &entry.service);
        j.text("at", &local_text(clock, entry.done.at));
        j.text("by", &entry.done.by);
        if let Some(hours) = entry.done.hours {
            j.number("hours", hours);
        }
        j.text("note", &entry.done.note);
        if let Some((by, _)) = &entry.back {
            j.text("back", by);
        }
    });
}

pub fn post(runtime: &Runtime, request: &Request, who: &Who, path: &str) -> Answer {
    let fields = match fields(request) {
        Ok(fields) => fields,
        Err(answer) => return answer,
    };
    let by = match acting(who, &fields) {
        Ok(by) => by,
        Err(answer) => return answer,
    };
    let number = |key: &str| match fields.get(key) {
        Some(Field::Number(number)) => Some(*number),
        _ => None,
    };
    let note = text(&fields, "note").unwrap_or_default();
    let done = if path == DONE {
        let Some(service) = text(&fields, "service") else {
            return Answer::text(400, "'service' must be the id of a service");
        };
        if fields.contains_key("hours") && number("hours").is_none() {
            return Answer::text(400, "'hours' must be a number");
        }
        let hours = number("hours").map(|hours| hours.to_string());
        let said = Said {
            by,
            at: text(&fields, "at"),
            hours: hours.as_deref(),
            note,
        };
        runtime.served(service, said)
    } else {
        let entry = number("entry").filter(|n| n.fract() == 0.0 && (1.0..1e9).contains(n));
        let Some(entry) = entry else {
            return Answer::text(400, "'entry' must be the number of an entry");
        };
        let entry = entry as usize;
        runtime.taken_back(entry, by, note).map(|_| entry)
    };
    match done {
        Ok(entry) => json(Json::object(|j| j.whole("entry", entry as i128))),
        Err(Trouble::Question(text)) => Answer::text(400, &text),
        Err(Trouble::Disk(e)) => failed(&e),
    }
}
