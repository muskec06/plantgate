// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Places and pipes: the examples as golden scenes with limits, and many random plants.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

mod common;

use common::{EXAMPLES, example, golden, plant};
use stationowl_layout::{Quality, Scene, quality, scene, screens};
use std::fmt::Write;
use std::time::Instant;

fn scenes(plant: &stationowl_core::model::Plant) -> Vec<(Scene, Quality)> {
    let scenes = screens(plant).iter().map(scene).collect::<Vec<_>>();
    scenes
        .into_iter()
        .map(|s| (quality(&s), s))
        .map(|(q, s)| (s, q))
        .collect()
}

#[test]
fn the_examples_are_drawn_without_faults_and_as_before() {
    for name in EXAMPLES {
        let plant = example(name);
        let mut text = String::new();
        for (scene, quality) in scenes(&plant) {
            assert!(
                quality.faults.is_empty(),
                "{name} {}: {:#?}",
                scene.id,
                quality.faults
            );
            if !scene.id.starts_with("PV/INV") || scene.id == "PV/INV01" {
                writeln!(text, "{}", scene.to_text()).unwrap();
            }
        }
        golden(&format!("scenes/{name}.txt"), &text);
    }
}

/// A change that makes a screen harder to read has to raise a limit here on purpose.
/// Transformers, switches that open without load or lead to earth, and a drive.
#[test]
fn a_switchroom_is_drawn_without_faults_and_as_before() {
    let plant = plant(include_str!("../../../tests/switchroom.plant"));
    let mut text = String::new();
    for (scene, quality) in scenes(&plant) {
        assert!(quality.faults.is_empty(), "{:?}", quality.faults);
        writeln!(text, "{}", scene.to_text()).unwrap();
    }
    golden("scenes/switchroom.txt", &text);
}

#[test]
fn the_examples_stay_as_readable_as_they_are() {
    let limits = [
        ("hydraulic-unit", "HPU", 0, 14),
        ("hydraulic-unit", "TUR", 0, 10),
        ("pump-station", "PS", 0, 0),
        ("solar-small", "PV", 0, 0),
        ("solar-small", "GRID", 0, 0),
    ];
    for (name, id, crossings, bends) in limits {
        let plant = example(name);
        let all = scenes(&plant);
        let (_, quality) = all.iter().find(|(s, _)| s.id == id).unwrap();
        assert!(quality.crossings <= crossings, "{id}: {quality}");
        assert!(quality.bends <= bends, "{id}: {quality}");
        let shape = f64::from(quality.width) / f64::from(quality.height);
        assert!((0.9..=2.8).contains(&shape), "{id}: {quality}");
    }
}

/// The ids of all symbols and nodes from top to bottom and from left to right.
fn placed(text: &str) -> (Vec<String>, Vec<String>) {
    let (scene, quality) = scenes(&plant(text)).remove(0);
    assert!(quality.faults.is_empty(), "{:?}", quality.faults);
    let mut all: Vec<_> = scene
        .symbols
        .iter()
        .map(|s| (s.rect, s.id.clone()))
        .collect();
    all.sort_by_key(|(rect, _)| rect.y + rect.h / 2);
    let down = all.iter().map(|(_, id)| id[2..].to_string()).collect();
    all.sort_by_key(|(rect, _)| rect.x + rect.w / 2);
    (
        down,
        all.into_iter().map(|(_, id)| id[2..].to_string()).collect(),
    )
}

#[test]
fn hints_change_the_order_and_the_column() {
    let pumps = |hints: [&str; 4]| {
        let mut text = "unit A medium oil\n  tank T\n  node n\n".to_string();
        for (i, hint) in (1..).zip(hints) {
            writeln!(text, "  pump P{i} from T to n {hint}").unwrap();
        }
        let (mut down, _) = placed(&text);
        down.retain(|id| id != "T");
        down
    };
    assert_eq!(pumps([""; 4]), ["P1", "P2", "P3", "P4"]);
    assert_eq!(pumps(["", "", "place top", ""]), ["P3", "P1", "P2", "P4"]);
    assert_eq!(
        pumps(["place bottom", "", "", ""]),
        ["P2", "P3", "P4", "P1"]
    );
    assert_eq!(
        pumps(["order 9", "", "order 2", "order 1"]),
        ["P4", "P2", "P3", "P1"]
    );

    let chain = |hint: &str| {
        let text = format!(
            "unit A medium oil\n  pump P to F\n  filter F to V\n  valve V to T\n  tank T {hint}\n"
        );
        placed(&text).1
    };
    assert_eq!(chain(""), ["P", "F", "V", "T"]);
    // in the first column, together with the pump
    assert_eq!(chain("place left")[2..], ["F", "V"]);
}

