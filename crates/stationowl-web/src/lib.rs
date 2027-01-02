// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What a running plant says over HTTP: JSON for agents and pages, screens as SVG, and a stream
//! of changes. Alarms can be acknowledged and shelved; nothing here can reach a device (D-010).

mod apply;
mod command;
mod energy;
pub mod http;
pub mod json;
mod page;
mod past;
pub mod photo;
mod reports;
mod services;
mod session;

pub use apply::{Prepare, Prepared};
use http::{Answer, Request, Server};
use json::{Field, Json, flat};
use session::Who;
use stationowl_core::lang::{Files, compile};
use stationowl_core::lists::{Table, names};
use stationowl_core::model::diff::diff;
use stationowl_core::model::{Alarm, Id, Limit, Op, Plant, Tag};
use stationowl_layout::{Scene, cards, scene, screens};
use stationowl_revisions::Revision;
use stationowl_runtime::history::{Entry, journal, trend};
use stationowl_runtime::{
    Act, AlarmState, Change, Event, Millis, Quality, Reading, Refusal, Runtime, Status, Subject,
    date, now,
};
use stationowl_svg::{Live, Shown, parts, plain_svg, svg};
use stationowl_users::{Role, Users};
use std::collections::HashMap;
use std::io::{self, ErrorKind, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant};

/// Changes are collected for this long before they are sent.
const GATHER: Duration = Duration::from_millis(100);
/// Longest silence of a stream, so that both sides notice a dead connection.
const SILENCE: Duration = Duration::from_secs(10);
/// Most slots of a trend and most entries of the journal.
const MOST: usize = 5000;

const ADDRESSES: &str = "stationowl: the page for people is at /

