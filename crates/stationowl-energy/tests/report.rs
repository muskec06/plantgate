// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What hangs on what, and amounts by hour, day, shift and tariff.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Plant, Tag};
use stationowl_energy::report::{By, Query, Report, Window, day_text, report};
use stationowl_energy::tree::{Line, Tree, tree};
use stationowl_energy::{Amount, Gap, Millis, SLOT, sources};
use stationowl_sim::Simulation;
use std::collections::BTreeMap;
use std::path::Path;

const HOUR: Millis = 3_600_000;
const DAY: Millis = 24 * HOUR;
/// 2027-01-04, a Monday, 00:00 in UTC.
const MONDAY: Millis = 1_799_020_800_000;

fn plant(text: &str) -> Plant {
    let outcome = compile(&Files::single("t.plant", text));
    (outcome.plant).unwrap_or_else(|| panic!("{:?}", outcome.diagnostics))
}

fn outline(tree: &Tree) -> Vec<String> {
    let name = |(depth, line): (usize, Line)| {
        format!("{}{}", "  ".repeat(depth), Report::name(tree, line))
    };
    tree.lines().into_iter().map(name).collect()
}

/// Two incomers with a coupler, as in most switchboards; one feeder has no meter.
const BOARD: &str = "unit A medium power
  node B1
  node B2
  generic T1 to I1
  generic T2 to I2
  meter I1 to B1
  meter I2 to B2
  breaker C from B1 to B2
  meter F1 from B1 to L1
  meter F2 from B2
  breaker F3 from B2 to L3
  motor L1
  motor L3
  measure power PI1, PI2, PC, PF1, PF2 on I1, I2, C, F1, F2 range -100..100 kW
";

#[test]
fn an_incomer_stands_before_its_feeders() {
    let all = tree(&plant(BOARD));
    let wanted = [
        "A/I1",
        "  A/C",
        "  A/F1",
        "  after A/I1",
        "A/I2",
        "  A/F2",
        "  after A/I2 A/C",
    ];
    assert_eq!(outline(&all), wanted);
    // one more way in that nobody measures: then a difference tells nothing
    let open = format!("{BOARD}  generic G to B2\n");
    assert_eq!(outline(&tree(&plant(&open))), wanted[..6]);
    // without a meter in the coupler both busbars are one
    let one = BOARD.replace(", PC", "").replace(", C,", ",");
    let wanted = ["A/I1", "A/I2", "  A/F1", "  A/F2", "  after A/I1 A/I2"];
    assert_eq!(outline(&tree(&plant(&one))), wanted);
}

#[test]
fn a_ring_and_things_without_a_cable_have_their_place() {
    let all = tree(&plant(
        "unit A medium power
  meter M1 to N1
  node N1
  meter M2 from N1 to N2
  node N2
  connect N2 to M1
  motor P
  measure power W1, W2, W3 on M1, M2, P
  measure energy E, E2, EG on M1, M1, M1
  measure energy EX on N2 given
  measure reactive-energy RO on M2
",
    ));
    let wanted = [
        "A/P",
        "A/N2",
        "A/M2",
        "  A/M1",
        "    after A/M1",
        "  after A/M2",
    ];
    assert_eq!(outline(&all), wanted);
    // the first of two counters
    let meter = all.points.iter().find(|p| p.id.as_str() == "A/M1").unwrap();
    assert_eq!(meter.taken.as_ref().unwrap().as_str(), "A/E");
    assert!(all.points.iter().all(|p| p.id.as_str() != "A/N1"));
}

type Slots = BTreeMap<String, Vec<(Millis, Amount)>>;

fn amount(forward: f64) -> Amount {
    Amount {
        forward,
        seen: SLOT,
        ..Amount::default()
    }
}

/// One kWh in each quarter.
fn even(tag: &str, from: Millis, to: Millis) -> Slots {
    let slots = (from..to).step_by(SLOT as usize);
    BTreeMap::from([(tag.to_string(), slots.map(|t| (t, amount(1.0))).collect())])
}

const METER: &str = "  unit A medium power
  meter M to N
  node N
  measure energy E on M
";

fn ask(plant: &Plant, slots: &Slots, from: Millis, to: Millis, by: &str) -> Report {
    let query = Query {
        from,
        to,
        until: to,
        by: By::parse(by).unwrap(),
    };
    report(plant, &tree(plant), slots, &query)
}

fn kwh(report: &Report) -> Vec<String> {
    let groups = report.groups.iter().zip(&report.sums);
    let one = |(g, sums): (_, &Vec<_>)| {
        let g: &stationowl_energy::report::Group = g;
        let sum: &stationowl_energy::report::Sum = &sums[0];
        format!("{} {} {}", g.time, g.period, sum.taken)
            .trim()
            .to_string()
    };
    groups.map(one).collect()
}

