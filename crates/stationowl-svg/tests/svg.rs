// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The drawings: golden files, well-formed XML, and the values of a simulated moment.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Kind, Plant, Priority};
use stationowl_layout::{Rect, Scene, Symbol, scene, screens};
use stationowl_sim::Simulation;
use stationowl_svg::{Live, Shown, Status, svg};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn example(name: &str) -> Plant {
    let files = Files::load(&root().join("examples").join(name)).unwrap();
    compile(&files).plant.unwrap()
}

/// `UPDATE_GOLDEN=1` writes the file first.
fn golden(name: &str, actual: &str) {
    let path = root().join("tests/golden/svg").join(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        expected == actual,
        "{name} differs: UPDATE_GOLDEN=1, then look at it"
    );
}

fn screen(plant: &Plant, id: &str) -> Scene {
    let all = screens(plant);
    scene(all.iter().find(|s| s.id == id).unwrap())
}

/// Checks that tags are closed in order and attributes quoted, and that no text holds a bare
/// `<` or `&`. Returns the texts.
fn texts(xml: &str) -> Vec<String> {
    let mut open: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for piece in xml.split('<').skip(1) {
        let (tag, text) = piece
            .split_once('>')
            .unwrap_or_else(|| panic!("not closed: {piece}"));
        if let Some(name) = tag.strip_prefix('/') {
            assert_eq!(open.pop(), Some(name));
        } else {
            let name = tag.split([' ', '/']).next().unwrap();
            assert!(!name.is_empty());
            assert_eq!(tag.matches('"').count() % 2, 0, "{tag}");
            // outside the quotes there are only names and "="
            let outside: String = tag.split('"').step_by(2).collect();
            assert!(
                outside
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || " =-:/".contains(c))
            );
            if !tag.ends_with('/') {
                open.push(name);
            }
        }
        for part in piece.split('&').skip(1) {
            let known = ["amp;", "lt;", "gt;", "quot;"]
                .iter()
                .any(|e| part.starts_with(e));
            assert!(known, "bare & in {piece}");
        }
        if !text.trim().is_empty() {
            out.push(text.trim().to_string());
        }
    }
    assert!(open.is_empty(), "{open:?}");
    out
}

#[test]
fn all_symbols_on_one_sheet() {
    let mut sheet = Scene {
        id: "symbols".to_string(),
        title: "Symbols".to_string(),
        width: 4 * 12 + 2,
        height: Kind::ALL.len() as i32 * 8 + 6,
        ..Scene::default()
    };
    let mut live = Live::default();
    for (row, kind) in (0..).zip(Kind::ALL) {
        for (column, state) in (0..).zip(["neutral", "on", "off"]) {
            let id = format!("{state}/{}", kind.word().replace('-', "_"));
            let side = if *kind == Kind::Tank { 10 } else { 6 };
            let rect = Rect {
                x: 2 + column * 12,
                y: 1 + row * 8 + if row > 0 { 4 } else { 0 },
                w: side,
                h: side,
            };
            let status = [None, Some(Status::On), Some(Status::Off)][column as usize];
            live.status.extend(status.map(|s| (id.clone(), s)));
            sheet.symbols.push(Symbol {
                id,
                kind: *kind,
                rect,
            });
        }
    }
    let drawn = svg(&sheet, &live);
    texts(&drawn);
    golden("symbols.svg", &drawn);
}

#[test]
fn every_screen_of_the_examples_is_well_formed_and_complete() {
    for name in [
        "factory-supply",
        "hydraulic-unit",
        "pump-station",
        "solar-small",
        "well-field",
    ] {
        let plant = example(name);
        for screen in screens(&plant) {
            let scene = scene(&screen);
            let drawn = svg(&scene, &Live::default());
            texts(&drawn);
            let ids = scene.symbols.iter().map(|s| &s.id);
            for id in ids.chain(scene.values.iter().map(|v| &v.tag)) {
                assert_eq!(
                    drawn.matches(&format!("data-id=\"{id}\"")).count(),
                    1,
                    "{id}"
                );
            }
        }
    }
}

