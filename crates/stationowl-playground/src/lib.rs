// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The language, the screens and the simulator for a page without a server.
//!
//! [`Bench`] does the work and answers in JSON; `exports` hands texts over to JavaScript.

mod exports;

use stationowl_core::lang::scenario::Action;
use stationowl_core::lang::{Diagnostic, Files, Severity, compile};
use stationowl_core::model::diff::diff;
use stationowl_core::model::{Id, Plant};
use stationowl_layout::{Scene, scene, screens};
use stationowl_mcp::Json;
use stationowl_runtime::{Engine, Quality, Reading};
use stationowl_sim::Simulation;
use stationowl_svg::{Live, page_style, plain_svg};

/// Seconds between two looks at the alarms.
const LOOK: f64 = 0.5;
/// The longest step that is made at once; the page asks again.
const LONGEST: f64 = 600.0;

/// A plant that runs.
struct Running {
    plant: Plant,
    screens: Vec<(String, String, Scene)>,
    simulation: Simulation,
    engine: Engine,
}

/// One text and the plant that was last made of it.
#[derive(Default)]
pub struct Bench(Option<Running>);

impl Bench {
    /// Reads a text. With mistakes the plant before goes on; one that means something else
    /// starts at rest.
    pub fn read(&mut self, text: &str) -> Json {
        let outcome = compile(&Files::single("plant", text));
        let list = outcome.diagnostics.iter().map(told).collect();
        let good = outcome.plant.is_some();
        if let Some(plant) = outcome.plant {
            let same = |running: &Running| diff(&running.plant, &plant).is_empty();
            if !self.0.as_ref().is_some_and(same) {
                self.0 = Some(Running::new(plant));
            }
        }
        Json::object([
            ("good", Json::Bool(good)),
            ("mistakes", Json::List(list)),
            ("screens", self.screens()),
            ("equipment", self.equipment()),
        ])
    }

    fn screens(&self) -> Json {
        let all = self.0.iter().flat_map(|r| &r.screens);
        let one = |(id, title, _): &(String, String, Scene)| {
            Json::object([("id", Json::text(id)), ("title", Json::text(title))])
        };
        Json::List(all.map(one).collect())
    }

    /// What can be acted on, and how.
    fn equipment(&self) -> Json {
        let all = self.0.iter().flat_map(|r| &r.plant.equipment);
        let all = all.filter_map(|e| {
            let fits = Action::ALL.iter().filter(|a| a.fits(e.kind));
            let actions: Vec<_> = fits.map(|a| Json::text(a.word())).collect();
            (!actions.is_empty()).then(|| {
                Json::object([
                    ("id", Json::text(e.id.as_str())),
                    ("label", Json::text(&e.label)),
                    ("actions", Json::List(actions)),
                ])
            })
        });
        Json::List(all.collect())
    }

    /// Lets time pass, and tells what happened and which alarms are on.
    pub fn step(&mut self, seconds: f64) -> Json {
        let Some(running) = &mut self.0 else {
            return Json::Null;
        };
        let mut events = Vec::new();
        let end = running.simulation.time() + seconds.clamp(0.0, LONGEST);
        loop {
            let time = running.simulation.time();
            let readings = running.readings();
            let changes = running.engine.evaluate(&readings, millis(time));
            let told =
                |event| Json::Text(format!("{time:.0} s {}", running.engine.describe(event)));
            events.extend(changes.iter().map(told));
            // steps of a tenth do not add up to whole seconds exactly
            if time + 0.01 >= end {
                break;
            }
            running.simulation.run(LOOK.min(end - time));
        }
        let on = running.plant.alarms.iter().zip(running.engine.status());
        let on = on.filter(|(_, status)| status.state.is_on());
        let alarms = on.map(|(alarm, _)| {
            Json::object([
                ("id", Json::text(alarm.id.as_str())),
                ("priority", Json::text(alarm.priority.word())),
                ("text", Json::text(&alarm.text)),
            ])
        });
        Json::object([
            (
                "time",
                Json::Number(format!("{:.1}", running.simulation.time())),
            ),
            ("events", Json::List(events)),
            ("alarms", Json::List(alarms.collect())),
        ])
    }

    /// A screen with the present values as SVG; empty when there is no such screen.
    pub fn draw(&self, screen: &str) -> String {
        let draw = |running: &Running| {
            let (.., scene) = running.screens.iter().find(|(id, ..)| id == screen)?;
            let live = Live::new(&running.plant, |tag| running.simulation.value(tag));
            Some(plain_svg(scene, &live))
        };
        self.0.as_ref().and_then(draw).unwrap_or_default()
    }

    /// `trip HPU/P1`; false when that cannot be done.
    pub fn act(&mut self, what: &str) -> bool {
        let Some((word, id)) = what.split_once(' ') else {
            return false;
        };
        let (Some(action), Ok(id), Some(running)) =
            (Action::from_word(word), Id::parse(id), &mut self.0)
        else {
            return false;
        };
        running.simulation.act(&id, action)
    }

    /// The plant at rest again.
    pub fn restart(&mut self) {
        if let Some(running) = self.0.take() {
            self.0 = Some(Running::new(running.plant));
        }
    }

    /// The styles of the screens, for a shadow tree.
    pub fn style() -> String {
        page_style()
    }
}

impl Running {
    fn new(plant: Plant) -> Running {
        let screens = screens(&plant).into_iter();
        let screens = screens.map(|s| (s.id.clone(), s.title.clone(), scene(&s)));
        Running {
            screens: screens.collect(),
            simulation: Simulation::new(&plant),
            engine: Engine::new(&plant),
            plant,
        }
    }

    fn readings(&self) -> Vec<Reading> {
        let time = millis(self.simulation.time());
        let read = |raw| Reading {
            raw,
            time,
            quality: Quality::Good,
        };
        let all = self.plant.tags.iter();
        all.map(|tag| {
            self.simulation
                .value(tag.id())
                .map_or_else(Reading::default, read)
        })
        .collect()
    }
}

fn millis(seconds: f64) -> i64 {
    (seconds * 1000.0).round() as i64
}

fn told(diagnostic: &Diagnostic) -> Json {
    let place = |n: u32| Json::Number(n.to_string());
    Json::object([
        ("line", place(diagnostic.span.line)),
        ("column", place(diagnostic.span.col)),
        ("error", Json::Bool(diagnostic.severity == Severity::Error)),
        ("code", Json::text(diagnostic.code)),
        ("message", Json::text(&diagnostic.message)),
        (
            "hint",
            diagnostic.hint.as_deref().map_or(Json::Null, Json::text),
        ),
    ])
}