#[test]
fn a_nested_unit_gets_its_own_screen_or_not_as_written() {
    let ids = |hint: &str, others: usize| {
        let mut text = format!("unit A\n  unit B {hint}\n    pump P\n    pump Q\n");
        for i in 0..others {
            writeln!(text, "  valve V{i}").unwrap();
        }
        let plant = plant(&text);
        let all = scenes(&plant);
        assert!(all.iter().all(|(_, q)| q.faults.is_empty()));
        all.into_iter()
            .map(|(s, _)| (s.id, s.symbols.len()))
            .collect::<Vec<_>>()
    };
    let screens = |list: &[(&str, usize)]| -> Vec<(String, usize)> {
        list.iter().map(|(id, n)| (id.to_string(), *n)).collect()
    };
    assert_eq!(ids("", 3), screens(&[("A", 5)]));
    assert_eq!(ids("screen own", 3), screens(&[("A", 3), ("A/B", 2)]));
    assert_eq!(ids("", 30), screens(&[("A", 30), ("A/B", 2)]));
    assert_eq!(ids("screen inline", 30), screens(&[("A", 32)]));
}

/// A fixed sequence of numbers, so that a failure can be repeated.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % n as u64) as usize
    }
}

/// A plant with units, nested units and pipes between anything and anything.
fn random(seed: u64, parts: usize, pipes: usize) -> String {
    let mut dice = Dice(seed);
    let mut text = String::new();
    let mut names = Vec::new();
    let kinds = [
        "tank", "pump", "valve", "filter", "cooler", "cylinder", "node",
    ];
    let hints = [
        "",
        "",
        "",
        " place left",
        " place right",
        " place top",
        " order 1",
        " order 2",
    ];
    let labels = ["", " \"Pump\"", " \"Main emergency cooling water pump\""];
    let units = ["A", "A/B", "A/C", "D"];
    for (u, unit) in units.iter().enumerate() {
        let (name, indent) = match unit.split_once('/') {
            Some((_, name)) => (name, "  "),
            None => (*unit, ""),
        };
        writeln!(text, "{indent}unit {name} medium oil").unwrap();
        for i in 0..parts {
            let kind = kinds[dice.below(kinds.len())];
            let label = labels[dice.below(labels.len())];
            let hint = hints[dice.below(hints.len())];
            writeln!(text, "{indent}  {kind} X{u}_{i}{label}{hint}").unwrap();
            names.push((format!("{unit}/X{u}_{i}"), kind));
            if dice.below(3) == 0 {
                writeln!(
                    text,
                    "{indent}  measure pressure M{u}_{i} on X{u}_{i} range 0..200 bar"
                )
                .unwrap();
            }
        }
    }
    for i in 0..pipes {
        let (a, b) = (dice.below(names.len()), dice.below(names.len()));
        if a != b {
            writeln!(
                text,
                "unit Z{i}\n  valve V from {} to {}",
                names[a].0, names[b].0
            )
            .unwrap();
        }
        // and pipes inside one unit, which stay on one screen
        let unit = a / parts * parts;
        let (c, d) = (unit + dice.below(parts), unit + dice.below(parts));
        if c != d {
            writeln!(text, "connect {} to {}", names[c].0, names[d].0).unwrap();
        }
    }
    text
}

#[test]
fn random_plants_are_drawn_without_faults() {
    let mut worst = 0;
    for seed in 0..300 {
        let (parts, pipes) = (2 + seed as usize % 6, 1 + seed as usize % 11);
        let text = random(seed, parts, pipes);
        for (scene, quality) in scenes(&plant(&text)) {
            let faults = &quality.faults;
            assert!(
                faults.is_empty(),
                "seed {seed} {}: {faults:#?}\n{text}",
                scene.id
            );
            worst = worst.max(quality.crossings);
        }
    }
    assert!(worst > 0, "the plants are too simple to test anything");
}

#[test]
fn two_hundred_symbols_on_one_screen_are_placed_in_time() {
    let mut text = "unit A medium oil\n  node header\n  tank T\n".to_string();
    for i in 0..40 {
        writeln!(
            text,
            "  valve A{i} from T to B{i}\n  pump B{i} to C{i}\n  filter C{i} to D{i}\n  valve D{i} to header\n  valve E{i} from header to T"
        )
        .unwrap();
    }
    let plant = plant(&text);
    let begun = Instant::now();
    let all = scenes(&plant);
    let time = begun.elapsed();
    assert!(all[0].1.faults.is_empty(), "{:?}", all[0].1.faults.first());
    // a debug build is about ten times slower than a release build
    assert!(time.as_secs_f64() < 5.0, "{time:?}");
}

#[test]
fn a_new_pump_leaves_the_others_in_order() {
    let text = |count: usize| {
        let mut text = "unit A medium oil\n  tank T\n  node n\n".to_string();
        for i in 1..=count {
            writeln!(text, "  pump P{i} from T to n").unwrap();
        }
        text
    };
    let order = |count: usize| {
        let plant = plant(&text(count));
        let mut pumps = scenes(&plant).remove(0).0.symbols;
        pumps.retain(|s| s.id.contains('P'));
        pumps.sort_by_key(|s| s.rect.y);
        pumps.into_iter().map(|s| s.id).collect::<Vec<_>>()
    };
    let four = order(4);
    assert_eq!(four, ["A/P1", "A/P2", "A/P3", "A/P4"]);
    assert_eq!(order(5)[..4], four);
}