#[test]
fn the_values_of_a_simulated_moment_are_on_the_screen() {
    let plant = example("hydraulic-unit");
    let mut simulation = Simulation::new(&plant);
    simulation.run(60.0);
    let live = Live::new(&plant, |tag| simulation.value(tag));
    let drawn = svg(&screen(&plant, "HPU"), &live);
    let shown = texts(&drawn);
    for tag in plant
        .tags
        .iter()
        .filter(|t| t.id().as_str().starts_with("HPU/"))
    {
        let text = &live.values[tag.id().as_str()].text;
        assert!(shown.contains(text), "{}: {text}", tag.id());
    }
    golden("hydraulic-unit-60s.svg", &drawn);
    golden(
        "pump-station.svg",
        &svg(&screen(&example("pump-station"), "PS"), &Live::default()),
    );
}

#[test]
fn alarms_states_and_levels_come_from_the_raw_values() {
    let plant = example("hydraulic-unit");
    let live = Live::new(&plant, |tag| match tag.as_str() {
        "HPU/PT1" => Some(95.0),
        "HPU/LT1" => Some(25.0),
        "HPU/RUN1" => Some(2.0),
        "HPU/RUN2" => Some(1.0),
        _ => None,
    });
    let shown = |text: &str, alarm| {
        Some(Shown {
            text: text.to_string(),
            alarm,
            new: false,
        })
    };
    // below both limits: the more important one counts
    assert_eq!(
        live.values.get("HPU/PT1").cloned(),
        shown("95.0 bar", Some(Priority::Urgent))
    );
    assert_eq!(
        live.values.get("HPU/RUN1").cloned(),
        shown("fault", Some(Priority::High))
    );
    assert_eq!(live.values.get("HPU/RUN2").cloned(), shown("running", None));
    assert_eq!(live.values.get("HPU/TT1"), None);
    assert_eq!(live.levels["HPU/T1"], 0.25);
    assert_eq!(live.status["HPU/P1"], Status::Off);
    assert_eq!(live.status["HPU/P2"], Status::On);
    assert_eq!(live.status.get("HPU/P3"), None);
}

#[test]
fn texts_of_the_plant_cannot_break_the_drawing() {
    let text = "unit A \"R&D <b> 'x'\"\n  pump P \"a < b & c\"\n  node N \"</svg>\"\n";
    let plant = compile(&Files::single("t.plant", text)).plant.unwrap();
    let drawn = svg(&screen(&plant, "A"), &Live::default());
    let shown = texts(&drawn);
    assert!(shown.contains(&"R&amp;D &lt;b&gt; 'x'".to_string()));
    assert!(shown.contains(&"a &lt; b &amp; c".to_string()));
}

/// Where a switch stands is seen without colour, and where nobody knows it neither open nor closed
/// is drawn.
#[test]
fn a_switch_is_drawn_as_it_stands() {
    let text = include_str!("../../../tests/switchroom.plant");
    let plant = compile(&Files::single("t.plant", text)).plant.unwrap();
    let screen = screens(&plant).into_iter().find(|s| s.id == "MV").unwrap();
    let drawn = |id: &str, tag: &str, value: Option<f64>| {
        let live = Live::new(&plant, |t| value.filter(|_| t.as_str() == tag));
        let all = svg(&scene(&screen), &live);
        let start = all.find(&format!("data-id=\"{id}\"")).unwrap();
        let own = all[start..].split("</g>").next().unwrap();
        let arm = own.split("line lead arm").nth(1).unwrap();
        arm.split('>').next().unwrap().to_string()
    };
    for (id, tag, open, closed) in [("MV/QB1", "MV/B1", 1.0, 2.0), ("MV/QE1", "MV/E1", 0.0, 1.0)] {
        let unknown = drawn(id, tag, None);
        let (open, closed) = (drawn(id, tag, Some(open)), drawn(id, tag, Some(closed)));
        assert!(unknown.starts_with(" dash") && !open.contains("dash") && !closed.contains("dash"));
        assert!(open != closed, "{id}");
    }
    // on the way is not open yet, and a fault says nothing about where it stands
    assert!(drawn("MV/QB1", "MV/B1", Some(0.0)).starts_with(" dash"));
    assert!(drawn("MV/QB1", "MV/B1", Some(3.0)).starts_with(" dash"));
}