#[test]
fn time_is_divided_where_the_plant_stands() {
    let text = format!(
        "time utc +03:00
shift EARLY 06:00..14:00 mon..fri
shift NIGHT 22:00..06:00 mon..fri
tariff LOW 22:00..06:00
tariff HIGH 06:00..22:00
{}",
        METER.trim_start()
    );
    let plant = plant(&text);
    // from Monday 00:00 there until Wednesday 00:00
    let begin = MONDAY - 3 * HOUR;
    let slots = even("A/E", begin, begin + 2 * DAY);
    let ask = |by| kwh(&ask(&plant, &slots, begin, begin + 2 * DAY, by));
    assert_eq!(ask(""), ["192"]);
    assert_eq!(ask("day"), ["2027-01-04  96", "2027-01-05  96"]);
    assert_eq!(ask("month"), ["2027-01  192"]);
    assert_eq!(ask("tariff"), ["LOW 64", "HIGH 128"]);
    // no night began on Sunday, and nobody works from two to ten in the evening
    assert_eq!(ask("shift"), ["EARLY 64", "NIGHT 40", "88"]);
    let each = [
        "2027-01-04 EARLY 32",
        "2027-01-04 NIGHT 32",
        "2027-01-04  56",
        "2027-01-05 EARLY 32",
        "2027-01-05 NIGHT 8",
        "2027-01-05  32",
    ];
    assert_eq!(ask("day,shift"), each);
    assert_eq!(ask("hour").len(), 48);
    assert_eq!(ask("hour")[6], "2027-01-04T06:00  4");
    for wrong in ["week", "day,hour", "shift,tariff", "day day"] {
        assert_eq!(By::parse(wrong), None, "{wrong}");
    }
}

#[test]
fn the_days_when_the_clock_is_changed_are_told_apart_by_the_hour() {
    let plant = plant(&format!(
        "time utc +01:00 summer eu\n{}",
        METER.trim_start()
    ));
    let clock = plant.clock.unwrap();
    for (year, month, day, hours) in [(2027, 3, 28, 23), (2027, 10, 31, 25)] {
        let day = stationowl_core::model::calendar::day_number(year, month, day);
        let (from, to) = (clock.start(day), clock.start(day + 1));
        let slots = even("A/E", from, to);
        assert_eq!(kwh(&ask(&plant, &slots, from, to, "day")).len(), 1);
        let all = ask(&plant, &slots, from, to, "hour");
        assert_eq!(all.groups.len(), hours);
        let mut names: Vec<_> = all.groups.iter().map(|g| &g.time).collect();
        names.dedup();
        assert_eq!(names.len(), hours);
        assert!(all.sums.iter().all(|s| s[0].taken == 4.0));
    }
}

#[test]
fn a_gap_counts_where_it_lies_as_a_whole() {
    let plant = plant(METER.trim_start());
    let mut slots = even("A/E", MONDAY, MONDAY + 2 * DAY);
    let all = slots.get_mut("A/E").unwrap();
    // from Monday 23:00 to Tuesday 01:20 nobody looked
    all.retain(|(t, _)| !(MONDAY + 23 * HOUR..MONDAY + 25 * HOUR).contains(t));
    let at = all
        .iter_mut()
        .find(|(t, _)| *t == MONDAY + 25 * HOUR)
        .unwrap();
    at.1.gap = Some(Gap {
        since: MONDAY + 23 * HOUR,
        forward: 8.0,
    });
    let ask = |by| ask(&plant, &slots, MONDAY, MONDAY + 2 * DAY, by);
    let sum = ask("").sums[0][0];
    assert_eq!((sum.taken, sum.unsure), (192.0, 0.0));
    assert!((sum.known - 46.0 / 48.0).abs() < 1e-9);
    let days = ask("day").sums;
    assert_eq!((days[0][0].taken, days[0][0].unsure), (92.0, 0.0));
    assert_eq!((days[1][0].taken, days[1][0].unsure), (92.0, 8.0));
    // what has not come yet is not missing
    let query = Query {
        from: MONDAY - DAY,
        to: MONDAY + 30 * DAY,
        until: MONDAY + 10 * HOUR,
        by: By::default(),
    };
    let now = report(
        &plant,
        &tree(&plant),
        &even("A/E", MONDAY, MONDAY + 10 * HOUR),
        &query,
    );
    assert_eq!((now.from, now.to), (MONDAY, MONDAY + 10 * HOUR));
    assert_eq!(now.sums[0][0].known, 1.0);
    assert!(
        report(&plant, &tree(&plant), &Slots::new(), &query)
            .groups
            .is_empty()
    );
}

