// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Nothing is called dead while something could feed it.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Medium, Plant};
use stationowl_layout::{scene, screens};
use stationowl_svg::{Live, Voltage, parts, svg, voltage_text};
use std::collections::BTreeMap;

/// Two feeders with a transformer each, and a coupler between what is behind them.
const TWO: &str = "unit A medium power
  breaker Q1 to T1
  breaker Q2 to T2
  transformer T1 rated 500 kVA to BL1
  transformer T2 rated 500 kVA to BL2
  node BL1
  node BL2
  breaker QC from BL1 to BL2
  disconnector Q3 from BL1 to M
  motor M rated 10 kW
  earthing-switch QE from BL2
  state S1, S2, SC on Q1, Q2, QC values open, closed, tripped, fault
  state S3 on Q3 values open, closed, moving
  state SE on QE values open, earthed
  state SM on M values stopped, running
  measure voltage U1 on BL1 range 0..500 V
  measure voltage UT on T1 range 0..500 V
  measure power P1 on Q1 range 0..500 kW
  measure current IC on QC range 0..500 A
";

fn plant(text: &str) -> Plant {
    let outcome = compile(&Files::single("t.plant", text));
    (outcome.plant).unwrap_or_else(|| panic!("{:?}", outcome.diagnostics))
}

fn live(plant: &Plant, values: &[(&str, f64)]) -> Live {
    Live::new(plant, |tag| {
        // the last one counts, so that a test can change one
        let mut own = values.iter().rev();
        own.find(|(name, _)| tag.as_str() == format!("A/{name}"))
            .map(|(_, value)| *value)
    })
}

fn line(live: &Live, from: &str, to: &str) -> Voltage {
    let (from, to) = (format!("A/{from}"), format!("A/{to}"));
    (live.voltages.line(&from, &to, Some(Medium::Power))).unwrap()
}

fn bar(live: &Live, name: &str) -> Voltage {
    live.voltages.place(&format!("A/{name}")).unwrap()
}

const OPEN: f64 = 0.0;
const CLOSED: f64 = 1.0;
const TRIPPED: f64 = 2.0;
const FAULT: f64 = 3.0;

/// The start of the tests: all switches open, nothing earthed.
const ALL_OPEN: [(&str, f64); 6] = [
    ("S1", OPEN),
    ("S2", OPEN),
    ("SC", OPEN),
    ("S3", OPEN),
    ("SE", OPEN),
    ("SM", 0.0),
];

#[test]
fn every_position_of_two_feeders_and_a_coupler() {
    use Voltage::{Dead, Live, Unknown};
    let plant = plant(TWO);
    // open, closed, tripped, with a fault, and without a value
    let all = [Some(OPEN), Some(CLOSED), Some(TRIPPED), Some(FAULT), None];
    let way = |position: Option<f64>| match position {
        Some(CLOSED) => Live,
        Some(OPEN | TRIPPED) => Dead,
        _ => Unknown,
    };
    // what comes through a switch from a side that has this
    let through = |side: Voltage, switch: Voltage| side.min(switch);
    let mut seen = 0;
    for one in all {
        for two in all {
            for coupler in all {
                let positions = [("S1", one), ("S2", two), ("SC", coupler)];
                let known = positions.iter().filter_map(|(n, p)| Some((*n, (*p)?)));
                let live = live(&plant, &known.collect::<Vec<_>>());
                let (a, b, c) = (way(one), way(two), way(coupler));
                let left = a.max(through(b, c));
                let right = b.max(through(a, c));
                let case = format!("{one:?} {two:?} {coupler:?}");
                for (found, wanted) in [
                    (bar(&live, "BL1"), left),
                    (bar(&live, "BL2"), right),
                    (line(&live, "BL1", "QC"), left),
                    (line(&live, "QC", "BL2"), right),
                    (line(&live, "Q1", "T1"), left),
                    (line(&live, "T2", "BL2"), right),
                    (line(&live, "BL2", "QE"), right),
                ] {
                    assert_eq!(found, wanted, "{case}");
                }
                seen += 1;
            }
        }
    }
    assert_eq!(seen, 125);
}

/// 500 V is the range, so 1 V is the noise of the device and 20 V are none.
#[test]
fn a_measure_counts_more_than_a_position() {
    let plant = plant(TWO);
    let with = |more: &[(&str, f64)]| live(&plant, &[&ALL_OPEN[..], more].concat());
    let fed = with(&[("U1", 20.0)]);
    assert_eq!(bar(&fed, "BL1"), Voltage::Live);
    // and before the transformer there is one then, too
    assert_eq!(line(&fed, "Q1", "T1"), Voltage::Live);
    assert_eq!(bar(&fed, "BL2"), Voltage::Dead);
    assert_eq!(bar(&with(&[("U1", 1.0)]), "BL1"), Voltage::Dead);
    // the grid is off, though the breaker is closed
    let off = with(&[("S1", CLOSED), ("U1", 0.0)]);
    assert_eq!(bar(&off, "BL1"), Voltage::Dead);
    // two devices contradict each other: the one that has seen something is believed
    let both = with(&[("U1", 0.0), ("UT", 400.0)]);
    assert_eq!(bar(&both, "BL1"), Voltage::Live);
    // it has none, whatever the coupler does
    let beside = with(&[("S2", CLOSED), ("SC", FAULT), ("U1", 0.0)]);
    assert_eq!(bar(&beside, "BL1"), Voltage::Dead);
    assert_eq!(bar(&beside, "BL2"), Voltage::Live);
}

