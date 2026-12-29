// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A changed plant for a running server: `POST /api/model`. It changes what is watched and shown;
//! nothing is written to a device (D-010).

use crate::http::{Answer, Request};
use crate::json::{Field, Json};
use crate::session::Who;
use crate::{Now, Site, fields, json, languages};
use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Plant;
use stationowl_revisions::{add, id, last, withdraw};
use stationowl_runtime::{Addresses, date, now};
use stationowl_users::Role;
use std::io;
use std::sync::{Arc, PoisonError};

/// Where the devices of a changed plant are.
pub struct Prepared {
    /// Other addresses for its devices, as in the options of a runtime.
    pub addresses: Addresses,
    /// Called when the plant runs.
    pub done: Box<dyn FnOnce() + Send>,
}

/// Asked before a plant is taken over; an error keeps the old one.
pub type Prepare = Box<dyn Fn(&Plant) -> io::Result<Prepared> + Send + Sync>;

/// Longest reason, in characters.
const REASON: usize = 300;
/// Most mistakes of a model that are told.
const MISTAKES: usize = 10;

pub fn apply(site: &Site, request: &Request, who: &Who) -> Answer {
    let fields = match fields(request) {
        Ok(fields) => fields,
        Err(answer) => return answer,
    };
    let text = |key: &str| match fields.get(key) {
        Some(Field::Text(text)) => Some(text.as_str()),
        _ => None,
    };
    let by = match who {
        Who::User(user) if user.role >= Role::Admin => Some(user.name.as_str()),
        Who::User(_) => return Answer::text(403, "this needs the role admin"),
        Who::Anybody | Who::Nobody => text("by"),
    };
    let line = |text: &str, most: usize| {
        !text.is_empty() && text.chars().count() <= most && !text.chars().any(char::is_control)
    };
    let Some(by) = by.map(str::trim).filter(|by| line(by, 64)) else {
        return Answer::text(400, "'by' must say who does it, in up to 64 characters");
    };
    let Some(reason) = text("reason").map(str::trim).filter(|r| line(r, REASON)) else {
        return Answer::text(400, "'reason' must say why, in one line");
    };
    let (Some(model), Some(after)) = (text("model"), text("after")) else {
        return Answer::text(
            400,
            "send 'model', the text, and 'after', the id of the old one",
        );
    };
    // one at a time; everybody else goes on reading in the meantime
    let _one = site.applying.lock().unwrap_or_else(PoisonError::into_inner);
    let old = site.now();
    if old.id != after {
        let text = "another plant runs by now; look at the plan again";
        return Answer::text(409, text);
    }
    if old.id == id(model) {
        return Answer::text(409, "this is what runs already");
    }
    let Some(data) = old.runtime.data().cloned() else {
        return Answer::text(409, "this server keeps nothing (--data)");
    };
    let files = Files::single("model", model);
    let outcome = compile(&files);
    let Some(plant) = outcome.plant else {
        let mistakes = outcome.diagnostics.iter().take(MISTAKES);
        let mistakes: Vec<String> = mistakes.map(|d| d.render(&files)).collect();
        return Answer::text(400, &mistakes.join("\n"));
    };
    if plant.sources.is_empty() {
        return Answer::text(
            400,
            "this plant has no source, so there is nothing to collect",
        );
    }
    let failed = |e: &io::Error| Answer::text(500, &format!("the old plant goes on: {e}"));
    let told = languages(&plant);
    let prepared = match (site.prepare)(&plant) {
        Ok(prepared) => prepared,
        Err(e) => return failed(&e),
    };
    let time = date::iso(now());
    let kept = match last(&data) {
        // the first change: what has run until now is kept too
        Ok(None) => add(&data, &old.model, &time, "", "before the first change").map(|_| ()),
        Ok(Some(_)) => Ok(()),
        Err(e) => Err(e),
    };
    let revision = match kept.and_then(|()| add(&data, model, &time, by, reason)) {
        Ok(revision) => revision,
        Err(e) => return failed(&e),
    };
    // from here on nobody acts on the old plant any more
    let mut place = site.now.write().unwrap_or_else(PoisonError::into_inner);
    let changed = old
        .runtime
        .change(plant, &prepared.addresses, by, revision.number);
    let runtime = match changed {
        Ok(runtime) => runtime,
        Err(e) => {
            drop(place);
            return match withdraw(&data, &revision) {
                Ok(()) => failed(&e),
                Err(worse) => failed(&io::Error::other(format!(
                    "{e}; revision {} could not be taken back: {worse}",
                    revision.number
                ))),
            };
        }
    };
    let next = Now {
        runtime: Arc::new(runtime),
        id: id(model),
        model: model.to_string(),
        revision: revision.number,
        simulated: old.simulated,
        languages: told,
    };
    let answer = json(Json::object(|j| {
        j.whole("revision", next.revision);
        j.text("id", &next.id);
    }));
    *place = Arc::new(next);
    drop(place);
    (prepared.done)();
    answer
}
