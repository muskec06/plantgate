// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Which measures stand large beside a screen.

use stationowl_core::lang::{Files, compile};
use stationowl_layout::{cards, scene, screens};
use std::path::Path;

fn chosen(name: &str, screen: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let plant = compile(&Files::load(&root.join(name)).unwrap())
        .plant
        .unwrap();
    let all = screens(&plant);
    let scene = scene(all.iter().find(|s| s.id == screen).unwrap());
    let ids = cards(&plant, &scene);
    ids.iter().map(ToString::to_string).collect()
}

#[test]
fn what_has_alarms_comes_first_and_equal_units_last() {
    let hydraulic = ["HPU/PT1", "HPU/LT1", "HPU/TT1"];
    assert_eq!(chosen("hydraulic-unit", "HPU"), hydraulic);
    assert_eq!(
        chosen("pump-station", "PS"),
        ["PS/LT1", "PS/LT2", "PS/PT1", "PS/FT1"]
    );
    assert_eq!(chosen("solar-small", "PV"), ["PV/G1", "PV/TA"]);
    assert_eq!(
        chosen("solar-small", "GRID"),
        ["GRID/P", "GRID/U", "GRID/F"]
    );
    // the power of the plant, though nobody has set an alarm on it
    let whole = ["PV/G1", "GRID/P", "GRID/U", "GRID/F"];
    assert_eq!(chosen("solar-small", "plant-overview"), whole);
    let own = chosen("solar-small", "PV/INV07");
    assert!(
        own.len() == 4 && own.contains(&"PV/INV07/TMP".to_string()),
        "{own:?}"
    );
}

#[test]
fn a_counter_is_no_card() {
    let text = "unit A medium power\n  meter M from Q\n  breaker Q\n  \
        measure energy E on M range 0..9 MWh\n  \
        measure reactive-energy EQ on M range 0..9 Mvarh\n  \
        measure reactive-power RP on M range 0..9 kvar\n  \
        measure power-factor PF on M range -1..1\n";
    let plant = compile(&Files::single("t.plant", text)).plant.unwrap();
    let all = screens(&plant);
    let ids = cards(&plant, &scene(&all[0]));
    let ids: Vec<&str> = ids.iter().map(|id| id.as_str()).collect();
    assert_eq!(ids, ["A/RP", "A/PF"]);
}
