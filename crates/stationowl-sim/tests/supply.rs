// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Networks with loads, against sums that were done by hand.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Id, Tag};
use stationowl_sim::{Action, Simulation};

/// Two transformers, a coupler, and behind it 80 kW and 60 kvar of a motor, 41.2 kW of a drive
/// (40 kW and 3 % of it), 160 kW of lighting and 75 kW from the sun.
const PLANT: &str = "unit A medium power
  meter M0 to BB
  node BB
  breaker QF1 from BB to T1
  breaker QF2 from BB to T2
  earthing-switch QE from BB
  transformer T1 rated 1000 kVA voltage 20 kV secondary 400 V to BL1
  transformer T2 rated 500 kVA voltage 20 kV secondary 400 V to BL2
  node BL1
  node BL2
  breaker QC normally open from BL1 to BL2
  breaker Q1 from BL1 to M
  motor M rated 100 kW power-factor 0.8
  drive D power-factor 0.95 from BL1 to MD
  motor MD rated 50 kW power-factor 0.8
  disconnector Q2 from BL2 to L
  generic L rated 200 kW
  inverter PV rated 100 kW to BL2
  measure power P0 on M0 range -1000..1000 kW
  measure reactive-power Q0 on M0 range -1000..1000 kvar
  measure energy E0 on M0 range 0..1000 MWh
  measure power P1 on T1 range -1000..1000 kW
  measure reactive-power R1 on T1 range -1000..1000 kvar
  measure power PF1 on QF1 range -1000..1000 kW
  measure power P2 on T2 range -1000..1000 kW
  measure power PC on QC range -1000..1000 kW
  measure power PB on BL1 range -1000..1000 kW
  measure power PD on D range 0..100 kW
  measure power-factor FD on D range -1..1
  measure frequency FR on D range 0..50 Hz
  measure speed N on MD range 0..1500 rpm
  measure power PM on MD range 0..100 kW
  measure power PV1 on PV range 0..100 kW
  measure voltage U0 on BB range 0..24 kV
  measure voltage UF on QF1 range 0..24 kV
  measure voltage UT on T1 range 0..500 V
  measure voltage UL on BL1 range 0..500 V
  measure voltage UM on M range 0..500 V
  measure current I0 on QF1 range 0..100 A
  measure current I1 on Q1 range 0..1000 A
  measure temperature TT on T1 range 0..180 C
  state RM, RD, RMD on M, D, MD values stopped, running, fault
  state RPV on PV values stopped, running, standby
";

fn start(text: &str) -> Simulation {
    let outcome = compile(&Files::single("t.plant", text));
    let plant = (outcome.plant).unwrap_or_else(|| panic!("{:?}", outcome.diagnostics));
    let mut simulation = Simulation::new(&plant);
    simulation.run(5.0);
    simulation
}

fn id(text: &str) -> Id {
    Id::parse(&format!("A/{text}")).unwrap()
}

fn value(simulation: &Simulation, tag: &str) -> f64 {
    simulation.value(&id(tag)).unwrap()
}

#[track_caller]
fn all(simulation: &Simulation, wanted: &[(&str, f64)]) {
    for (tag, wanted) in wanted {
        let is = value(simulation, tag);
        assert!((is - wanted).abs() < 1e-6, "{tag} is {is}, not {wanted}");
    }
}

fn states(simulation: &Simulation) -> [&str; 4] {
    ["RM", "RD", "RMD", "RPV"].map(|tag| simulation.state(&id(tag)).unwrap())
}

fn act(simulation: &mut Simulation, all: &[(&str, Action)]) {
    for (what, action) in all {
        assert!(simulation.act(&id(what), *action), "{what}");
    }
    simulation.run(5.0);
}

/// A transformer of `rated` kVA with this behind it.
fn loss(rated: f64, real: f64, reactive: f64) -> f64 {
    let share = real.hypot(reactive) / rated;
    rated * (0.002 + 0.01 * share * share)
}

/// What the drive takes from the grid at 0.95.
fn drive() -> (f64, f64) {
    (41.2, 41.2 * 0.95f64.acos().tan())
}