/// The example, simulated for an hour: what goes in comes out, but for what is not measured.
#[test]
fn the_feeders_and_the_rest_add_up_to_the_intake() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/factory-supply");
    let files = Files::load(&folder).unwrap();
    let plant = compile(&files).plant.unwrap();
    let mut simulation = Simulation::new(&plant);
    let mut meters: Vec<_> = (sources(&plant).into_iter())
        .map(|s| {
            let place = plant.tags.iter().position(|t| *t.id() == s.tag).unwrap();
            (place, s.factor, s.meter(HOUR), s.tag.to_string())
        })
        .collect();
    simulation.run(60.0);
    let end = MONDAY + HOUR;
    for time in (MONDAY..=end).step_by(20_000) {
        for (place, factor, meter, _) in &mut meters {
            let Tag::Measure(m) = &plant.tags[*place] else {
                panic!("a state is no energy");
            };
            let value = simulation.value(&m.id).unwrap();
            meter.read(time, Some(value * *factor));
        }
        simulation.run(20.0);
    }
    let slots: Slots = (meters.into_iter())
        .map(|(_, _, mut meter, tag)| (tag, meter.take(end)))
        .collect();
    let tree = tree(&plant);
    let report = ask(&plant, &slots, MONDAY, end, "");
    let lines = report.lines.iter().zip(&report.sums[0]);
    let all: BTreeMap<String, f64> = lines
        .map(|((_, line), s)| (Report::name(&tree, *line), s.taken - s.given))
        .collect();
    let intake = all["MV/E0/M"];
    assert!(intake > 100.0, "{all:?}");
    // down to the last meter on every way, and all that is missing between
    let ends =
        (tree.points.iter()).filter(|p| p.below.is_none_or(|zone| tree.zones[zone].out.is_empty()));
    let ends: f64 = ends.map(|p| all[p.id.as_str()]).sum();
    let rest: f64 = all
        .iter()
        .filter(|(name, _)| name.starts_with("after"))
        .map(|(_, v)| v)
        .sum();
    assert!(
        (ends + rest - intake).abs() < 1e-6 * intake,
        "{ends} + {rest} != {intake}"
    );
    for (name, value) in &all {
        // a scan of 20 s, and 0.1 kW of a feeder
        assert!(
            !name.starts_with("after") || *value > -0.01 * intake,
            "{name} {value}"
        );
    }
    let text = report.table(&plant, &tree).to_text(usize::MAX);
    assert!(text.contains("    (not measured)"), "{text}");
}

#[test]
fn a_span_of_the_calendar_knows_its_neighbours() {
    // 2028-02-29, a Tuesday
    let day = stationowl_core::model::calendar::day_number(2028, 2, 29);
    for (span, wanted) in [
        ("day", ["2028-02-28", "2028-02-29", "2028-03-01"]),
        ("week", ["2028-02-21", "2028-02-28", "2028-03-06"]),
        ("month", ["2028-01-01", "2028-02-01", "2028-03-01"]),
        ("year", ["2027-01-01", "2028-01-01", "2029-01-01"]),
    ] {
        let w = Window::parse(span, day).unwrap();
        assert_eq!([w.before, w.from, w.after].map(day_text), wanted, "{span}");
    }
    let new_year = stationowl_core::model::calendar::day_number(2027, 1, 1);
    let january = Window::parse("month", new_year).unwrap();
    assert_eq!(day_text(january.before), "2026-12-01");
    assert!(Window::parse("decade", day).is_none());
}

#[test]
fn a_rest_is_as_good_as_its_worst_meter() {
    let text = "unit A medium power
  meter M to N
  meter F from N
  node N
  measure power PM, PF on M, F range -100..100 kW
";
    let plant = plant(text);
    // the last quarter is five minutes old, and the feeder was seen for half of the time; it gave
    // 1 kWh back besides
    let now = MONDAY + SLOT + SLOT / 3;
    let part = |forward: f64, back: f64, seen: Millis| Amount {
        forward,
        back,
        seen,
        ..Amount::default()
    };
    let slots = BTreeMap::from([
        (
            "A/PM".to_string(),
            vec![
                (MONDAY, part(6.0, 0.0, SLOT)),
                (MONDAY + SLOT, part(2.0, 0.0, SLOT / 3)),
            ],
        ),
        (
            "A/PF".to_string(),
            vec![(MONDAY, part(4.0, 1.0, SLOT * 2 / 3))],
        ),
    ]);
    let all = ask(&plant, &slots, MONDAY, now, "");
    let sums = &all.sums[0];
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a}, not {b}: {sums:?}");
    near(sums[0].known, 1.0);
    near(sums[1].known, 0.5);
    near(sums[1].given, 1.0);
    // 8 in, 4 out and 1 back
    near(sums[2].taken, 5.0);
    near(sums[2].known, 0.5);
    // alone it stands at the edge
    let depths = |report: Report| report.lines.iter().map(|l| l.0).collect::<Vec<_>>();
    let only = all.clone().only(&tree(&plant), &["A/F"]);
    assert_eq!((depths(all), depths(only)), (vec![0, 1, 1], vec![0]));
}
