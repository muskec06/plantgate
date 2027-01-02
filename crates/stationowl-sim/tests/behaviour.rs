// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The example plants as a whole: every tag has a value, and they react as plants do.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Id, Limit, Op, Plant, Tag};
use stationowl_sim::{Action, Simulation};
use std::path::Path;

const EXAMPLES: [&str; 5] = [
    "factory-supply",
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
    let expected: [(&str, &[&str]); 3] = [
        ("hydraulic-unit", &["TUR/N1"]),
        ("pump-station", &[]),
        ("solar-small", &["PV/G1", "PV/TA", "GRID/F"]),
    ];
    for (name, expected) in expected {
        let simulation = Simulation::new(&example(name));
        let resting: Vec<_> = simulation.resting().map(Id::as_str).collect();
        assert_eq!(resting, expected, "{name}");
    }
    // in the factory: the grid, and each protection that waits
    let simulation = Simulation::new(&example("factory-supply"));
    let waits = |id: &str| id.ends_with("/TRIP") || id.ends_with("/GAS");
    let resting: Vec<_> = (simulation.resting().map(Id::as_str))
        .filter(|id| !waits(id))
        .collect();
    assert_eq!(resting, ["MV/E0/F", "MV/E0/THD"]);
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

/// 600 kW at 0.8 and 300 kW at 1: 900 kW, 450 kvar.
#[test]
fn reactive_power_adds_up_as_real_power_does() {
    let text = "unit A medium power
  generator G1 rated 750 kW power-factor 0.8 to bus
  generator G2 rated 375 kW to bus
  node bus \"Busbar\"
  breaker Q1 from bus to M1
  meter M1 voltage 400 V
  measure power P on M1 range 0..2 MW
  measure reactive-power Q on M1 range 0..2000 kvar
  measure reactive-power QB on bus range 0..2 Mvar
  measure apparent-power S on M1 range 0..2000 kVA
  measure power-factor PF on M1 range -1..1 pf
  measure power-factor PF1 on G1 range -1..1 pf
  measure power-factor PF2 on G2 range -1..1 pf
  measure current I on M1 range 0..2 kA
  measure reactive-energy E on M1 range 0..1000 kvarh
  measure distortion THD on M1 range 0..10 %
  measure reactive-power QP on P1 range 0..10 kvar
  measure power PP on P1 range 0..10 kW
  measure current IP on P1 range 0..20 A
  pump P1 flow 60 m3/h pressure 2 bar power-factor 0.6 medium water from T1 to V1
  valve V1 flow 50 m3/h drop 1 bar medium water
  tank T1 volume 900 m3 level 90 % medium water
";
    let plant = compile(&Files::single("t.plant", text));
    let mut simulation = Simulation::new(&plant.plant.unwrap());
    simulation.run(360.0);
    let near = |tag: &str, b: f64| {
        let a = value(&simulation, tag);
        assert!((a - b).abs() < 1e-6, "{tag} is {a}, not {b}");
    };
    let apparent = 900f64.hypot(450.0);
    near("A/P", 0.9);
    near("A/Q", 450.0);
    near("A/QB", 0.45);
    near("A/S", apparent);
    near("A/PF", 900.0 / apparent);
    near("A/PF1", 0.8);
    near("A/PF2", 1.0);
    near("A/I", apparent / (3f64.sqrt() * 0.4) / 1000.0);
    assert!((value(&simulation, "A/E") - 45.0).abs() < 0.1);
    near("A/THD", 5.0);
    let (real, reactive) = (value(&simulation, "A/PP"), value(&simulation, "A/QP"));
    assert!(real > 0.1 && (reactive / real - 4.0 / 3.0).abs() < 1e-6);
    near("A/IP", real.hypot(reactive) / (3f64.sqrt() * 0.4));
    simulation.act(&id("A/Q1"), Action::Trip);
    simulation.run(1.0);
    let now = ["A/P", "A/Q", "A/S", "A/PF"].map(|t| value(&simulation, t));
    assert_eq!(now, [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn switches_and_a_drive_do_what_they_are_told() {
    let text = include_str!("../../../tests/switchroom.plant");
    let plant = compile(&Files::single("t.plant", text)).plant.unwrap();
    let mut simulation = Simulation::new(&plant);
    simulation.run(1.0);
    let now =
        |s: &Simulation| ["MV/B1", "MV/E1", "LV/R1", "LV/RQ1"].map(|tag| state(s, tag).to_string());
    assert_eq!(now(&simulation), ["closed", "open", "running", "closed"]);
    assert_eq!(value(&simulation, "LV/N1"), 1200.0);
    for (what, action, can) in [
        ("MV/QB1", Action::Open, true),
        ("MV/QE1", Action::Close, true),
        ("LV/D1", Action::Trip, true),
        ("MV/QB1", Action::Trip, false),
        ("MV/T1", Action::Trip, false),
        ("MV/QE2", Action::Start, false),
    ] {
        assert_eq!(simulation.act(&id(what), action), can, "{what}");
    }
    simulation.run(1.0);
    assert_eq!(now(&simulation), ["open", "earthed", "fault", "closed"]);
    assert_eq!(value(&simulation, "LV/N1"), 0.0);
}

/// Power that is made goes through closed switches and a transformer, and never to earth.
#[test]
fn a_disconnector_cuts_and_an_earthing_switch_takes_nothing() {
    let text = "unit A
  generator G rated 100 kW to BB
  node BB
  earthing-switch E from BB
  disconnector Q from BB to T
  transformer T rated 200 kVA voltage 400 V secondary 20 kV
  measure power P on T range 0..200 kW
  measure current I on T range 0..10 A
";
    let plant = compile(&Files::single("t.plant", text)).plant.unwrap();
    let mut simulation = Simulation::new(&plant);
    for closed in [true, false] {
        let action = if closed { Action::Close } else { Action::Open };
        // closed to earth too: it is no way on
        assert!(simulation.act(&id("A/E"), action) && simulation.act(&id("A/Q"), action));
        simulation.run(1.0);
        let power = if closed { 80.0 } else { 0.0 };
        assert_eq!(value(&simulation, "A/P"), power);
        let current = power / (3f64.sqrt() * 20.0);
        assert!((value(&simulation, "A/I") - current).abs() < 1e-9);
    }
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
