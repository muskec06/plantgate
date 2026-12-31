// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The example plants as a whole: every tag has a value, and they react as plants do.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Id, Limit, Op, Plant, Tag};
use stationowl_sim::{Action, Simulation};
use std::path::Path;

const EXAMPLES: [&str; 4] = [
    "hydraulic-unit",
    "pump-station",
    "solar-small",
    "well-field",
];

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

fn state<'a>(simulation: &'a Simulation, tag: &str) -> &'a str {
    simulation
        .state(&id(tag))
        .unwrap_or_else(|| panic!("{tag} has no state"))
}

/// Alarms whose condition holds now, without delay and deadband.
fn alarms(plant: &Plant, simulation: &Simulation) -> Vec<String> {
    let active = plant.alarms.iter().filter(|alarm| match &alarm.limit {
        Limit::Number(limit, _) => {
            let value = simulation.value(&alarm.tag).unwrap();
            match alarm.op {
                Op::Lt => value < *limit,
                Op::Le => value <= *limit,
                Op::Gt => value > *limit,
                Op::Ge => value >= *limit,
                Op::Eq => value == *limit,
                Op::Ne => value != *limit,
            }
        }
        Limit::State(name) => (simulation.state(&alarm.tag) == Some(name)) == (alarm.op == Op::Eq),
    });
    active.map(|a| a.id.to_string()).collect()
}

#[test]
fn values_stay_in_range_and_the_steady_plant_has_no_alarm() {
    for name in EXAMPLES {
        let plant = example(name);
        let mut simulation = Simulation::new(&plant);
        for second in 0..600 {
            for tag in &plant.tags {
                let value = simulation.value(tag.id()).unwrap();
                let (low, high) = match tag {
                    Tag::Measure(m) => m.range.unwrap(),
                    Tag::State(s) => (0.0, s.values.len() as f64 - 1.0),
                };
                let inside = (low..=high).contains(&value);
                assert!(inside, "{name} {second} s: {} is {value}", tag.id());
            }
            // the start-up takes a while
            if second >= 300 {
                assert_eq!(alarms(&plant, &simulation), [""; 0], "{name} at {second} s");
            }
            simulation.run(1.0);
        }
    }
}

#[test]
fn only_the_surroundings_rest() {
    let expected: [&[&str]; 3] = [&["TUR/N1"], &[], &["PV/G1", "PV/TA", "GRID/F"]];
    for (name, expected) in EXAMPLES.iter().zip(expected) {
        let simulation = Simulation::new(&example(name));
        let resting: Vec<_> = simulation.resting().map(Id::as_str).collect();
        assert_eq!(resting, expected, "{name}");
    }
}

#[test]
fn the_standby_pump_takes_over() {
    let mut simulation = Simulation::new(&example("hydraulic-unit"));
    simulation.run(300.0);
    assert!(simulation.act(&id("HPU/P1"), Action::Trip));
    let mut lowest = f64::MAX;
    let mut seen = false;
    for _ in 0..600 {
        simulation.run(1.0);
        lowest = lowest.min(value(&simulation, "HPU/PT1"));
        seen |= state(&simulation, "HPU/RUN2") == "running";
        assert_eq!(state(&simulation, "HPU/RUN1"), "fault");
    }
    assert!(seen);
    assert!(lowest > 120.0, "{lowest} bar");
    simulation.act(&id("HPU/P1"), Action::Reset);
    simulation.run(300.0);
    assert_ne!(state(&simulation, "HPU/RUN1"), "fault");
}

#[test]
fn without_pumps_the_pressure_falls_and_the_guide_vane_closes() {
    let mut simulation = Simulation::new(&example("hydraulic-unit"));
    simulation.run(300.0);
    let open = value(&simulation, "TUR/GVP");
    assert!((open - 60.0).abs() < 1e-6, "{open}");
    for pump in ["HPU/P1", "HPU/P2"] {
        simulation.act(&id(pump), Action::Trip);
    }
    simulation.run(1200.0);
    assert!(value(&simulation, "HPU/PT1") < 60.0);
    assert!(value(&simulation, "TUR/GVP") < 1e-6);
}

#[test]
fn valves_brakes_and_filters_change_their_states() {
    let mut simulation = Simulation::new(&example("hydraulic-unit"));
    simulation.run(300.0);
    assert_eq!(state(&simulation, "TUR/BRK"), "released");
    assert_eq!(state(&simulation, "HPU/OPEN"), "open");
    simulation.act(&id("TUR/YB"), Action::Open);
    simulation.act(&id("HPU/F2"), Action::Trip);
    simulation.run(10.0);
    assert_eq!(state(&simulation, "TUR/BRK"), "applied");
    assert_eq!(state(&simulation, "HPU/DP2"), "clogged");
    assert_eq!(state(&simulation, "HPU/DP1"), "clean");
    simulation.act(&id("HPU/Y9"), Action::Close);
    simulation.run(1.0);
    assert_eq!(state(&simulation, "HPU/OPEN"), "closed");
    assert!(!simulation.act(&id("HPU/T1"), Action::Start));
}

#[test]
fn the_solar_plant_follows_the_sun_and_the_breaker() {
    let mut simulation = Simulation::new(&example("solar-small"));
    simulation.run(10.0);
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} is not {b}");
    near(value(&simulation, "PV/INV01/PAC"), 37.5);
    near(value(&simulation, "GRID/P"), 35.0 * 37.5);
    simulation.hold(&id("PV/G1"), 200.0);
    simulation.act(&id("PV/INV07/U"), Action::Trip);
    simulation.run(1.0);
    near(value(&simulation, "GRID/P"), 34.0 * 10.0);
    assert_eq!(state(&simulation, "PV/INV07/RUN"), "fault");
    assert_eq!(state(&simulation, "PV/INV08/RUN"), "running");
    simulation.release(&id("PV/G1"));
    simulation.act(&id("GRID/Q1"), Action::Trip);
    simulation.run(1.0);
    near(value(&simulation, "GRID/P"), 0.0);
    assert_eq!(state(&simulation, "GRID/CB"), "tripped");
    assert_eq!(state(&simulation, "PV/INV08/RUN"), "standby");
}

#[test]
fn the_oil_warms_up_and_is_cooled() {
    let plant = example("hydraulic-unit");
    let mut simulation = Simulation::new(&plant);
    simulation.run(60.0);
    let early = value(&simulation, "HPU/TT1");
    simulation.run(3600.0);
    let later = value(&simulation, "HPU/TT1");
    assert!(later > early && later < 55.0, "{early} {later}");
    assert!(value(&simulation, "HPU/H1") > 0.1);
}
