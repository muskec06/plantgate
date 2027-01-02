// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Which tags count, and the energy of a simulated factory.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Id, Plant};
use stationowl_energy::{Limits, Meter, Millis, Origin, Source, Total, sources, sum};
use stationowl_sim::{Action, Simulation};
use std::path::Path;

fn plant(text: &str) -> Plant {
    let outcome = compile(&Files::single("t.plant", text));
    (outcome.plant).unwrap_or_else(|| panic!("{:?}", outcome.diagnostics))
}

#[test]
fn a_counter_goes_before_a_power() {
    let plant = plant(
        "unit A medium power
  breaker Q to M
  motor M rated 50 kW
  transformer T rated 2 MVA
  meter G
  measure energy E on Q range 0..1000 MWh
  measure power P on Q range -2..1 MW
  measure reactive-power R on Q range 0..50 kvar
  measure energy EM on M range 0..1000 kWh
  measure energy ET on T range 0..1000 kWh
  measure reactive-energy EG on G range 0..1000 kvarh given
  measure power PG on G range 0..30 kW
  measure current I on G range 0..30 A
source modbus tcp \"10.0.0.1:502\"
  A/E input 0 u32 scale 0.01
  A/EM input 2 u32 scale 0.1
",
    );
    let found: Vec<_> = (sources(&plant).iter())
        .map(|s| {
            let Limits { most, step } = s.limits;
            (
                s.tag.to_string(),
                s.origin,
                s.reactive,
                s.factor,
                most,
                step,
            )
        })
        .collect();
    let given = sources(&plant).iter().filter(|s| s.given).count();
    assert_eq!(given, 1);
    let wanted = [
        ("A/E", Origin::Counter, false, 1000.0, Some(2000.0), 10.0),
        ("A/R", Origin::Power, true, 1.0, Some(50.0), 0.0),
        ("A/EM", Origin::Counter, false, 1.0, Some(50.0), 0.1),
        ("A/ET", Origin::Counter, false, 1.0, Some(2000.0), 0.0),
        ("A/EG", Origin::Counter, true, 1.0, None, 0.0),
        ("A/PG", Origin::Power, false, 1.0, Some(30.0), 0.0),
    ];
    assert_eq!(
        found,
        wanted.map(|(tag, a, b, c, d, e)| (tag.to_string(), a, b, c, d, e))
    );
}

/// Three hours of the factory; transformer 1 is lost after one and the coupler takes over, read
/// every ten seconds.
#[test]
fn the_feeders_of_a_factory_add_up_to_its_incomers() {
    const HOUR: Millis = 3_600_000;
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/factory-supply");
    let plant = compile(&Files::load(&folder).unwrap()).plant.unwrap();
    let mut meters: Vec<(Source, Meter)> = (sources(&plant).into_iter())
        .map(|s| (s.clone(), s.meter(60_000)))
        .collect();
    let mut simulation = Simulation::new(&plant);
    let act = |simulation: &mut Simulation, id: &str, action| {
        assert!(simulation.act(&Id::parse(id).unwrap(), action));
    };
    for step in 0..=3 * 360 {
        if step == 360 {
            act(&mut simulation, "MV/Q1/Q", Action::Trip);
            act(&mut simulation, "LV/IN1/Q", Action::Open);
            act(&mut simulation, "LV/QC", Action::Close);
        }
        for (source, meter) in &mut meters {
            let value = simulation.value(&source.tag).map(|v| v * source.factor);
            meter.read(step * 10_000, value);
        }
        simulation.run(10.0);
    }
    let all: Vec<(Source, Total)> = (meters.into_iter())
        .map(|(source, mut meter)| (source, sum(&meter.take(Millis::MAX), 0, 3 * HOUR)))
        .collect();
    let of = |tag: &str| all.iter().find(|(s, _)| s.tag.as_str() == tag).unwrap().1;
    let near = |is: f64, wanted: f64, by: f64| {
        assert!((is - wanted).abs() < wanted * by, "{is}, not {wanted}");
    };
    // each is known all the time, and the counter of the intake never began anew
    assert!(all.iter().all(|(_, t)| t.known() == 1.0 && t.restarts == 0));
    let feeders = ["LV/F1/P", "LV/F2/P", "LV/F3/P", "LV/F4/P"].map(|f| of(f).forward);
    let incomers = of("LV/IN1/P").forward + of("LV/IN2/P").forward;
    near(feeders.iter().sum(), incomers, 1e-3);
    // what the transformers lose lies between
    let (intake, behind) = (
        of("MV/E0/E").forward,
        of("MV/Q1/P").forward + of("MV/Q2/P").forward,
    );
    near(behind, intake, 1e-3);
    assert!(
        intake > incomers && intake < incomers * 1.02,
        "{intake} {incomers}"
    );
    // 345.4 kW went over the coupler against its arrow for two hours
    near(of("LV/PC").back, 345.4 * 2.0, 3e-3);
    assert_eq!(of("LV/PC").forward, 0.0);
    // the intake has a counter, so its power is not added up as well
    assert!(!all.iter().any(|(s, _)| s.tag.as_str() == "MV/E0/P"));
}
