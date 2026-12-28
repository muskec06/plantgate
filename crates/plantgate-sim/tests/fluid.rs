// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Pressures, flows and levels of small networks and of the example plants.

use plantgate_core::lang::{Files, compile};
use plantgate_core::model::{Id, Plant, Tag};
use plantgate_sim::{Action, Simulation};
use std::path::Path;
use std::time::{Duration, Instant};

fn plant(text: &str) -> Plant {
    let files = Files::single("test.plant", text);
    let outcome = compile(&files);
    let messages: Vec<_> = outcome
        .diagnostics
        .iter()
        .map(|d| d.render(&files))
        .collect();
    outcome
        .plant
        .unwrap_or_else(|| panic!("{}", messages.join("\n")))
}

fn example(name: &str) -> Plant {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    compile(&Files::load(&folder).unwrap()).plant.unwrap()
}

fn id(text: &str) -> Id {
    Id::parse(text).unwrap()
}

fn value(simulation: &Simulation, tag: &str) -> f64 {
    simulation
        .value(&id(tag))
        .unwrap_or_else(|| panic!("{tag} has no value"))
}

const LOOP: &str = "
unit U medium oil
  node header
  tank T volume 500 l
  pump P flow 60 l/min pressure 150 bar from T to F
  filter F to header
  accumulator A volume 50 l on header
  valve V flow 30 l/min drop 100 bar from header to T
  measure pressure PT on header range 0..200 bar
  measure level LT on T
  measure flow FP on P range 0..100 l/min
  measure flow FV on V range 0..100 l/min
";

#[test]
fn a_closed_loop_keeps_its_volume() {
    let mut simulation = Simulation::new(&plant(LOOP));
    let start = simulation.volume();
    for round in 0..60 {
        simulation.run(10.0);
        let action = if round % 2 == 0 {
            Action::Close
        } else {
            Action::Open
        };
        assert!(simulation.act(&id("U/V"), action));
        let drift = (simulation.volume() - start).abs();
        assert!(drift < 1e-6, "{drift} l after {} s", simulation.time());
    }
}

#[test]
fn a_pump_fills_an_accumulator() {
    let mut simulation = Simulation::new(&plant(LOOP));
    simulation.act(&id("U/V"), Action::Close);
    simulation.run(5.0);
    let early = value(&simulation, "U/PT");
    simulation.run(5.0);
    let later = value(&simulation, "U/PT");
    assert!(early > 0.0 && later > early, "{early} {later}");
    simulation.run(300.0);
    // the pump gives up at 1.2 times its rated pressure
    let full = value(&simulation, "U/PT");
    assert!((179.0..=180.0).contains(&full), "{full}");
    assert!(value(&simulation, "U/FP") < 1.0);
    // precharge 0.6 × 150 = 90 bar; (180 - 90) × 50 / 150 = 30 l of the 500 l tank, and 1.2 l in each of the
    // two pressurised points
    let level = value(&simulation, "U/LT");
    assert!((level - (60.0 - 32.4 / 5.0)).abs() < 0.1, "{level}");
}

#[test]
fn a_stopped_pump_lets_nothing_back_and_the_valve_empties_the_header() {
    let mut simulation = Simulation::new(&plant(LOOP));
    simulation.run(120.0);
    let running = value(&simulation, "U/PT");
    assert!((value(&simulation, "U/FV") - 0.3 * running).abs() < 0.1);
    simulation.act(&id("U/P"), Action::Stop);
    simulation.run(1.0);
    assert_eq!(value(&simulation, "U/FP"), 0.0);
    simulation.run(300.0);
    assert!(value(&simulation, "U/PT") < 1.0);
    assert!((value(&simulation, "U/LT") - 60.0).abs() < 0.01);
}

#[test]
fn a_closed_valve_stops_the_flow() {
    let mut simulation = Simulation::new(&plant(LOOP));
    simulation.act(&id("U/V"), Action::Close);
    simulation.run(10.0);
    assert_eq!(value(&simulation, "U/FV"), 0.0);
}

#[test]
fn a_tank_runs_empty_and_the_pump_starves() {
    let mut simulation = Simulation::new(&plant(
        "
unit U medium water
  tank IN volume 1 m3
  valve V flow 1 m3/h drop 1 bar to T
  tank T volume 1 m3 level 10 %
  pump P flow 60 m3/h pressure 3 bar from T to OUT
  tank OUT volume 2 m3 level 0 %
  measure level L1, L2 on T, OUT
  measure flow F on P range 0..100 m3/h
",
    ));
    let start = simulation.volume();
    simulation.run(5.0);
    assert!((value(&simulation, "U/F") - 60.0).abs() < 1e-9);
    simulation.run(55.0);
    assert!(value(&simulation, "U/L1") <= 0.01);
    assert!(value(&simulation, "U/F") < 1.0);
    // 100 l from T, about 13 l that the suction draws through V from the supplied tank, and
    // what the inlet pipe gives up while its pressure falls to the suction limit
    let received = value(&simulation, "U/L2") * 20.0;
    assert!((110.0..120.0).contains(&received), "{received} l");
    let drawn = simulation.volume() - start;
    assert!((10.0..15.0).contains(&drawn), "{drawn} l");
}

#[test]
fn a_full_tank_runs_over_and_open_ends_leave_the_plant() {
    let mut simulation = Simulation::new(&plant(
        "
unit U medium water
  pump P flow 60 m3/h pressure 3 bar to T
  tank T volume 1 m3 level 90 %
  measure level L on T
",
    ));
    simulation.run(60.0);
    assert_eq!(value(&simulation, "U/L"), 100.0);
}

#[test]
fn the_examples_reach_a_steady_state_inside_their_ranges() {
    for name in ["hydraulic-unit", "pump-station"] {
        let plant = example(name);
        let mut simulation = Simulation::new(&plant);
        let start = Instant::now();
        simulation.run(540.0);
        let before: Vec<_> = plant
            .tags
            .iter()
            .map(|t| simulation.value(t.id()))
            .collect();
        simulation.run(60.0);
        let time = start.elapsed();
        assert!(time < Duration::from_secs(1), "{name} took {time:?}");
        let mut driven = 0;
        for (tag, before) in plant.tags.iter().zip(before) {
            let (Tag::Measure(m), Some(before)) = (tag, before) else {
                continue;
            };
            driven += 1;
            let now = simulation.value(&m.id).unwrap();
            let (low, high) = m.range.unwrap();
            assert!((low..=high).contains(&now), "{} is {now}", m.id);
            // levels may still move slowly
            let moved = (now - before).abs() / (high - low);
            assert!(moved < 0.02, "{} moved from {before} to {now}", m.id);
        }
        assert!(driven >= 3, "{name}: {driven}");
    }
}

#[test]
fn two_runs_give_the_same_numbers() {
    let plant = example("hydraulic-unit");
    let run = || {
        let mut simulation = Simulation::new(&plant);
        simulation.run(60.0);
        simulation.act(&id("HPU/P1"), Action::Stop);
        simulation.run(60.0);
        let values = plant.tags.iter().map(|t| simulation.value(t.id()));
        values.map(|v| v.map(f64::to_bits)).collect::<Vec<_>>()
    };
    assert_eq!(run(), run());
}
