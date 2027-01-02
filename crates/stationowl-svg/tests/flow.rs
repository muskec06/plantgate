// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A pipe moves only where the model and the values prove a flow.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::Plant;
use stationowl_layout::{scene, screens};
use stationowl_svg::{Live, parts};
use std::path::Path;

fn plant(text: &str) -> Plant {
    compile(&Files::single("t.plant", text)).plant.unwrap()
}

fn example(name: &str) -> Plant {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    compile(&Files::load(&root.join(name)).unwrap())
        .plant
        .unwrap()
}

/// The connections with a flow as `P F1`, without the unit before the names.
fn flows(plant: &Plant, values: &[(&str, f64)]) -> Vec<String> {
    let live = Live::new(plant, |tag| {
        let own = values.iter().find(|(id, _)| *id == tag.as_str());
        own.map(|(_, value)| *value)
    });
    let short = |id: &str| id.split_once('/').unwrap().1.to_string();
    let flows = live.flows.iter();
    flows
        .map(|f| format!("{} {}", short(&f.from), short(&f.to)))
        .collect()
}

const LINE: &str = "unit A medium water
  tank T1
  tank T2
  pump P from T1 to V
  valve V to M
  meter M to T2
  measure flow F on M range 0..100 m3/h
  state RUN on P values stopped, running, fault
  state OPEN on V values closed, open
";

#[test]
fn a_running_pump_moves_what_can_go_one_way_only() {
    let plant = plant(LINE);
    assert_eq!(flows(&plant, &[]), [""; 0]);
    let all = ["T1 P", "P V", "V M", "M T2"];
    assert_eq!(flows(&plant, &[("A/RUN", 1.0)]), all);
    assert_eq!(flows(&plant, &[("A/F", 40.0)]), all);
    // an open valve alone proves nothing
    assert_eq!(flows(&plant, &[("A/OPEN", 1.0)]), [""; 0]);
}

#[test]
fn what_is_shut_or_measured_to_be_zero_stops_it() {
    let plant = plant(LINE);
    for against in [("A/OPEN", 0.0), ("A/F", 0.2), ("A/F", -30.0)] {
        let shown = flows(&plant, &[("A/RUN", 1.0), against]);
        // backwards through the meter: only up to it is the pump believed
        // against the arrow: the pump moves something, but not through the lines at this meter
        let left = if against.1 < 0.0 { 2 } else { 0 };
        assert_eq!(shown.len(), left, "{against:?}: {shown:?}");
    }
    for state in [0.0, 2.0] {
        assert_eq!(flows(&plant, &[("A/RUN", state)]), [""; 0]);
    }
}

#[test]
fn where_it_can_go_two_ways_nobody_guesses() {
    let text = "unit A medium water
  node N
  tank T1
  tank T2
  tank T3
  pump P from T1 to N
  valve V2 from N to T2
  valve V3 from N to T3
  state RUN on P values stopped, running
  state S2 on V2 values closed, open
  state S3 on V3 values closed, open
";
    let both = plant(text);
    assert_eq!(flows(&both, &[("A/RUN", 1.0)]), ["T1 P", "P N"]);
    let one = flows(&both, &[("A/RUN", 1.0), ("A/S3", 0.0)]);
    assert_eq!(one, ["T1 P", "P N", "N V2", "V2 T2"]);
    // what hangs on the header can take it
    let hung = plant(&text.replace("  tank T3\n", "  tank T3\n  accumulator A1 on N\n"));
    assert_eq!(
        flows(&hung, &[("A/RUN", 1.0), ("A/S3", 0.0)]),
        ["T1 P", "P N"]
    );
}

#[test]
fn oil_and_water_of_an_exchanger_are_two_ways() {
    let plant = plant(
        "unit A medium oil
  tank T1
  tank T2
  pump P from T1 to E
  heat-exchanger E to T2
  state RUN on P values stopped, running
unit B medium water
  tank W1 to A/E
  tank W2 from A/E
",
    );
    assert_eq!(flows(&plant, &[("A/RUN", 1.0)]), ["T1 P", "P E", "E T2"]);
}

#[test]
fn units_and_equal_frames_show_the_flow_inside_them() {
    let shown = |plant: &Plant, screen: &str, values: &dyn Fn(&str) -> Option<f64>| {
        let live = Live::new(plant, |tag| values(tag.as_str()));
        let all = screens(plant);
        let scene = scene(all.iter().find(|s| s.id == screen).unwrap());
        let parts = parts(&scene, &live);
        let mut ids: Vec<_> = parts.iter().map(|(id, _)| id.clone()).collect();
        ids.sort();
        let count = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), count, "two groups with one id");
        let moving = parts.into_iter().filter(|(_, svg)| svg.contains("\"run\""));
        moving.map(|(id, _)| id).collect::<Vec<_>>()
    };
    let solar = example("solar-small");
    let sun = |id: &str| match id {
        "PV/INV35/PAC" => Some(20.0),
        "GRID/CB" => Some(1.0),
        _ => None,
    };
    let field = ["PV/INV01..INV35 PV/bus power", "PV/bus GRID/Q1 power"];
    assert_eq!(shown(&solar, "PV", &sun), field);
    assert_eq!(shown(&solar, "plant-overview", &sun), ["PV GRID power"]);
    let night = |id: &str| id.ends_with("/PAC").then_some(0.0);
    assert_eq!(shown(&solar, "PV", &night), [""; 0]);
    let pumps = example("pump-station");
    let first = |id: &str| match id {
        "PS/L1/RUN" => Some(1.0),
        "PS/L2/RUN" | "PS/L3/RUN" => Some(0.0),
        _ => None,
    };
    assert_eq!(shown(&pumps, "PS", &first).len(), 7);
}