#[test]
fn what_the_loads_take_is_seen_at_every_level() {
    let simulation = start(PLANT);
    let (drive, kvar) = drive();
    let (one, reactive, two) = (80.0 + drive, 60.0 + kvar, 160.0 - 75.0);
    let feeder = one + loss(1000.0, one, reactive);
    let whole = feeder + two + loss(500.0, two, 0.0);
    all(
        &simulation,
        &[
            ("PD", drive),
            ("FD", 0.95),
            ("PM", 40.0),
            ("PB", one),
            ("P1", one),
            ("R1", reactive),
            ("PF1", feeder),
            ("P2", two),
            ("PC", 0.0),
            ("P0", whole),
            ("Q0", reactive),
            ("FR", 40.0),
            ("N", 1200.0),
            ("U0", 20.0),
            ("UF", 20.0),
            ("UT", 400.0),
            ("UL", 400.0),
            ("UM", 400.0),
            ("I0", feeder.hypot(reactive) / (3f64.sqrt() * 20.0)),
            ("I1", 100.0 / (3f64.sqrt() * 0.4)),
        ],
    );
    assert_eq!(
        states(&simulation),
        ["running", "running", "running", "running"]
    );
}

#[test]
fn a_coupler_carries_power_against_its_arrow() {
    let mut simulation = start(PLANT);
    let (drive, _) = drive();
    let (one, two) = (80.0 + drive, 85.0);
    act(&mut simulation, &[("QC", Action::Close)]);
    // the larger one takes two thirds, as far as the losses leave them alike
    let before = [value(&simulation, "P1"), value(&simulation, "P2")];
    assert!((before[0] + before[1] - one - two).abs() < 1e-6);
    assert!((before[0] - 2.0 * before[1]).abs() < 3.0, "{before:?}");
    all(&simulation, &[("PC", before[0] - one)]);

    // the first transformer trips and is cut off: the second one has everything
    act(&mut simulation, &[("QF1", Action::Trip)]);
    let iron = loss(1000.0, loss(1000.0, 2.0, 0.0), 0.0);
    all(
        &simulation,
        &[
            ("P1", -iron),
            ("P2", one + two + iron),
            ("PC", -one - iron),
            // through the busbar goes what comes in, here from the coupler
            ("PB", one + iron),
            ("PF1", 0.0),
            ("UT", 400.0),
            ("UL", 400.0),
        ],
    );
    assert_eq!(states(&simulation)[..3], ["running", "running", "running"]);
}

#[test]
fn without_voltage_nothing_runs() {
    let mut simulation = start(PLANT);
    act(&mut simulation, &[("QF1", Action::Open)]);
    all(
        &simulation,
        &[
            ("P1", 0.0),
            ("PD", 0.0),
            ("N", 0.0),
            ("FR", 0.0),
            ("UT", 0.0),
            ("UL", 0.0),
            ("UM", 0.0),
            // an open switch has it on one side still
            ("UF", 20.0),
            ("P0", 85.0 + loss(500.0, 85.0, 0.0)),
        ],
    );
    assert_eq!(
        states(&simulation),
        ["stopped", "stopped", "stopped", "running"]
    );
    act(&mut simulation, &[("QE", Action::Close)]);
    all(&simulation, &[("P0", 0.0), ("U0", 0.0), ("PV1", 0.0)]);
    assert_eq!(states(&simulation)[3], "standby");
    // and all of it comes back by itself
    let back = [("QE", Action::Open), ("QF1", Action::Close)];
    act(&mut simulation, &back);
    assert_eq!(states(&simulation), ["running"; 4]);
    all(&simulation, &[("P1", 80.0 + drive().0)]);
}

#[test]
fn a_drive_that_stands_stops_its_motor_only() {
    let mut simulation = start(PLANT);
    act(&mut simulation, &[("D", Action::Trip)]);
    let wanted = [
        ("P1", 80.0),
        ("R1", 60.0),
        ("PD", 0.0),
        ("N", 0.0),
        ("UL", 400.0),
    ];
    all(&simulation, &wanted);
    assert_eq!(states(&simulation)[..3], ["running", "fault", "stopped"]);
}