/// A device on an open breaker measures one of its sides, and nobody knows which.
#[test]
fn an_open_switch_has_two_sides() {
    let plant = plant(
        "unit A medium power
  breaker Q0 to BB
  node BB
  breaker Q from BB to M
  motor M rated 5 kW
  state S0, S on Q0, Q values open, closed
  measure voltage U on Q range 0..500 V
",
    );
    let found = |values: &[(&str, f64)]| {
        let live = live(&plant, values);
        (bar(&live, "BB"), line(&live, "Q", "M"))
    };
    use Voltage::{Dead, Live, Unknown};
    assert_eq!(found(&[("S0", 1.0), ("S", 0.0), ("U", 0.0)]), (Live, Dead));
    assert_eq!(found(&[("S0", 1.0), ("S", 1.0), ("U", 0.0)]), (Dead, Dead));
    assert_eq!(
        found(&[("S0", 0.0), ("S", 0.0), ("U", 400.0)]),
        (Unknown, Unknown)
    );
    assert_eq!(
        found(&[("S0", 0.0), ("S", 1.0), ("U", 400.0)]),
        (Live, Live)
    );
}

#[test]
fn what_takes_power_has_a_voltage() {
    let plant = plant(TWO);
    let with = |more: &[(&str, f64)]| live(&plant, &[&ALL_OPEN[..], more].concat());
    let runs = with(&[("SM", 1.0)]);
    assert_eq!(line(&runs, "Q3", "M"), Voltage::Live);
    assert_eq!(bar(&runs, "BL1"), Voltage::Dead);
    // a current through an open coupler: one of both is wrong
    let strange = with(&[("IC", 100.0)]);
    assert_eq!(bar(&strange, "BL1"), Voltage::Unknown);
    assert_eq!(bar(&strange, "BL2"), Voltage::Unknown);
    let strange = with(&[("IC", 100.0), ("SC", CLOSED)]);
    assert_eq!(bar(&strange, "BL2"), Voltage::Live);
    // also when it goes back
    let back = with(&[("S1", CLOSED), ("P1", -100.0), ("U1", 0.0)]);
    assert_eq!(bar(&back, "BL1"), Voltage::Live);
}

#[test]
fn an_earth_goes_as_far_as_the_metal() {
    let plant = plant(TWO);
    let with = |more: &[(&str, f64)]| live(&plant, &[&ALL_OPEN[..], &[("SE", 1.0)], more].concat());
    let earthed = with(&[("SC", CLOSED), ("S3", CLOSED)]);
    for place in ["BL1", "BL2"] {
        assert_eq!(bar(&earthed, place), Voltage::Earthed);
    }
    assert_eq!(line(&earthed, "Q3", "M"), Voltage::Earthed);
    assert_eq!(line(&earthed, "BL2", "QE"), Voltage::Earthed);
    assert_eq!(line(&earthed, "T2", "BL2"), Voltage::Earthed);
    // the other winding of the transformer is not
    assert_eq!(line(&earthed, "Q2", "T2"), Voltage::Dead);
    assert_eq!(bar(&with(&[]), "BL1"), Voltage::Dead);
    // a feeder that is closed on an earth cannot be as it is told
    assert_eq!(bar(&with(&[("S2", CLOSED)]), "BL2"), Voltage::Unknown);
    assert_eq!(bar(&with(&[("S2", FAULT)]), "BL2"), Voltage::Unknown);
    let measured = with(&[("SC", CLOSED), ("U1", 300.0)]);
    assert_eq!(bar(&measured, "BL2"), Voltage::Live);
    let measured = with(&[("SC", CLOSED), ("S2", CLOSED), ("U1", 0.0)]);
    assert_eq!(bar(&measured, "BL2"), Voltage::Earthed);
}

