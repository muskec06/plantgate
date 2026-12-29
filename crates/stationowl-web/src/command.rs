// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Carries what the page wants commanded to the commander, and shows what was commanded. This
//! server cannot write to a device, and it cannot say on its own that somebody may command: the
//! commander asks for the password itself (D-089).

use crate::http::{Answer, Request};
use crate::json::{Field, Json};
use crate::session::Who;
use crate::{Now, fields, json};
use stationowl_revisions::commands;
use stationowl_revisions::door::{self, Lost};

/// What can be asked for with `POST /api/command/…`.
const ACTS: [&str; 7] = [
    "enter", "look", "select", "confirm", "drop", "result", "leave",
];
/// Entries of the journal at once.
const MOST: usize = 1000;

pub fn act(path: &str) -> Option<&str> {
    let act = path.strip_prefix("/api/command/")?;
    ACTS.contains(&act).then_some(act)
}

/// The first line is one word, the others are fields.
fn told(said: Result<Vec<String>, Lost>) -> Answer {
    let said = said.unwrap_or_else(|lost| {
        let word = match lost {
            Lost::Absent => "absent",
            Lost::Unsure => "unsure",
        };
        vec![word.to_string()]
    });
    json(Json::object(|j| {
        j.text("answer", said.first().map_or("", String::as_str));
        j.list("lines", said.iter().skip(1), |j, line| {
            j.texts("fields", line.split('\t'));
        });
    }))
}

/// `GET /api/command`: whether the one who is signed in may command.
pub fn may(now: &Now, who: &Who) -> Answer {
    let (Who::User(user), Some(data)) = (who, now.runtime.data()) else {
        return told(Ok(vec!["no".to_string()]));
    };
    told(door::ask(data, &["may", "", "", &user.name]))
}

pub fn carry(now: &Now, request: &Request, who: &Who, act: &str) -> Answer {
    let fields = match fields(request) {
        Ok(fields) => fields,
        Err(answer) => return answer,
    };
    let (Who::User(user), Some(data)) = (who, now.runtime.data()) else {
        return Answer::text(403, "nobody commands who is not signed in");
    };
    let text = |key: &str| match fields.get(key) {
        Some(Field::Text(text)) => text.as_str(),
        _ => "",
    };
    let more = ["lang", "secret", "equipment", "command"].map(text);
    if more.iter().any(|t| t.contains(['\n', '\r'])) {
        return Answer::text(400, "each field is one line");
    }
    let [language, secret, equipment, command] = more;
    let question = [
        act, &now.id, language, &user.name, secret, equipment, command,
    ];
    told(door::ask(data, &question))
}

/// `GET /api/commands`: the last steps, oldest first.
pub fn journal(now: &Now, request: &Request) -> Answer {
    let most = request.query.get("most");
    let most = most.map_or(Some(MOST), |m| m.parse().ok());
    let Some(most) = most.filter(|m| (1..=MOST).contains(m)) else {
        return Answer::text(400, "most is a number from 1 to 1000");
    };
    let journal = now.runtime.data().map(|data| commands::read(data));
    let journal = match journal.transpose() {
        Ok(journal) => journal.unwrap_or_default(),
        Err(e) => return Answer::text(500, &format!("{}: {e}", commands::FILE)),
    };
    let first = journal.entries.len().saturating_sub(most);
    json(Json::object(|j| {
        j.texts("faults", journal.faults.iter().map(String::as_str));
        j.list("entries", &journal.entries[first..], |j, entry| {
            j.text("time", &entry.time);
            j.text("by", &entry.by);
            j.text("command", &entry.command);
            j.text("what", &entry.what);
            j.text("text", &entry.text);
        });
    }))
}
