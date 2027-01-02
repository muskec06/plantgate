// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A moment that is over, and how it went on from there. It only reads.

use crate::http::{Answer, Request};
use crate::json::Json;
use crate::{Site, Told, draw, drawing, failed, file, json, send, session, standing, values};
use stationowl_core::model::Plant;
use stationowl_layout::Scene;
use stationowl_runtime::energy::Trouble;
use stationowl_runtime::past::{self, Moment, Past};
use stationowl_runtime::{Millis, Reading, Runtime, Status, history, now};
use stationowl_svg::Live;
use stationowl_users::Users;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Rows of a text without `all=1`.
const SHOWN: usize = 40;
/// Between two pictures of a replay.
const FRAME: Duration = Duration::from_millis(200);
/// A computer that does not keep up goes by more slowly instead of in larger and larger steps.
const STRIDE: Duration = Duration::from_millis(400);
/// The fastest: an hour in a second.
const FASTEST: f64 = 3600.0;
/// So long stands there that nobody was looking, then the time goes on where somebody was.
const PAUSE: Duration = Duration::from_secs(2);
/// What was recorded in the last moments may not be on the disk yet.
const LATE: Millis = 2000;
/// So close to now the live screens say the same.
const PRESENT: Millis = 5000;

/// The past at a time as somebody writes it.
pub(crate) fn moment(site: &Site, runtime: &Runtime, at: &str) -> Result<Past, Answer> {
    let Some(folder) = runtime.data() else {
        let none = "this server keeps no history (--data)";
        return Err(Answer::text(404, none));
    };
    let _one = site.reading.lock().unwrap_or_else(PoisonError::into_inner);
    past::find(folder, runtime.plant(), at, now()).map_err(trouble)
}

fn trouble(trouble: Trouble) -> Answer {
    match trouble {
        Trouble::Question(text) => Answer::text(400, &text),
        Trouble::Disk(e) => failed(&e),
    }
}

/// What a screen showed then.
pub(crate) fn drawn(runtime: &Runtime, moment: &Moment, language: &str) -> Live {
    drawing(runtime.plant(), &moment.readings, &moment.alarms, language)
}

pub(crate) fn past(site: &Site, runtime: &Runtime, plant: &Plant, request: &Request) -> Answer {
    let get = |key: &str| request.query.get(key).map(String::as_str);
    let Some(at) = get("at") else {
        return Answer::text(400, "'at' takes a time such as 2027-01-02T06:00");
    };
    let wanted = match past::wanted(plant, get("of")) {
        Ok(wanted) => wanted,
        Err(e) => return trouble(e),
    };
    let moment = match moment(site, runtime, at) {
        Ok(past) => past.moment(),
        Err(answer) => return answer,
    };
    if get("format") == Some("text") {
        let limit = match get("all") {
            None | Some("0") => SHOWN,
            _ => usize::MAX,
        };
        return Answer::Whole {
            status: 200,
            kind: "text/plain; charset=utf-8",
            body: past::text(plant, &moment, &wanted, false, limit),
        };
    }
    let begin = runtime.data().map(|folder| history::begin(folder));
    let begin = match begin.transpose() {
        Ok(begin) => begin.flatten(),
        Err(e) => return failed(&e),
    };
    // alarms of other tags are left out as they are in the text
    let mut status = moment.alarms.clone();
    for (alarm, status) in plant.alarms.iter().zip(&mut status) {
        let place = plant.tags.iter().position(|t| *t.id() == alarm.tag);
        if !place.is_some_and(|i| wanted[i]) {
            *status = Status::default();
        }
    }
    json(Json::object(|j| {
        about(j, &moment);
        j.whole("missing", moment.missing as i128);
        j.whole("others", moment.others as i128);
        if let Some(begin) = begin {
            j.whole("begin", begin);
        }
        standing(j, 0, &status, plant, false);
        let all = moment.readings.iter().copied().enumerate();
        values(j, plant, 0, all.filter(|(i, _)| wanted[*i]));
    }))
}

fn about(j: &mut Json, moment: &Moment) {
    j.whole("at", moment.time);
    j.flag("seen", moment.seen);
    j.whole("last", moment.last);
}

/// What one reader of a replay asked for.
struct Show {
    past: Past,
    folder: PathBuf,
    speed: f64,
    /// The tags whose values are told.
    values: Vec<bool>,
    screen: Option<Arc<Scene>>,
    told: Arc<Told>,
    users: Option<Arc<Users>>,
    token: String,
    reading: Arc<Mutex<()>>,
}