#[test]
fn a_position_is_known_only_when_all_agree() {
    let text = "unit A medium power
  breaker Q to BB
  node BB
  motor M rated 5 kW from BB
  state S on Q values open, closed
  state T on Q values off, on
  state SPRING on Q values charged, discharged
";
    let plant = plant(text);
    let found = |values: &[(&str, f64)]| bar(&live(&plant, values), "BB");
    assert_eq!(found(&[("S", 0.0), ("T", 0.0)]), Voltage::Dead);
    assert_eq!(found(&[("S", 1.0), ("T", 1.0)]), Voltage::Live);
    for against in [[("S", 0.0), ("T", 1.0)], [("S", 1.0), ("T", 0.0)]] {
        assert_eq!(found(&against), Voltage::Unknown);
    }
    assert_eq!(found(&[("S", 0.0)]), Voltage::Unknown);
    // without a word about its position in the plant
    let silent = text.replace("  state", "  # state");
    let plant = self::plant(&silent);
    assert_eq!(bar(&live(&plant, &[]), "BB"), Voltage::Unknown);
}

#[test]
fn a_protection_tells_only_that_it_has_tripped() {
    let plant = plant(
        "unit A medium power
  breaker Q to BB
  node BB
  motor M rated 5 kW from BB
  state POS on Q values moving, open, closed, fault
  state TRIP on Q values ready, tripped
",
    );
    let found = |values: &[(&str, f64)]| bar(&live(&plant, values), "BB");
    use Voltage::{Dead, Live, Unknown};
    assert_eq!(found(&[("POS", 2.0), ("TRIP", 0.0)]), Live);
    assert_eq!(found(&[("POS", 1.0), ("TRIP", 0.0)]), Dead);
    assert_eq!(found(&[("POS", 1.0), ("TRIP", 1.0)]), Dead);
    assert_eq!(found(&[("POS", 1.0)]), Dead);
    assert_eq!(found(&[("POS", 2.0), ("TRIP", 1.0)]), Unknown);
    assert_eq!(found(&[("TRIP", 0.0)]), Unknown);
}

#[test]
fn electronics_are_no_gap() {
    let plant = plant(
        "unit A medium power
  breaker Q to D
  drive D rated 5 kW to M
  motor M
  state S on Q values open, closed
  state R on D values stopped, running
  measure voltage U on D range 0..500 V
",
    );
    let found = |values: &[(&str, f64)]| {
        let live = live(&plant, values);
        (line(&live, "Q", "D"), line(&live, "D", "M"))
    };
    use Voltage::{Dead, Live, Unknown};
    assert_eq!(found(&[("S", 1.0), ("R", 1.0)]), (Live, Live));
    assert_eq!(found(&[("S", 1.0), ("R", 0.0)]), (Live, Unknown));
    assert_eq!(
        found(&[("S", 1.0), ("R", 0.0), ("U", 0.0)]),
        (Live, Unknown)
    );
    assert_eq!(found(&[("S", 0.0), ("R", 0.0)]), (Dead, Dead));
    assert_eq!(
        found(&[("S", 0.0), ("R", 0.0), ("U", 300.0)]),
        (Live, Unknown)
    );
}

#[test]
fn inverters_and_generators_feed_while_they_run() {
    let text = "unit A medium power
  inverter PV rated 50 kW to BB
  node BB
  breaker Q from BB to G
  meter G
  state R on PV values stopped, running, fault
  state S on Q values open, closed
  measure voltage UDC on PV range 0..1000 V
  measure voltage U on G range 0..500 V
";
    let plant = plant(text);
    let found = |values: &[(&str, f64)]| {
        let live = live(&plant, values);
        (bar(&live, "BB"), line(&live, "Q", "G"))
    };
    use Voltage::{Dead, Live, Unknown};
    // the grid is behind the meter
    assert_eq!(found(&[("R", 0.0), ("S", 0.0)]), (Dead, Live));
    assert_eq!(found(&[("R", 0.0), ("S", 1.0)]), (Live, Live));
    assert_eq!(found(&[("R", 1.0), ("S", 0.0), ("U", 0.0)]), (Live, Dead));
    assert_eq!(found(&[("S", 0.0)]), (Unknown, Live));
    // the strings have a voltage all day
    let day = [("R", 0.0), ("S", 0.0), ("UDC", 700.0)];
    assert_eq!(found(&day), (Dead, Live));

    let alone = "unit A medium power
  generator G rated 50 kW to BB
  node BB
  motor M rated 5 kW from BB
  state R on G values stopped, running
";
    let plant = self::plant(alone);
    for (value, wanted) in [(0.0, Dead), (1.0, Live)] {
        assert_eq!(bar(&live(&plant, &[("R", value)]), "BB"), wanted);
    }
    // nobody says what feeds this one
    let plant = self::plant(
        "unit A medium power\n  node BB\n  motor M rated 5 kW from BB\n  motor N rated 5 kW to BB\n",
    );
    assert_eq!(bar(&live(&plant, &[]), "BB"), Unknown);
}

