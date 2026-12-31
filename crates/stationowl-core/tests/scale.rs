// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A large plant from one template: 10 units × 35 instances.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use stationowl_core::lang::{Files, compile};
use std::time::{Duration, Instant};

const TEMPLATE: &str = r#"
template INV "Inverter" medium power
  inverter U to bus
  measure power PAC on U range 0..60 kW
  measure voltage U1..U3 on U range 0..500 V
  measure current I1..I3 on U range 0..100 A
  measure temperature TMP on U range -20..90 C
  state RUN on U values stopped, running, fault
  alarm TMP > 75 C priority high "Inverter hot"
  alarm RUN == fault priority high "Inverter fault"
  source modbus tcp "10.0.0.20:502"
    PAC, U1..U3, I1..I3 input 0 u16
    TMP input 7 i16
    RUN input 8 u16
"#;

#[test]
fn ten_units_of_35_instances_resolve_in_under_a_second() {
    let mut text = TEMPLATE.to_string();
    for unit in 1..=10 {
        text += &format!("unit ST{unit:02}\n  node bus\n  use INV x 35 step station 1");
        text += &format!(" offset address {}\n", unit * 100);
    }
    let files = Files::single("large.plant", &text);
    let timed = || {
        let start = Instant::now();
        let outcome = compile(&files);
        (start.elapsed(), outcome)
    };
    // the fastest of three: a computer that stands still for a moment is not a slow resolver
    let (time, outcome) = (0..3).map(|_| timed()).min_by_key(|(t, _)| *t).unwrap();
    assert_eq!(outcome.diagnostics, []);
    let plant = outcome.plant.unwrap();
    assert_eq!(plant.units.len(), 10 + 350);
    assert_eq!(plant.tags.len(), 350 * 9);
    assert_eq!(plant.alarms.len(), 350 * 2);
    assert_eq!(plant.sources.len(), 350 * 9);
    // even in a debug build
    assert!(time < Duration::from_secs(1), "took {time:?}");
}
