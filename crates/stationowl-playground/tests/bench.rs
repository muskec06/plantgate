// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What the page of the playground gets to see.

use stationowl_mcp::Json;
use stationowl_playground::Bench;

const PLANT: &str = include_str!("../../../examples/hydraulic-unit/plant.plant");

fn list<'a>(json: &'a Json, key: &str) -> &'a [Json] {
    json.get(key).unwrap().as_list()
}

#[test]
fn a_pump_trips_and_the_alarm_comes() {
    let mut bench = Bench::default();
    assert_eq!(bench.step(1.0), Json::Null);
    assert_eq!(bench.draw("HPU"), "");
    let read = bench.read(PLANT);
    assert_eq!(read.get("good"), Some(&Json::Bool(true)));
    assert_eq!(list(&read, "mistakes"), []);
    assert_eq!(list(&read, "screens").len(), 3);
    let pump =
        r#"{"id":"HPU/P1","label":"Main pump","actions":["start","stop","trip","reset","auto"]}"#;
    assert!(read.to_string().contains(pump), "{read}");

    let step = bench.step(300.0);
    assert_eq!(step.get("time"), Some(&Json::Number("300.0".to_string())));
    assert_eq!(list(&step, "alarms"), []);
    assert!(bench.act("trip HPU/P1"));
    let step = bench.step(1.0);
    assert!(step.to_string().contains("HPU/RUN1/fault raised"), "{step}");
    assert_eq!(list(&step, "alarms").len(), 1);
    let drawing = bench.draw("HPU");
    assert!(
        drawing.starts_with("<svg") && !drawing.contains("<style"),
        "{drawing}"
    );

    // a mistake leaves the plant as it runs, and so does another order of the lines or a comment
    let wrong = bench.read(&PLANT.replacen("800 l", "800l", 1));
    assert_eq!(wrong.get("good"), Some(&Json::Bool(false)));
    let first = &list(&wrong, "mistakes")[0];
    assert_eq!(first.get("line"), Some(&Json::Number("7".to_string())));
    assert_eq!(list(&wrong, "screens").len(), 3);
    bench.read(&format!("# note\n{PLANT}"));
    assert_eq!(list(&bench.step(0.0), "alarms").len(), 1);
    // another plant begins at rest
    bench.read(&PLANT.replacen("volume 800 l", "volume 900 l", 1));
    let step = bench.step(0.0);
    assert_eq!(step.get("time"), Some(&Json::Number("0.0".to_string())));

    for wrong in [
        "",
        "trip",
        "trip HPU/T1",
        "open HPU/P1",
        "jump HPU/P1",
        "trip HPU/P9",
    ] {
        assert!(!bench.act(wrong), "{wrong}");
    }
    bench.step(10.0);
    bench.restart();
    assert!(bench.step(0.0).to_string().contains(r#""time":0.0"#));
    assert!(Bench::style().contains(":host"));
}