#[test]
fn what_is_left_of_the_sun_goes_back() {
    let mut simulation = start(PLANT);
    let counted = value(&simulation, "E0");
    assert!(counted > 0.0);
    act(
        &mut simulation,
        &[
            ("M", Action::Stop),
            ("D", Action::Stop),
            ("Q2", Action::Open),
        ],
    );
    let counted = value(&simulation, "E0");
    let whole = loss(1000.0, 0.0, 0.0) + loss(500.0, 75.0, 0.0) - 75.0;
    all(&simulation, &[("P2", -75.0), ("P0", whole)]);
    simulation.run(60.0);
    all(&simulation, &[("E0", counted)]);
}

#[test]
fn a_transformer_warms_up_with_its_load() {
    let busy = PLANT.replace("motor M rated 100 kW", "motor M rated 1000 kW");
    let (mut cold, mut warm) = (start(PLANT), start(&busy));
    cold.run(3600.0);
    warm.run(3600.0);
    let (cold, warm) = (value(&cold, "TT"), value(&warm, "TT"));
    assert!((20.0..30.0).contains(&cold), "{cold}");
    assert!((55.0..69.0).contains(&warm), "{warm}");
}

/// Where nothing feeds the network but the sun, the grid is behind what feeds nothing.
#[test]
fn a_solar_plant_with_a_load_of_its_own() {
    let text = "unit A medium power
  inverter PV rated 100 kW to BB
  node BB
  motor M rated 50 kW from BB
  breaker Q from BB to G
  meter G
  measure power P on G range -100..100 kW
  state R on M values stopped, running
  state RPV on PV values stopped, running, standby
";
    let mut simulation = start(text);
    all(&simulation, &[("P", 35.0)]);
    act(&mut simulation, &[("PV", Action::Stop)]);
    all(&simulation, &[("P", -40.0)]);
    act(
        &mut simulation,
        &[("PV", Action::Start), ("Q", Action::Open)],
    );
    all(&simulation, &[("P", 0.0)]);
    assert_eq!(simulation.state(&id("R")), Some("stopped"));
    assert_eq!(simulation.state(&id("RPV")), Some("standby"));
}

/// The pump of a tank stops with its feeder, and the other way round its power is seen there.
#[test]
fn a_pump_hangs_on_its_feeder() {
    let text = "unit A medium water
  tank T volume 900 m3 level 90 %
  pump P flow 60 m3/h pressure 2 bar power-factor 0.8 from T to V
  valve V flow 50 m3/h drop 1 bar
  breaker Q0 medium power to BB
  node BB
  breaker Q1 medium power from BB to P
  measure flow F on V range 0..100 m3/h
  measure power PP on P range 0..10 kW
  measure power PQ on Q0 range 0..10 kW
  measure reactive-power QQ on Q0 range 0..10 kvar
";
    let mut simulation = start(text);
    let real = value(&simulation, "PP");
    assert!(real > 1.0, "{real}");
    simulation.run(60.0);
    let real = value(&simulation, "PP");
    assert!((value(&simulation, "PQ") - real).abs() < 1e-3);
    assert!((value(&simulation, "QQ") - real * 0.75).abs() < 1e-3);
    act(&mut simulation, &[("Q1", Action::Open)]);
    all(&simulation, &[("PP", 0.0), ("PQ", 0.0)]);
    let flow = value(&simulation, "F");
    assert!(flow < 0.1, "{flow}");
}

/// Three in a ring, and then two others of them: 90 kW are shared anew each time.
#[test]
fn rings_are_solved_again_after_switching() {
    let mut text = "unit A medium power\n  breaker Q0 to BB\n  node BB\n  node BL\n  \
                    motor M rated 112.5 kW from BL\n"
        .to_string();
    for i in 1..=3 {
        text += &format!(
            "  breaker Q{i} from BB to T{i}\n  transformer T{i} rated 1000 kVA to BL\n  \
             measure power P{i} on T{i} range 0..100 kW\n"
        );
    }
    let mut simulation = start(&text);
    all(&simulation, &[("P1", 30.0), ("P2", 30.0), ("P3", 30.0)]);
    for open in 1..=3 {
        let name = format!("Q{open}");
        act(&mut simulation, &[(&name, Action::Open)]);
        for i in 1..=3 {
            let power = value(&simulation, &format!("P{i}"));
            // the open one takes its iron losses from behind
            let wanted = if i == open { -2.0 } else { 46.0 };
            assert!((power - wanted).abs() < 0.1, "P{i} is {power}");
        }
        act(&mut simulation, &[(&name, Action::Close)]);
    }
}