/// A line of an overview stands for several, and shows the one that matters.
#[test]
fn many_lines_in_one_show_the_worst() {
    let plant = plant(
        "unit A medium power
  breaker Q1 to A1
  breaker Q2 to A2
  node A1
  node A2
  state S1, S2 on Q1, Q2 values open, closed
unit B medium power
  motor M1 from A/A1 rated 5 kW
  motor M2 from A/A2 rated 5 kW
",
    );
    let found = |one: f64, two: f64| {
        let live = live(&plant, &[("S1", one), ("S2", two)]);
        live.voltages.line("A", "B", Some(Medium::Power)).unwrap()
    };
    assert_eq!(found(0.0, 0.0), Voltage::Dead);
    assert_eq!(found(0.0, 1.0), Voltage::Live);
    assert_eq!(found(1.0, 0.0), Voltage::Live);
}

#[test]
fn it_is_seen_without_colours() {
    let plant = plant(TWO);
    let screen = &screens(&plant)[0];
    let scene = scene(screen);
    let drawn = |values: &[(&str, f64)]| {
        let live = live(&plant, values);
        // whatever a page replaces is what a new drawing has
        let whole = svg(&scene, &live);
        let parts: BTreeMap<String, String> = parts(&scene, &live).into_iter().collect();
        for part in parts.values() {
            assert!(whole.contains(part.as_str()), "{part}");
        }
        (parts, voltage_text(&scene, &live))
    };
    let closed = [("S1", CLOSED), ("S2", CLOSED), ("SC", CLOSED)];
    let (parts, text) = drawn(&[&ALL_OPEN[..], &closed].concat());
    let busbar = &parts["A/BL1 busbar"];
    assert_eq!(busbar, r#"<g class="flow" data-id="A/BL1 busbar"></g>"#);
    assert!(text.contains("live A/BL1\n") && text.contains("live A/BL1 -> A/QC\n"));
    assert!(text.contains("no proof"), "{text}");

    let (parts, text) = drawn(&[&ALL_OPEN[..], &[("SE", 1.0)]].concat());
    assert!(parts["A/BL1 busbar"].contains(r#"class="hollow dead""#));
    assert!(parts["A/BL1 A/QC power"].contains(r#"class="volt dead""#));
    assert!(!parts["A/BL1 A/QC power"].contains("earth"));
    assert!(parts["A/BL2 busbar"].contains(r#"class="earth""#));
    assert!(parts["A/BL2 A/QE power"].contains(r#"class="earth""#));
    assert!(text.contains("earthed A/BL2 -> A/QE\n"), "{text}");

    let (parts, text) = drawn(&[]);
    assert!(parts["A/BL2 busbar"].contains(">?<"));
    assert!(parts["A/BL2 A/QE power"].contains(">?<"));
    assert!(text.contains("unknown A/BL2\n"), "{text}");
}

/// The switch on a cable, without an arrow, and a plant without any electricity.
#[test]
fn every_line_of_the_switchroom_has_a_word() {
    let plant = plant(include_str!("../../../tests/switchroom.plant"));
    let live = Live::new(&plant, |_| None);
    for screen in screens(&plant) {
        let scene = scene(&screen);
        let lines = scene
            .pipes
            .iter()
            .filter(|p| p.medium == Some(Medium::Power));
        for line in lines {
            let found = live.voltages.line(&line.from, &line.to, line.medium);
            assert!(found.is_some(), "{} {}", line.from, line.to);
        }
    }
    // the earth of a cable is on the side of the switch that is drawn
    let earth = Live::new(&plant, |tag| match tag.as_str() {
        "MV/Q0" => Some(0.0),
        "MV/E1" => Some(1.0),
        _ => None,
    });
    let found = |to: &str| (earth.voltages).line("MV/QF0", to, Some(Medium::Power));
    assert_eq!(found("MV/QE1"), Some(Voltage::Earthed));
    assert_eq!(found("MV/QB1"), Some(Voltage::Earthed));
    let screen = screens(&plant).into_iter().find(|s| s.id == "MV").unwrap();
    let parts: BTreeMap<String, String> = parts(&scene(&screen), &earth).into_iter().collect();
    assert!(parts["MV/QF0 MV/QE1 power"].contains("volt earthed"));
    // power goes through a disconnector of which nobody hears: so it must be closed
    for (power, wanted) in [(300.0, Voltage::Live), (0.0, Voltage::Unknown)] {
        let values = Live::new(&plant, |tag| match tag.as_str() {
            "MV/Q0" => Some(1.0),
            "MV/P" => Some(power),
            _ => None,
        });
        assert_eq!(values.voltages.place("MV/BB"), Some(wanted));
    }
    let water = self::plant("unit A medium water\n  tank T\n  pump P from T to N\n  node N\n");
    let live = Live::new(&water, |_| None);
    assert_eq!(live.voltages, stationowl_svg::Voltages::default());
    let scene = scene(&screens(&water)[0]);
    assert_eq!(voltage_text(&scene, &live), "");
}