GET  /api/plant                units, tags, alarms and screens
GET  /api/model                the text of the plant that runs, or revision=N
GET  /api/revisions            the plants that have run here, who, when and why; format=csv
POST /api/model                {\"model\": TEXT, \"after\": ID, \"reason\": WHY, \"by\": NAME}: runs it from now on
GET  /api/plan?old=N&new=N     what is different between two revisions and what it means
GET  /api/values               the present value of every tag, or of=ID,ID for some or their owners
GET  /api/alarms               alarms that are not normal, or all with ?all=1; format=csv
GET  /api/photo?of=ID          the photo of an equipment
GET  /api/history?tag=ID       lowest, highest and last value per slot; from, to, points
GET  /api/journal              alarm events; from, to, most, find, format=csv
GET  /api/energy               who took how much; by=hour|day|month, by=shift|tariff or both with a comma,
                              of=ID,ID; from, to in local time, or span=day|week|month|year at=DATE;
                              format=csv or text
GET  /api/reports              which reports there are; name=NAME gives the last one, or the one of at=DATE;
                              format=csv or text, which has all rows with all=1
GET  /api/services             what has to be done and how much is used up, what is due first; of=ID for a service
                              or an equipment and its entries; count=1 how many are due; format=csv or text
POST /api/services/done        {\"service\": ID, \"by\": NAME, \"at\": DATE, \"hours\": N, \"note\": TEXT}
POST /api/services/take-back   {\"entry\": N, \"by\": NAME, \"note\": TEXT}
GET  /api/status               how the collector keeps up
GET  /api/events               a stream of changes (server-sent events); values=0 leaves values out,
                              screen=ID adds the changed parts of a screen as SVG;
                             \"plant\" says that the plant was changed: ask again
GET  /api/past?at=TIME         the alarms and values of a moment that is over, in local time or milliseconds;
                              of=ID,ID for units, equipment or tags; format=text, which has all rows with all=1
GET  /api/replay?from=TIME     a stream that goes on from there, speed=N times as fast, without waiting where nobody
                              was looking: moment, alarms, values (of=ID,ID), draw as in /api/events; end at the present
GET  /screens/ID.svg           a process screen with live values, or those of at=TIME; for pages: style=0
     lang=CODE                 with any of them: the texts of the plant in that language
GET  /api/session              whether one must sign in, and who has
POST /api/session              {\"name\": NAME, \"password\": PASSWORD}; the answer sets a cookie
POST /api/session/end          {}
POST /api/alarms/acknowledge   {\"alarm\": ID, \"by\": NAME}
POST /api/alarms/shelve        {\"alarm\": ID, \"by\": NAME, \"minutes\": N}
POST /api/alarms/unshelve      {\"alarm\": ID, \"by\": NAME}
GET  /api/commands             what was commanded, most=N for the last ones
GET  /api/command              whether who is signed in may command
POST /api/command/ACT          enter, look, select, confirm, drop, result or leave, carried to the
                               commander: {\"secret\": S, \"equipment\": ID, \"command\": WORD}

Times are milliseconds since 1970 in UTC; from and to also take 2026-12-28T14:00.
";

/// What the answers are made from.
struct Site {
    /// None without a data folder, where they would stand.
    users: Option<Arc<Users>>,
    /// Replaced as a whole when the plant is changed. Whoever acts holds it, so that nothing is
    /// done to a plant that has just gone.
    now: RwLock<Arc<Now>>,
    applying: Mutex<()>,
    /// Held while the past is read: however many people look at it, one processor works for them.
    reading: Arc<Mutex<()>>,
    prepare: Prepare,
    /// The folder with the texts of the plant and its photos.
    folder: Option<PathBuf>,
}

impl Site {
    fn now(&self) -> Arc<Now> {
        self.now
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// The plant that runs.
struct Now {
    runtime: Arc<Runtime>,
    /// The text it was made from; its files may have changed since.
    model: String,
    /// Names the text.
    id: String,
    /// 0 as long as nothing was ever applied.
    revision: u32,
    simulated: bool,
    languages: Languages,
}

/// By language code; "" is the plant as it is written.
type Languages = HashMap<String, Arc<Told>>;

fn languages(plant: &Plant) -> Languages {
    let codes = plant.texts.keys().map(String::as_str);
    std::iter::once("")
        .chain(codes)
        .map(|code| (code.to_string(), Arc::new(Told::new(plant, code))))
        .collect()
}

/// The plant as it is told in one language.
struct Told {
    language: String,
    plant: Plant,
    /// By file name. The places of a screen do not change while the plant runs.
    scenes: HashMap<String, Arc<Scene>>,
}

impl Told {
    fn new(plant: &Plant, language: &str) -> Told {
        let plant = plant.in_language(language);
        let all = screens(&plant);
        let place = |s| Arc::new(scene(s));
        Told {
            language: language.to_string(),
            scenes: all.iter().map(|s| (file(&s.id), place(s))).collect(),
            plant,
        }
    }
}

/// The text of a plant and its revision, 0 for none.
pub struct Model {
    pub text: String,
    pub revision: u32,
    /// Whether the values come from the simulator that was started with the server.
    pub simulated: bool,
    /// Where the texts of the plant are, for its photos; None shows none.
    pub folder: Option<PathBuf>,
}

/// Answers on `127.0.0.1:port` until the server is dropped.
pub fn serve(runtime: Runtime, model: Model, prepare: Prepare, port: u16) -> io::Result<Server> {
    let users = runtime
        .data()
        .map(|d| Users::open(d))
        .transpose()?
        .map(Arc::new);
    let now = Now {
        languages: languages(runtime.plant()),
        id: stationowl_revisions::id(&model.text),
        model: model.text,
        revision: model.revision,
        simulated: model.simulated,
        runtime: Arc::new(runtime),
    };
    let site = Site {
        users,
        now: RwLock::new(Arc::new(now)),
        applying: Mutex::new(()),
        reading: Arc::default(),
        prepare,
        folder: model.folder,
    };
    Server::start(port, Arc::new(move |request| route(&site, request)))
}

fn json(body: String) -> Answer {
    Answer::Whole {
        status: 200,
        kind: "application/json",
        body,
    }
}

fn route(site: &Site, request: &Request) -> Answer {
    // a foreign name that points here (DNS rebinding) is not us
    let host = request.headers.get("host").map_or("", String::as_str);
    if !is_local(host) {
        return Answer::text(421, "this server answers to 127.0.0.1 and localhost only");
    }
    let path = request.path.as_str();
    let users = site.users.as_deref();
    if ["/api/session", "/api/session/end"].contains(&path) {
        let now = site.now.read().unwrap_or_else(PoisonError::into_inner);
        return session::route(users, &now.runtime, request);
    }
    let who = session::who(users, request);
    // the page itself holds nothing of the plant
    if matches!(who, Who::Nobody) && path != "/api" && page::file(path).is_none() {
        return Answer::text(401, "sign in first: POST /api/session");
    }
    let reads = [
        "/api",
        "/api/plant",
        "/api/model",
        "/api/revisions",
        "/api/plan",
        "/api/values",
        "/api/photo",
        "/api/alarms",
        "/api/history",
        "/api/journal",
        "/api/energy",
        "/api/reports",
        "/api/services",
        "/api/command",
        "/api/commands",
        "/api/status",
        "/api/events",
        "/api/past",
        "/api/replay",
    ];
    let act = path
        .strip_prefix("/api/alarms/")
        .filter(|a| ["acknowledge", "shelve", "unshelve"].contains(a));
    match (request.method.as_str(), act) {
        ("POST", Some(act)) => {
            let now = site.now.read().unwrap_or_else(PoisonError::into_inner);
            return post(&now.runtime, request, &who, act);
        }
        ("POST", None) if services::is_act(path) => {
            let now = site.now.read().unwrap_or_else(PoisonError::into_inner);
            return services::post(&now.runtime, request, &who, path);
        }
        ("POST", None) if command::act(path).is_some() => {
            let act = command::act(path).unwrap_or_default();
            return command::carry(&site.now(), request, &who, act);
        }
        ("POST", None) if path == "/api/model" => return apply::apply(site, request, &who),
        (_, Some(_)) => return Answer::text(405, "only POST here"),
        ("GET", None) => {}
        (_, None)
            if reads.contains(&path)
                || path.starts_with("/screens/")
                || page::file(path).is_some() =>
        {
            return Answer::text(405, "only GET here");
        }
        _ => return Answer::text(404, "there is nothing here; /api lists the addresses"),
    }
    if let Some((kind, body)) = page::file(path) {
        return Answer::Whole {
            status: 200,
            kind,
            body,
        };
    }
    let now = site.now();
    let runtime = &now.runtime;
    // a language the plant has no texts in is no mistake: they come as they are written
    let code = request.query.get("lang").map_or("", String::as_str);
    let Some(told) = now.languages.get(code).or(now.languages.get("")) else {
        return Answer::text(500, "no texts");
    };
    match path {
        "/api" => Answer::text(200, ADDRESSES.trim_end()),
        "/api/plant" => json(plant(&now, told, site.folder.is_some())),
        "/api/photo" => picture(site, runtime.plant(), request),
        "/api/model" => model(&now, request),
        "/api/revisions" => revisions(&now, request),
        "/api/command" => command::may(&now, &who),
        "/api/commands" => command::journal(&now, request),
        "/api/plan" => plan(&now, request),
        "/api/values" => {
            let (version, readings) = runtime.store().snapshot();
            let of = request.query.get("of");
            let wanted = |tag: &Tag| {
                let is = |of: &str| tag.id().as_str() == of || tag.owner().as_str() == of;
                of.is_none_or(|of| of.split(',').any(is))
            };
            let all = readings.into_iter().enumerate();
            let tags = &runtime.plant().tags;
            let all = all.filter(|(i, _)| tags.get(*i).is_some_and(wanted));
            json(Json::object(|j| values(j, &told.plant, version, all)))
        }
        "/api/alarms" => {
            let all = request.query.get("all").is_some_and(|v| v != "0");
            if request.query.get("format").is_some_and(|f| f == "csv") {
                return alarm_table(runtime, &told.plant, all);
            }
            json(Json::object(|j| alarms(j, runtime, &told.plant, all)))
        }
        "/api/status" => json(status(runtime)),
        "/api/history" => history(runtime, request),
        "/api/energy" => energy::energy(runtime, &told.plant, request),
        "/api/reports" => reports::reports(runtime, request),
        "/api/services" => services::services(runtime, &told.plant, request),
        "/api/journal" => entries(runtime, &told.plant, request),
        "/api/past" => past::past(site, runtime, &told.plant, request),
        "/api/replay" => past::replay(site, runtime, told, request),
        "/api/events" => {
            let shown = request
                .query
                .get("screen")
                .map(|id| told.scenes.get(&file(id)).cloned());
            if let Some(None) = shown {
                return Answer::text(404, "there is no such screen; /api/plant lists them");
            }
            let wanted = Wanted {
                values: request.query.get("values").is_none_or(|v| v != "0"),
                screen: shown.flatten(),
                told: told.clone(),
                users: site.users.clone(),
                token: session::token(request).to_string(),
            };
            let runtime = runtime.clone();
            let write = Box::new(move |out: &mut dyn Write, stop: &AtomicBool| {
                stream(&runtime, &wanted, out, stop)
            });
            Answer::Stream {
                kind: "text/event-stream",
                write,
            }
        }
        _ => match path
            .strip_prefix("/screens/")
            .and_then(|p| p.strip_suffix(".svg"))
        {
            Some(name) => screen(site, runtime, told, name, request),
            None => Answer::text(404, "there is nothing here; /api lists the addresses"),
        },
    }
}

/// `localhost`, `127.0.0.1` or `[::1]`, with any port: it may come through a tunnel.
fn is_local(host: &str) -> bool {
    ["localhost", "127.0.0.1", "[::1]"].iter().any(|name| {
        host.strip_prefix(name).is_some_and(|rest| {
            rest.is_empty()
                || rest
                    .strip_prefix(':')
                    .is_some_and(|p| p.parse::<u16>().is_ok())
        })
    })
}

/// The name in file names and addresses: `GEN-HPU` for `GEN/HPU` (names have no dash).
fn file(id: &str) -> String {
    id.replace('/', "-")
}

/// The text that runs, or that of a revision.
fn model(now: &Now, request: &Request) -> Answer {
    let text = |body: String| Answer::Whole {
        status: 200,
        kind: "text/plain; charset=utf-8",
        body,
    };
    let Some(wanted) = request.query.get("revision") else {
        return text(now.model.clone());
    };
    let Ok(number) = wanted.parse() else {
        return Answer::text(400, "'revision' takes a number");
    };
    let read = |data: &PathBuf| stationowl_revisions::read(data, number);
    match now.runtime.data().map(read) {
        Some(Ok(revision)) => text(revision.text),
        Some(Err(e)) if e.kind() != ErrorKind::NotFound => failed(&e),
        _ => Answer::text(404, "there is no such revision"),
    }
}

/// What is different between two revisions.
fn plan(now: &Now, request: &Request) -> Answer {
    let mut plants = Vec::new();
    for key in ["old", "new"] {
        let number = request.query.get(key).and_then(|n| n.parse().ok());
        let Some(number) = number else {
            return Answer::text(400, "'old' and 'new' take the numbers of two revisions");
        };
        let read = |data: &PathBuf| stationowl_revisions::read(data, number);
        let revision = match now.runtime.data().map(read) {
            Some(Ok(revision)) => revision,
            Some(Err(e)) if e.kind() != ErrorKind::NotFound => return failed(&e),
            _ => return Answer::text(404, "there is no such revision"),
        };
        let Some(plant) = compile(&Files::single("revision", &revision.text)).plant else {
            let text = "this revision has mistakes for this version of stationowl";
            return Answer::text(409, text);
        };
        plants.push(plant);
    }
    let all = diff(&plants[0], &plants[1]);
    json(Json::object(|j| {
        j.list("differences", &all, |j, difference| {
            j.text("text", &difference.to_string());
            if let Some(meaning) = &difference.meaning {
                j.text("meaning", meaning);
            }
        });
    }))
}

fn revisions(now: &Now, request: &Request) -> Answer {
    let mut all = Vec::new();
    if let Some(data) = now.runtime.data() {
        let numbers = stationowl_revisions::numbers(data);
        let read = |all: Vec<u32>| -> io::Result<Vec<_>> {
            let one = |number| stationowl_revisions::read(data, number);
            all.into_iter().map(one).collect()
        };
        all = match numbers.and_then(read) {
            Ok(all) => all,
            Err(e) => return failed(&e),
        };
    }
    if request.query.get("format").is_some_and(|f| f == "csv") {
        let row = |r: &Revision| {
            let cells = [&r.time, &r.hash, &r.by, &r.reason].into_iter().cloned();
            std::iter::once(r.number.to_string()).chain(cells).collect()
        };
        let table = Table {
            columns: names(&["revision", "time", "hash", "by", "reason"]),
            rows: all.iter().map(row).collect(),
        };
        return Answer::Whole {
            status: 200,
            kind: "text/csv; charset=utf-8",
            body: table.to_csv(),
        };
    }
    json(Json::object(|j| {
        j.list("revisions", &all, |j, r| {
            j.whole("revision", r.number);
            j.text("time", &r.time);
            j.text("by", &r.by);
            j.text("reason", &r.reason);
            j.text("hash", &r.hash);
        });
    }))
}

/// The request names the equipment; the plant names the file.
fn picture(site: &Site, plant: &Plant, request: &Request) -> Answer {
    let of = request.query.get("of").map_or("", String::as_str);
    let equipment = plant.equipment.iter().find(|e| e.id.as_str() == of);
    let photo = equipment.and_then(|e| e.photo());
    let (Some(photo), Some(folder)) = (photo, &site.folder) else {
        return Answer::text(404, "there is no photo of this");
    };
    match photo::read(folder, photo) {
        Ok((kind, body)) => Answer::Picture { kind, body },
        Err(fault) => Answer::text(404, &format!("the photo {fault}")),
    }
}

fn plant(now: &Now, told: &Told, photos: bool) -> String {
    let plant = &told.plant;
    Json::object(|j| {
        j.whole("revision", now.revision);
        j.text("id", &now.id);
        let history = now.runtime.data().is_some();
        j.flag("history", history);
        let energy = || !stationowl_energy::tree::tree(plant).points.is_empty();
        j.flag("energy", history && energy());
        j.flag("reports", history && !plant.reports.is_empty());
        j.flag("services", history && !plant.services.is_empty());
        j.flag("simulated", now.simulated);
        j.text("label", &plant.label);
        j.list("units", &plant.units, |j, unit| {
            j.text("id", unit.id.as_str());
            j.text("label", &unit.label);
        });
        j.list("equipment", &plant.equipment, |j, equipment| {
            j.text("id", equipment.id.as_str());
            j.text("label", &equipment.label);
            j.text("kind", &equipment.kind.to_string());
            if photos && equipment.photo().is_some() {
                j.flag("photo", true);
            }
        });
        let sources: HashMap<_, _> = plant.sources.iter().map(|s| (&s.tag, s)).collect();
        j.list("tags", &plant.tags, |j, tag| {
            j.text("id", tag.id().as_str());
            j.text("owner", tag.owner().as_str());
            if let Some(s) = sources.get(tag.id()) {
                j.text("source", &s.place());
            }
            match tag {
                Tag::Measure(m) => {
                    j.text("label", &m.label);
                    j.text("quantity", &m.quantity.to_string());
                    j.text("unit", &m.unit.to_string());
                    j.whole("digits", m.digits() as i128);
                    if let Some((low, high)) = m.range {
                        j.number("low", low);
                        j.number("high", high);
                    }
                }
                Tag::State(s) => {
                    j.text("label", &s.label);
                    j.texts("states", s.values.iter().map(String::as_str));
                }
            }
        });
        j.list("commands", &plant.commands, |j, command| {
            j.text("equipment", command.equipment.as_str());
            j.text("command", command.order.word());
        });
        j.list("alarms", &plant.alarms, |j, alarm| {
            j.text("id", alarm.id.as_str());
            j.text("tag", alarm.tag.as_str());
            j.text("priority", &alarm.priority.to_string());
            j.text("text", &alarm.text);
            if let Limit::Number(limit, _) = alarm.limit {
                j.number("limit", limit);
                match alarm.op {
                    Op::Lt | Op::Le => j.text("side", "below"),
                    Op::Gt | Op::Ge => j.text("side", "above"),
                    Op::Eq | Op::Ne => {}
                }
            }
        });
        j.list("screens", screens(plant), |j, screen| {
            j.text("id", &screen.id);
            j.text("title", &screen.title);
            j.text("svg", &format!("/screens/{}.svg", file(&screen.id)));
            if let Some(scene) = told.scenes.get(&file(&screen.id)) {
                j.texts("cards", cards(plant, scene).iter().map(Id::as_str));
            }
        });
    })
}

fn values(
    j: &mut Json,
    plant: &Plant,
    version: u64,
    readings: impl IntoIterator<Item = (usize, Reading)>,
) {
    j.whole("version", version);
    j.list("values", readings, |j, (i, reading)| {
        if let Some(tag) = plant.tags.get(i) {
            let known = reading.time > 0;
            j.text("tag", tag.id().as_str());
            j.number("value", known.then_some(reading.raw));
            j.text(
                "text",
                &if known {
                    tag.show(reading.raw)
                } else {
                    String::new()
                },
            );
            j.text("quality", reading.quality.word());
            j.whole("time", reading.time);
        }
    });
}

fn alarms(j: &mut Json, runtime: &Runtime, plant: &Plant, all: bool) {
    let (count, status) = runtime.alarms();
    standing(j, count, &status, plant, all);
}

fn standing(j: &mut Json, count: u64, status: &[Status], plant: &Plant, all: bool) {
    j.whole("event", count);
    let shown = plant
        .alarms
        .iter()
        .zip(status)
        .filter(|(_, s)| all || !quiet(s));
    j.list("alarms", shown, |j, (alarm, status)| {
        j.text("id", alarm.id.as_str());
        j.text("tag", alarm.tag.as_str());
        j.text("priority", &alarm.priority.to_string());
        j.text("text", &alarm.text);
        j.text("state", status.state.word());
        j.whole("since", status.since);
        j.flag("known", status.known);
        if let Some(until) = status.shelved_until {
            j.whole("shelved_until", until);
        }
    });
}

/// The first three columns hold no commas: a program may read them without a CSV reader.
fn alarm_table(runtime: &Runtime, plant: &Plant, all: bool) -> Answer {
    let status = runtime.alarms().1;
    let shown = plant.alarms.iter().zip(&status);
    let row = |(alarm, s): (&Alarm, &Status)| {
        vec![
            alarm.id.to_string(),
            s.state.word().to_string(),
            s.shelved_until.map_or(String::new(), date::iso),
            date::iso(s.since),
            alarm.priority.to_string(),
            alarm.text.clone(),
        ]
    };
    let table = Table {
        columns: names(&["id", "state", "shelved_until", "since", "priority", "text"]),
        rows: shown.filter(|(_, s)| all || !quiet(s)).map(row).collect(),
    };
    Answer::Whole {
        status: 200,
        kind: "text/csv; charset=utf-8",
        body: table.to_csv(),
    }
}

fn quiet(status: &Status) -> bool {
    status.state == AlarmState::Normal && status.shelved_until.is_none()
}

fn event(j: &mut Json, plant: &Plant, event: &Event) {
    j.whole("time", event.time);
    match &event.subject {
        Subject::Alarm(i) => {
            if let Some(alarm) = plant.alarms.get(*i) {
                j.text("alarm", alarm.id.as_str());
                j.text("priority", &alarm.priority.to_string());
                j.text("text", &alarm.text);
            }
        }
        Subject::Station(device, station) => {
            j.text("device", device);
            j.whole("station", *station);
        }
        Subject::Person(name) => j.text("person", name),
        Subject::Service(id) => j.text("service", id),
    }
    change(j, event.change, event.value, event.by.as_deref());
}

fn change(j: &mut Json, change: Change, value: Option<f64>, by: Option<&str>) {
    j.text("change", change.word());
    if let Change::Shelved { until } = change {
        j.whole("shelved_until", until);
    }
    if value.is_some() {
        j.number("value", value);
    }
    if let Some(by) = by {
        j.text("by", by);
    }
}

fn status(runtime: &Runtime) -> String {
    let (_, readings) = runtime.store().snapshot();
    let with = |quality| readings.iter().filter(|r| r.quality == quality).count() as i128;
    Json::object(|j| {
        j.whole("time", now());
        j.whole("tags", readings.len() as i128);
        for quality in [Quality::Good, Quality::Bad, Quality::Offline, Quality::None] {
            j.whole(quality.word(), with(quality));
        }
        j.whole("scans", runtime.load().scans.load(Ordering::Relaxed));
        j.whole("late_scans", runtime.load().late.load(Ordering::Relaxed));
        j.flag("history", runtime.data().is_some());
        if let Some(trouble) = runtime.trouble() {
            j.text("history_trouble", &trouble);
        }
    })
}

/// `from`, `to` and a number, or what is wrong with them.
fn window(
    request: &Request,
    count: &str,
    default: usize,
) -> Result<(Millis, Millis, usize), Answer> {
    let time = |key: &str, other: Millis| match request.query.get(key) {
        None => Ok(other),
        Some(text) => text
            .parse()
            .ok()
            .or_else(|| date::parse(text))
            .ok_or_else(|| {
                Answer::text(
                    400,
                    &format!("'{key}' takes milliseconds or 2026-12-28T14:00"),
                )
            }),
    };
    let to = time("to", now())?;
    let from = time("from", to.saturating_sub(date::DAY))?;
    // two centuries to either side; it also keeps sums of them in range
    const FAR: Millis = 200 * 366 * date::DAY;
    let sane = |t: Millis| (-FAR..FAR).contains(&t);
    if from > to || !sane(from) || !sane(to) {
        return Err(Answer::text(400, "'from' must be before 'to'"));
    }
    match request.query.get(count).map(|n| n.parse::<usize>()) {
        None => Ok((from, to, default)),
        Some(Ok(n)) if (1..=MOST).contains(&n) => Ok((from, to, n)),
        Some(_) => Err(Answer::text(
            400,
            &format!("'{count}' takes a number from 1 to {MOST}"),
        )),
    }
}

fn failed(e: &io::Error) -> Answer {
    // the message can name a path of this computer; it is for the one who started the server
    eprintln!("stationowl: history: {e}");
    Answer::text(500, "the history cannot be read")
}

fn history(runtime: &Runtime, request: &Request) -> Answer {
    let tag = request.query.get("tag").and_then(|t| Id::parse(t).ok());
    let Some(tag) = tag.filter(|t| runtime.plant().tag(t).is_some()) else {
        return Answer::text(404, "'tag' must be a tag of the plant");
    };
    let (from, to, points) = match window(request, "points", 500) {
        Ok(window) => window,
        Err(answer) => return answer,
    };
    let Some(folder) = runtime.data() else {
        return Answer::text(404, "this server keeps no history (--data)");
    };
    match trend(folder, &tag, from, to, points) {
        Err(e) => failed(&e),
        Ok(slots) => json(Json::object(|j| {
            j.text("tag", tag.as_str());
            j.whole("from", from);
            j.whole("to", to);
            j.list("slots", slots, |j, slot| {
                j.whole("time", slot.time);
                j.number("last", slot.last);
                j.number("low", slot.range.map(|r| r.0));
                j.number("high", slot.range.map(|r| r.1));
            });
        })),
    }
}

fn entries(runtime: &Runtime, plant: &Plant, request: &Request) -> Answer {
    let (from, to, most) = match window(request, "most", 200) {
        Ok(window) => window,
        Err(answer) => return answer,
    };
    let Some(folder) = runtime.data() else {
        return Answer::text(404, "this server keeps no history (--data)");
    };
    let text = |alarm: &str| {
        let mut all = plant.alarms.iter();
        all.find(|a| a.id.as_str() == alarm)
            .map_or("", |a| a.text.as_str())
    };
    let find = request
        .query
        .get("find")
        .map_or(String::new(), |f| f.to_lowercase());
    let has = |place: &str| place.to_lowercase().contains(&find);
    let wanted = |e: &Entry| find.is_empty() || has(&e.subject) || has(text(&e.subject));
    // a file for a spreadsheet holds the whole window
    let csv = request.query.get("format").is_some_and(|f| f == "csv");
    let entries = match journal(
        folder,
        from,
        to,
        if csv { usize::MAX } else { most },
        wanted,
    ) {
        Ok(entries) => entries,
        Err(e) => return failed(&e),
    };
    if csv {
        let row = |e: &Entry| {
            let value = e.value.map_or(String::new(), |v| v.to_string());
            // a name such as `=1+1` stays a name in a spreadsheet
            let by = e.by.as_deref().unwrap_or_default();
            let quote = if by.starts_with(['=', '+', '-', '@']) {
                "'"
            } else {
                ""
            };
            let by = format!("{quote}{by}");
            let (what, about) = (e.change.word().to_string(), text(&e.subject).to_string());
            vec![date::iso(e.time), e.subject.clone(), what, about, value, by]
        };
        let table = Table {
            columns: names(&["time", "subject", "change", "text", "value", "by"]),
            rows: entries.iter().map(row).collect(),
        };
        return Answer::Whole {
            status: 200,
            kind: "text/csv; charset=utf-8",
            body: table.to_csv(),
        };
    }
    json(Json::object(|j| {
        j.list("entries", entries, |j, entry| {
            j.whole("time", entry.time);
            j.text("subject", &entry.subject);
            change(j, entry.change, entry.value, entry.by.as_deref());
        });
    }))
}

/// What the screens show now.
fn live(runtime: &Runtime, language: &str) -> Live {
    let (_, readings) = runtime.store().snapshot();
    drawing(runtime.plant(), &readings, &runtime.alarms().1, language)
}

/// What the screens show with these values and alarms, which stand in the order of the plant.
pub fn drawing(plant: &Plant, readings: &[Reading], alarms: &[Status], language: &str) -> Live {
    let places: HashMap<&Id, usize> = plant.tags.iter().map(Tag::id).zip(0..).collect();
    let mut live = Live::new(plant, |tag| readings[*places.get(tag)?].good());
    // the engine knows more than the present value: delay, deadband, and what is unknown
    let mut on: HashMap<&str, _> = HashMap::new();
    for (alarm, status) in plant.alarms.iter().zip(alarms) {
        if status.state.is_on() && status.shelved_until.is_none() {
            let new = status.state == AlarmState::Active;
            let own = on.entry(alarm.tag.as_str());
            let highest = own.or_insert((alarm.priority, false));
            *highest = (alarm.priority.max(highest.0), new || highest.1);
        }
    }
    for (tag, shown) in &mut live.values {
        let known = on.get(tag.as_str());
        shown.alarm = known.map(|(priority, _)| *priority);
        shown.new = known.is_some_and(|(_, new)| *new);
    }
    let mut live = live.in_language(plant, language);
    for (tag, reading) in plant.tags.iter().zip(readings) {
        if matches!(reading.quality, Quality::Bad | Quality::Offline) {
            let text = match (language, reading.quality) {
                ("tr", Quality::Bad) => "hatalı",
                ("tr", _) => "bağlı değil",
                (_, quality) => quality.word(),
            };
            let text = text.to_string();
            live.values.insert(
                tag.id().to_string(),
                Shown {
                    text,
                    alarm: None,
                    new: false,
                },
            );
        }
    }
    live.mark_equipment(plant);
    live
}

fn screen(site: &Site, runtime: &Runtime, told: &Told, name: &str, request: &Request) -> Answer {
    let styled = request.query.get("style").is_none_or(|s| s != "0");
    let Some(scene) = told.scenes.get(name) else {
        return Answer::text(404, "there is no such screen; /api/plant lists them");
    };
    let live = match request.query.get("at") {
        None => live(runtime, &told.language),
        Some(at) => match past::moment(site, runtime, at) {
            Ok(past) => past::drawn(runtime, &past.moment(), &told.language),
            Err(answer) => return answer,
        },
    };
    Answer::Whole {
        status: 200,
        kind: "image/svg+xml",
        body: if styled {
            svg(scene, &live)
        } else {
            plain_svg(scene, &live)
        },
    }
}

/// The object that a page of ours has sent.
fn fields(request: &Request) -> Result<HashMap<String, Field>, Answer> {
    let host = request.headers.get("host").map_or("", String::as_str);
    // a page from elsewhere can make a browser send something, but not with these two
    if request.headers.get("origin") != Some(&format!("http://{host}")) {
        let text = "the Origin header must be this server";
        return Err(Answer::text(403, text));
    }
    let kind = request.headers.get("content-type");
    let kind = kind.map_or("", String::as_str).split(';').next();
    if kind.is_none_or(|k| !k.trim().eq_ignore_ascii_case("application/json")) {
        return Err(Answer::text(415, "send application/json"));
    }
    flat(&request.body).ok_or_else(|| {
        let text = "send one flat object, such as {\"alarm\": \"A/P/low\", \"by\": \"ada\"}";
        Answer::text(400, text)
    })
}

fn text<'a>(fields: &'a HashMap<String, Field>, key: &str) -> Option<&'a str> {
    match fields.get(key) {
        Some(Field::Text(text)) => Some(text.as_str()),
        _ => None,
    }
}

/// The name of who acts on an alarm or writes something down, if they may.
fn acting<'a>(who: &'a Who, fields: &'a HashMap<String, Field>) -> Result<&'a str, Answer> {
    let by = match who {
        // whoever is signed in is the one who acts, whatever the text says
        Who::User(user) if user.role >= Role::Operate => Some(user.name.as_str()),
        Who::User(_) => return Err(Answer::text(403, "this needs the role operate")),
        Who::Anybody | Who::Nobody => text(fields, "by"),
    };
    let by = by.map(str::trim).filter(|by| {
        !by.is_empty() && by.chars().count() <= 64 && !by.chars().any(char::is_control)
    });
    let wrong = "'by' must say who does it, in up to 64 characters";
    by.ok_or_else(|| Answer::text(400, wrong))
}

fn post(runtime: &Runtime, request: &Request, who: &Who, act: &str) -> Answer {
    let fields = match fields(request) {
        Ok(fields) => fields,
        Err(answer) => return answer,
    };
    let by = match acting(who, &fields) {
        Ok(by) => by,
        Err(answer) => return answer,
    };
    let Some(alarm) = text(&fields, "alarm").and_then(|a| Id::parse(a).ok()) else {
        return Answer::text(400, "'alarm' must be the id of an alarm");
    };
    let act = match (act, fields.get("minutes")) {
        ("acknowledge", _) => Act::Acknowledge,
        ("unshelve", _) => Act::Unshelve,
        (_, Some(Field::Number(minutes))) if (0.0..=1e6).contains(minutes) => Act::Shelve {
            until: now() + (minutes * 60_000.0) as Millis,
        },
        _ => return Answer::text(400, "'minutes' must say for how long"),
    };
    match runtime.act(&alarm, act, by) {
        Ok(done) => json(Json::object(|j| event(j, runtime.plant(), &done))),
        Err(refusal) => {
            let status = match refusal {
                Refusal::Unknown => 404,
                Refusal::WrongTime => 400,
                Refusal::NothingToAcknowledge | Refusal::NotShelved => 409,
            };
            Answer::text(status, &refusal.to_string())
        }
    }
}

/// What one reader of the stream asked for, besides the alarms.
struct Wanted {
    values: bool,
    screen: Option<Arc<Scene>>,
    told: Arc<Told>,
    users: Option<Arc<Users>>,
    token: String,
}

/// Sends everything once and then what changes. A slow reader misses values in between, never
/// the last one.
#[expect(
    clippy::disallowed_methods,
    reason = "a browser that hears nothing asks again"
)]
fn stream(
    runtime: &Runtime,
    wanted: &Wanted,
    out: &mut dyn Write,
    stop: &AtomicBool,
) -> io::Result<()> {
    let plant = &wanted.told.plant;
    let all = |out: &mut dyn Write| -> io::Result<u64> {
        let seen = runtime.alarms().0;
        // events after `seen` may already be in here; they are sent again, which does no harm
        send(
            out,
            "alarms",
            &Json::object(|j| alarms(j, runtime, plant, false)),
        )?;
        Ok(seen)
    };
    let mut seen = all(out)?;
    let mut version = 0;
    let mut drawn: Vec<String> = Vec::new();
    let mut spoken = Instant::now();
    let mut asked = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        if asked.elapsed() >= Duration::from_secs(1) {
            if !session::goes_on(wanted.users.as_deref(), &wanted.token) {
                return Ok(());
            }
            asked = Instant::now();
        }
        if runtime.is_over() {
            // the numbers and names of this stream belong to a plant that is no more
            return send(out, "plant", "{}");
        }
        let (newest, changes) = runtime.store().changes(version, GATHER * 2);
        version = newest;
        let mut news = !changes.is_empty();
        if wanted.values && news {
            send(
                out,
                "values",
                &Json::object(|j| values(j, plant, version, changes)),
            )?;
        }
        match runtime.events(seen) {
            Some((newest, events)) => {
                seen = newest;
                news |= !events.is_empty();
                for one in &events {
                    send(out, "alarm", &Json::object(|j| event(j, plant, one)))?;
                }
            }
            None => {
                seen = all(out)?;
                news = true;
            }
        }
        if let Some(scene) = &wanted.screen
            && (news || drawn.is_empty())
        {
            draw(
                out,
                scene,
                &live(runtime, &wanted.told.language),
                &mut drawn,
            )?;
        }
        if news {
            spoken = Instant::now();
        }
        if spoken.elapsed() >= SILENCE {
            send(out, "alive", "{}")?;
            spoken = Instant::now();
        }
        std::thread::sleep(GATHER);
    }
    Ok(())
}

/// Sends the parts of a screen that are not as they were drawn before.
fn draw(
    out: &mut dyn Write,
    scene: &Scene,
    live: &Live,
    drawn: &mut Vec<String>,
) -> io::Result<()> {
    let now = parts(scene, live);
    let all = now.iter().enumerate();
    let changed = all.filter(|(i, (_, svg))| drawn.get(*i) != Some(svg));
    let changed: Vec<_> = changed.map(|(_, part)| part).collect();
    if !changed.is_empty() {
        let list = |j: &mut Json| {
            j.list("parts", changed, |j, (id, svg)| {
                j.text("id", id);
                j.text("svg", svg);
            });
        };
        send(out, "draw", &Json::object(list))?;
    }
    *drawn = now.into_iter().map(|(_, svg)| svg).collect();
    Ok(())
}

fn send(out: &mut dyn Write, name: &str, data: &str) -> io::Result<()> {
    out.write_all(format!("event: {name}\ndata: {data}\n\n").as_bytes())
}
