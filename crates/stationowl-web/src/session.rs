// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Signing in and out. Without a file of users everybody on this computer may do everything.

#![expect(
    clippy::disallowed_methods,
    reason = "the users are told the time here"
)]

use crate::http::{Answer, Request};
use crate::json::{Field, Json};
use crate::{fields, json};
use stationowl_runtime::{Change, Runtime};
use stationowl_users::{Denied, LONGEST, Role, User, Users};
use std::time::Instant;

/// Who asks.
pub enum Who {
    /// Nobody has to sign in here.
    Anybody,
    Nobody,
    User(User),
}

/// Browsers send a cookie to every port of a computer, so its name holds the port.
fn cookie_name(request: &Request) -> String {
    let host = request.headers.get("host").map_or("", String::as_str);
    let port = host.rsplit(':').next().unwrap_or_default();
    format!("stationowl-{}", port.parse::<u16>().unwrap_or(80))
}

/// The secret that came with a request.
pub fn token(request: &Request) -> &str {
    let name = cookie_name(request);
    let cookies = request.headers.get("cookie").map_or("", String::as_str);
    let mut pairs = cookies.split(';').filter_map(|c| c.trim().split_once('='));
    pairs
        .find(|(n, _)| *n == name)
        .map_or("", |(_, value)| value)
}

pub fn who(users: Option<&Users>, request: &Request) -> Who {
    match users.filter(|u| u.required()) {
        None => Who::Anybody,
        Some(users) => match users.who(token(request), Instant::now()) {
            Some(user) => Who::User(user),
            None => Who::Nobody,
        },
    }
}

fn told(who: &Who) -> String {
    Json::object(|j| {
        j.flag("required", !matches!(who, Who::Anybody));
        if let Who::User(user) = who {
            j.text("name", &user.name);
            j.text("role", user.role.word());
            j.flag("operate", user.role >= Role::Operate);
        }
    })
}

/// `/api/session` and `/api/session/end`.
pub fn route(users: Option<&Users>, runtime: &Runtime, request: &Request) -> Answer {
    let end = request.path == "/api/session/end";
    if request.method == "GET" && !end {
        return json(told(&who(users, request)));
    }
    if request.method != "POST" {
        return Answer::text(405, "POST here, or GET /api/session");
    }
    let fields = match fields(request) {
        Ok(fields) => fields,
        Err(answer) => return answer,
    };
    let Some(users) = users.filter(|u| u.required()) else {
        return Answer::text(409, "nobody has to sign in here");
    };
    let cookie = |value: &str, age: u64| {
        let name = cookie_name(request);
        format!("{name}={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={age}")
    };
    if end {
        if let Some(name) = users.sign_out(token(request)) {
            runtime.person(&name, Change::SignedOut);
        }
        return Answer::Cookie {
            cookie: cookie("", 0),
            body: told(&Who::Nobody),
        };
    }
    let (Some(Field::Text(name)), Some(Field::Text(password))) =
        (fields.get("name"), fields.get("password"))
    else {
        return Answer::text(400, "send {\"name\": NAME, \"password\": PASSWORD}");
    };
    let name = name.trim();
    let clock = Instant::now();
    match users.sign_in(name, password, clock) {
        Ok(token) => {
            // one browser, one session
            users.sign_out(self::token(request));
            runtime.person(name, Change::SignedIn);
            let who = users.who(&token, clock).map_or(Who::Nobody, Who::User);
            Answer::Cookie {
                cookie: cookie(&token, LONGEST.as_secs()),
                body: told(&who),
            }
        }
        Err(denied) => {
            if let Denied::Wrong { known } = denied {
                // what is no user's name may be a password in the wrong field
                runtime.person(if known { name } else { "?" }, Change::Refused);
            }
            let status = match denied {
                Denied::Wrong { .. } => 401,
                Denied::Wait(_) => 429,
            };
            Answer::text(status, &denied.to_string())
        }
    }
}

/// Whether an endless answer may go on. A page that is open keeps its session alive.
pub fn goes_on(users: Option<&Users>, token: &str) -> bool {
    users.is_none_or(|u| !u.required() || u.who(token, Instant::now()).is_some())
}