pub(crate) fn replay(
    site: &Site,
    runtime: &Arc<Runtime>,
    told: &Arc<Told>,
    request: &Request,
) -> Answer {
    let get = |key: &str| request.query.get(key).map(String::as_str);
    let Some(from) = get("from") else {
        return Answer::text(400, "'from' takes a time such as 2027-01-02T06:00");
    };
    let speed = match get("speed").map(str::parse::<f64>) {
        None => 1.0,
        Some(Ok(speed)) if (0.1..=FASTEST).contains(&speed) => speed,
        Some(_) => {
            let text = format!("'speed' takes a number from 0.1 to {FASTEST}");
            return Answer::text(400, &text);
        }
    };
    let screen = get("screen").map(|id| told.scenes.get(&file(id)).cloned());
    if let Some(None) = screen {
        return Answer::text(404, "there is no such screen; /api/plant lists them");
    }
    let wanted = match (get("values"), past::wanted(&told.plant, get("of"))) {
        (Some("0"), _) => vec![false; told.plant.tags.len()],
        (_, Ok(wanted)) => wanted,
        (_, Err(e)) => return trouble(e),
    };
    let past = match moment(site, runtime, from) {
        Ok(past) => past,
        Err(answer) => return answer,
    };
    let show = Show {
        past,
        folder: runtime.data().cloned().unwrap_or_default(),
        speed,
        values: wanted,
        screen: screen.flatten(),
        told: told.clone(),
        users: site.users.clone(),
        token: session::token(request).to_string(),
        reading: site.reading.clone(),
    };
    let runtime = runtime.clone();
    Answer::Stream {
        kind: "text/event-stream",
        write: Box::new(move |out: &mut dyn Write, stop: &AtomicBool| {
            show.run(&runtime, out, stop)
        }),
    }
}

impl Show {
    #[expect(
        clippy::disallowed_methods,
        reason = "a replay goes by as fast as time does, or some times faster"
    )]
    fn run(mut self, runtime: &Runtime, out: &mut dyn Write, stop: &AtomicBool) -> io::Result<()> {
        // everything until then was on the disk when the past was opened
        let mut known = now() - LATE;
        let mut time = self.past.moment().time;
        let mut sent = Sent::default();
        let (mut step, mut asked) = (Instant::now(), Instant::now());
        let mut dark: Option<Instant> = None;
        loop {
            if stop.load(Ordering::Relaxed) {
                return Ok(());
            }
            if asked.elapsed() >= Duration::from_secs(1) {
                if !session::goes_on(self.users.as_deref(), &self.token) {
                    return Ok(());
                }
                asked = Instant::now();
            }
            if runtime.is_over() {
                return send(out, "plant", "{}");
            }
            let moment = self.past.moment();
            sent.tell(out, &self, runtime, &moment)?;
            if moment.time >= now() - PRESENT {
                return send(out, "end", "{}");
            }
            std::thread::sleep(FRAME.saturating_sub(step.elapsed()));
            let passed = step.elapsed().min(STRIDE);
            step = Instant::now();
            time += (passed.as_secs_f64() * self.speed * 1000.0) as Millis;
            if moment.seen {
                dark = None;
            } else if dark.get_or_insert(step).elapsed() >= PAUSE {
                match self.past.next() {
                    Some(next) => time = time.max(next),
                    // it was written after the past was opened, or nobody has looked since
                    None => time = time.max(known),
                }
                dark = None;
            }
            let _one = self.reading.lock().unwrap_or_else(PoisonError::into_inner);
            time = time.min(now());
            if time > known {
                known = now() - LATE;
                if let Some(past) = Past::open(&self.folder, runtime.plant(), time)? {
                    self.past = past;
                }
            }
            self.past.until(time)?;
        }
    }
}

/// What the reader of a replay has already.
#[derive(Default)]
struct Sent {
    readings: Vec<Reading>,
    alarms: Option<Vec<Status>>,
    drawn: Vec<String>,
}

impl Sent {
    fn tell(
        &mut self,
        out: &mut dyn Write,
        show: &Show,
        runtime: &Runtime,
        moment: &Moment,
    ) -> io::Result<()> {
        let plant = &show.told.plant;
        send(out, "moment", &Json::object(|j| about(j, moment)))?;
        let alarms = self.alarms.as_ref() != Some(&moment.alarms);
        if alarms {
            let all = |j: &mut Json| standing(j, 0, &moment.alarms, plant, false);
            send(out, "alarms", &Json::object(all))?;
            self.alarms = Some(moment.alarms.clone());
        }
        // every value is written again now and then, with a new time
        let is = |r: &Reading| (r.raw.to_bits(), r.quality);
        let other = |i: usize, r: &Reading| self.readings.get(i).map(is) != Some(is(r));
        let all = moment.readings.iter().copied().enumerate();
        let mut changed: Vec<(usize, Reading)> = all.filter(|(i, r)| other(*i, r)).collect();
        let news = alarms || !changed.is_empty();
        changed.retain(|(i, _)| show.values[*i]);
        if !changed.is_empty() {
            send(
                out,
                "values",
                &Json::object(|j| values(j, plant, 0, changed)),
            )?;
        }
        if news {
            self.readings.clone_from(&moment.readings);
        }
        if let Some(scene) = show.screen.as_ref().filter(|_| news) {
            let live = drawn(runtime, moment, &show.told.language);
            draw(out, scene, &live, &mut self.drawn)?;
        }
        Ok(())
    }
}
