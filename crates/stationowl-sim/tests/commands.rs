// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What the model takes for the effect of a command is what the simulated equipment then shows.

use stationowl_core::lang::scenario::Action;
use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Order;
use stationowl_sim::Simulation;

const PLANT: &str = r#"
unit A medium power
  pump P
  motor M to P
  generator G to B
  inverter I to B
  breaker B to N
  breaker C to N
  node N
  valve V from P
  valve W from P
  state S1 on P values stopped, running, fault
  state S2 on M values off, on, failed
  state S3 on G values ready, running, tripped
  state S4 on I values standby, running, off, fault
  state S5 on B values open, closed, tripped
  state S6 on C values off, on, tripped
  state S7 on V values closed, open
  state S8 on W values off, on
  command modbus tcp "d:502"
    P, M, G, I start coil 0
    P, M, G, I stop coil 10
    P, M, G, I, B, C reset coil 20
    V, W, B, C open coil 30
    V, W, B, C close coil 40
"#;

#[test]
fn the_effect_in_the_model_is_what_the_simulator_shows() {
    let outcome = compile(&Files::single("t.plant", PLANT));
    let plant = outcome.plant.expect("a good plant");
    assert_eq!(plant.commands.len(), 22);
    for command in &plant.commands {
        let mut simulation = Simulation::new(&plant);
        let mut shown_after = |action, state| {
            assert!(simulation.act(&command.equipment, action));
            simulation.step();
            simulation.value(state).unwrap() as usize
        };
        // the opposite first, so that something has to change
        let (before, action) = match command.order {
            Order::Start => (Action::Stop, Action::Start),
            Order::Stop => (Action::Start, Action::Stop),
            Order::Open => (Action::Close, Action::Open),
            Order::Close => (Action::Open, Action::Close),
            Order::Reset => (Action::Trip, Action::Reset),
        };
        let effect = plant.effect_of(command).expect("a state shows it");
        let first = shown_after(before, &effect.state.id);
        let then = shown_after(action, &effect.state.id);
        let name = command.name();
        assert!(!effect.values.contains(&first), "{name} already shown");
        assert!(effect.values.contains(&then), "{name} is not shown");
    }
}

const CONTROLLED: &str = r#"
unit A medium water
  tank T
  pump P from T to N
  node N
  measure level LT on T
  state RUN on P values stopped, running, fault
"#;

#[test]
fn a_reset_gives_back_what_runs_and_starts_nothing_that_was_stopped() {
    let plant = compile(&Files::single("t.plant", CONTROLLED))
        .plant
        .unwrap();
    let pump = plant.equipment[1].id.clone();
    let run = plant.tags[1].id().clone();
    assert_eq!((pump.as_str(), run.as_str()), ("A/P", "A/RUN"));
    let mut simulation = Simulation::new(&plant);
    let shown = |simulation: &mut Simulation| {
        simulation.step();
        simulation.value(&run).unwrap()
    };
    // stopped by a person: neither a reset nor a fault that is gone starts it
    assert!(simulation.order(&pump, Order::Stop));
    assert_eq!(shown(&mut simulation), 0.0);
    assert!(simulation.order(&pump, Order::Reset));
    assert_eq!(shown(&mut simulation), 0.0);
    simulation.act(&pump, Action::Trip);
    assert_eq!(shown(&mut simulation), 2.0);
    assert!(simulation.order(&pump, Order::Reset));
    assert_eq!(shown(&mut simulation), 0.0);
    // a changed plant goes on with it
    let mut changed = Simulation::new(&plant);
    changed.take_over(&simulation);
    assert_eq!(shown(&mut changed), 0.0);
    assert!(simulation.order(&pump, Order::Start));
    assert_eq!(shown(&mut simulation), 1.0);
    assert!(!simulation.order(&pump, Order::Open));
}