#[test]
fn the_one_that_is_not_like_the_others_stands_out() {
    let solar = example("solar-small");
    let all = screens(&solar);
    let scene = scene(all.iter().find(|s| s.id == "PV").unwrap());
    let odd = |values: &dyn Fn(&str) -> Option<f64>| {
        let live = Live::new(&solar, |tag| values(tag.as_str()));
        let odd = parts(&scene, &live)
            .into_iter()
            .filter(|(_, svg)| svg.starts_with("<g class=\"odd\""));
        odd.map(|(id, _)| id).collect::<Vec<_>>()
    };
    assert_eq!(odd(&|_| None), [""; 0]);
    let usual = |id: &str| match id.rsplit('/').next() {
        Some("PAC") => Some(37.0),
        Some("RUN") => Some(2.0),
        _ => None,
    };
    assert_eq!(odd(&usual), [""; 0]);
    let one = |id: &str| match id {
        "PV/INV07/PAC" => Some(20.0),
        "PV/INV08/PAC" => None,
        // within a tenth of the range
        "PV/INV09/PAC" => Some(33.0),
        "PV/INV10/RUN" => Some(1.0),
        _ => usual(id),
    };
    let told = ["PV/INV07/PAC", "PV/INV08/PAC", "PV/INV10/RUN"];
    assert_eq!(odd(&one), told);
}

/// 300 kW come in. A switch to earth takes none of it, so the busbar still has one way on.
#[test]
fn nothing_flows_to_earth() {
    let text = include_str!("../../../tests/switchroom.plant")
        .replace("\"Cable earth\" on QF0", "\"Cable earth\" on QB1")
        .replace(" from BB to T2\n", "\n");
    let way = ["BB QF1", "QB1 BB", "QF0 QB1", "QF1 T1", "T1 BL"];
    // followed from the intake on, and from the transformer back
    for place in ["P on QF0", "P on T1"] {
        let plant = plant(&text.replace("P on QF0", place));
        for earth in [
            vec![],
            vec![("MV/E2", 0.0)],
            vec![("MV/E2", 1.0), ("MV/E1", 1.0)],
        ] {
            let mut told = flows(&plant, &[vec![("MV/P", 300.0)], earth].concat());
            told.sort();
            assert_eq!(told, way, "{place}");
        }
    }
    // a disconnector that is open ends it
    let open = [("MV/P", 300.0), ("MV/B1", 1.0)];
    assert_eq!(flows(&plant(&text), &open), [""; 0]);
}

/// Two busbars with a coupler that is written from the first to the second.
const COUPLED: &str = "unit A medium power
  node B1
  node B2
  breaker I1 to B1
  breaker I2 to B2
  breaker C from B1 to B2
  breaker F1 from B1 to L1
  breaker F2 from B2 to L2
  generic L1
  generic L2
  measure power P1, P2, PC, PF1, PF2 on I1, I2, C, F1, F2 range -100..100 kW
";

#[test]
fn a_busbar_that_is_fed_against_the_arrow_still_feeds() {
    let plant = plant(COUPLED);
    let normal = ["I1 B1", "I2 B2", "B1 F1", "F1 L1", "B2 F2", "F2 L2"];
    let values = [
        ("A/P1", 40.0),
        ("A/P2", 50.0),
        ("A/PC", 0.0),
        ("A/PF1", 40.0),
        ("A/PF2", 50.0),
    ];
    assert_eq!(flows(&plant, &values), normal);
    let values = [
        ("A/P1", 0.0),
        ("A/P2", 90.0),
        ("A/PC", -40.0),
        ("A/PF1", 40.0),
        ("A/PF2", 50.0),
    ];
    assert_eq!(flows(&plant, &values), normal[1..]);
    // the coupler's own lines are not drawn as if they went with the arrow
    let values = [("A/P2", 90.0), ("A/PC", -40.0), ("A/PF1", 40.0)];
    let shown = flows(&plant, &values);
    assert!(!shown.iter().any(|f| f.contains('C')), "{shown:?}");
}

#[test]
fn a_pump_does_not_push_through_a_meter_that_says_otherwise() {
    let plant = plant(
        "unit A medium water
  tank T1
  pump P from T1 to M
  meter M to T2
  tank T2
  measure flow F on M range -100..100 m3/h
  state RUN on P values stopped, running
",
    );
    let shown = flows(&plant, &[("A/RUN", 1.0), ("A/F", -30.0)]);
    assert_eq!(shown, ["T1 P"]);
}