/// 400 V of the motor are none of the busbar before the transformer.
#[test]
fn a_voltage_ends_at_a_transformer() {
    let simulation = start(
        "unit A medium power
  breaker Q0 to T
  transformer T rated 1000 kVA to BL
  node BL
  motor M rated 10 kW voltage 400 V from BL
  measure voltage U0 on Q0 range 0..24 kV
  measure voltage UT on BL range 0..1000 V
",
    );
    // in the middle of its range, as whatever nobody knows
    all(&simulation, &[("U0", 12.0), ("UT", 400.0)]);
}

/// Every measure of the switchroom that other tests share has a value that fits its range.
#[test]
fn the_switchroom_is_fed() {
    let text = include_str!("../../../tests/switchroom.plant");
    let plant = compile(&Files::single("t.plant", text)).plant.unwrap();
    let mut simulation = Simulation::new(&plant);
    simulation.run(5.0);
    // 36 kW of a motor, 36 kW and 3 % behind a drive, and what two transformers need
    let power = simulation.value(&Id::parse("MV/P").unwrap()).unwrap();
    assert!((77.0..77.5).contains(&power), "{power}");
    for tag in &plant.tags {
        if let Tag::Measure(m) = tag {
            let (value, (low, high)) = (simulation.value(&m.id).unwrap(), m.range.unwrap());
            assert!((low..=high).contains(&value), "{} {value}", m.id);
        }
    }
}

/// Each of three measures is a phase with all of its current; the strings of an inverter share it.
#[test]
fn three_currents_are_three_phases() {
    let simulation = start(
        "unit A medium power
  breaker Q voltage 400 V to M
  motor M rated 50 kW
  inverter PV rated 100 kW voltage 400 V to G
  meter G
  measure current I1, I2, I3 on Q range 0..100 A
  measure current S1, S2 on PV range 0..100 A
",
    );
    let whole = |kilowatts: f64| kilowatts / (3f64.sqrt() * 0.4);
    let phase = whole(40.0);
    // without a measure of it the sun gives 750 W/m2
    let string = whole(75.0) / 2.0;
    all(&simulation, &[("I1", phase), ("I2", phase), ("I3", phase)]);
    all(&simulation, &[("S1", string), ("S2", string)]);
}

/// A tripped breaker is open. `fault` in the words of a position means that nobody knows it.
#[test]
fn a_tripped_breaker_tells_that_it_is_open() {
    let mut simulation = start(
        "unit A medium power
  breaker Q voltage 400 V to M
  motor M rated 50 kW
  state POS on Q values moving, open, closed, fault
  state TRIP on Q values ready, tripped
  state OLD on Q values closed, fault
",
    );
    let words =
        |s: &Simulation| ["POS", "TRIP", "OLD"].map(|t| s.state(&id(t)).unwrap().to_string());
    assert_eq!(words(&simulation), ["closed", "ready", "closed"]);
    act(&mut simulation, &[("Q", Action::Trip)]);
    assert_eq!(words(&simulation), ["open", "tripped", "fault"]);
}

/// Two counters of one meter: what goes with the arrow, and what comes back.
#[test]
fn a_counter_of_what_is_given_counts_the_other_way() {
    let mut simulation = start(
        "unit A medium power
  breaker I1 voltage 400 V to B1
  breaker I2 normally open voltage 400 V to B2
  node B1
  node B2
  breaker C from B2 to B1
  generic L rated 100 kW from B2
  measure energy E, EG on C, C range 0..1000 kWh
  measure energy BACK on C range 0..1000 kWh given
  measure reactive-energy RB on C range 0..1000 kvarh given
",
    );
    simulation.run(3600.0);
    all(&simulation, &[("E", 0.0), ("EG", 0.0), ("RB", 0.0)]);
    let back = value(&simulation, "BACK");
    assert!((back - 80.0).abs() < 0.5, "{back}");
}
