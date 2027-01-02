// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The model through its public API: builder and queries.

mod common;

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::diff::diff;
use stationowl_core::model::report::Report;
use stationowl_core::model::{Builder, Id, Kind, Medium, Priority, Tag};
use std::path::Path;

fn id(text: &str) -> Id {
    Id::parse(text).unwrap()
}

#[test]
fn the_hydraulic_unit_has_the_expected_counts() {
    let plant = common::hydraulic_unit();
    assert_eq!(plant.equipment.len(), 9);
    assert_eq!(plant.connections.len(), 11);
    assert_eq!(plant.tags.len(), 3);
    assert_eq!(plant.alarms.len(), 2);
    assert_eq!(plant.sources.len(), 3);
}

#[test]
fn queries_answer_in_declaration_order() {
    let plant = common::hydraulic_unit();
    let pumps: Vec<_> = plant.equipment_by_kind(Kind::Pump).collect();
    assert_eq!(pumps[0].id, id("HPU/P1"));
    assert_eq!(pumps[1].id, id("HPU/P2"));
    assert_eq!(plant.equipment_of(&id("HPU")).count(), 9);
    assert_eq!(plant.connections_of(&id("HPU/T1")).count(), 3);
    assert_eq!(plant.connections_of(&id("HPU/header")).count(), 7);
    let tags: Vec<_> = plant.tags.iter().map(|t| t.id().as_str()).collect();
    assert_eq!(tags, ["HPU/PT1", "HPU/LT1", "HPU/TT1"]);
    assert_eq!(plant.tags_of(&id("HPU/T1")).count(), 2);
    let tank = id("HPU/T1");
    let on_tank: Vec<_> = plant.alarms_of(&tank).map(|a| &a.id).collect();
    assert_eq!(on_tank, [&id("HPU/LT1/low")]);
    assert_eq!(plant.alarms_of(&id("HPU/PT1")).count(), 1);
}

#[test]
fn units_nest_and_pass_their_medium_on() {
    let plant = Builder::new("")
        .unit("GEN", "Generator", |g| {
            g.medium(Medium::Oil);
            g.unit("HPU", "Oil unit", |u| {
                u.equipment(Kind::Tank, "T1");
                u.equipment(Kind::Pump, "P1").from("T1");
                u.state("P1_RUN", "P1", &["stopped", "running", "fault"]);
                u.state_alarm("P1_RUN", "fault", Priority::Medium, "Pump fault");
            });
            g.equipment(Kind::Generic, "BRG").from("GEN/HPU/P1");
        })
        .build()
        .unwrap();
    assert_eq!(plant.units.len(), 2);
    assert_eq!(plant.equipment_of(&id("GEN")).count(), 1);
    assert_eq!(plant.connections[1].from, id("GEN/HPU/P1"));
    assert!((plant.connections.iter()).all(|c| c.medium == Some(Medium::Oil)));
    assert!(matches!(
        plant.tag(&id("GEN/HPU/P1_RUN")),
        Some(Tag::State(_))
    ));
    assert_eq!(plant.alarms[0].id, id("GEN/HPU/P1_RUN/fault"));
}

#[test]
fn a_plant_speaks_a_second_language() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/resolve/ok/texts.plant");
    let plant = compile(&Files::load(&path).unwrap()).plant.unwrap();
    let told = plant.in_language("tr");
    assert_eq!(
        (plant.label.as_str(), told.label.as_str()),
        ("Plant", "Tesis")
    );
    let units: Vec<_> = told.units.iter().map(|u| u.label.as_str()).collect();
    // no translation, and one with the number of the instance
    assert_eq!(units, ["Unit", "Evirici 1", "Evirici 2"]);
    // translated at P1, used in the template too
    assert!(told.equipment.iter().all(|e| e.label == "Ana pompa"));
    let (tag, alarm) = (&told.tags[0], &told.alarms[0]);
    assert_eq!(
        (tag.show(0.0), tag.show(1.0)),
        ("duruyor".into(), "running".into())
    );
    assert_eq!(alarm.text, "Evirici durdu");
    assert!(alarm.is_met(tag, 0.0) && !alarm.is_met(tag, 1.0));
    assert_eq!(plant.in_language("fr"), plant);
}

#[test]
fn the_builder_reports_every_mistake() {
    let errors = Builder::new("")
        .unit("U", "", |u| {
            u.equipment(Kind::Pump, "P1").from("T9");
            u.equipment(Kind::Pump, "P1");
            u.node("bad name");
        })
        .build()
        .unwrap_err();
    let errors = errors.join("\n");
    assert!(errors.contains("duplicate id U/P1"));
    assert!(errors.contains("unknown id U/T9"));
    assert!(errors.contains("'U/bad name' is not a valid id"));
}

#[test]
fn a_changed_command_is_told_with_what_it_means() {
    let text = "\
unit A
  tank T
  pump P from T
  measure level LT on T
  state RUN on P
  command modbus tcp \"d:502\"
    P start coil 0
  condition P start needs LT > 20 % \"Low\"
";
    let plant = |text: &str| compile(&Files::single("t.plant", text)).plant.unwrap();
    let changed = text
        .replace("start coil 0", "start coil 7\n    P stop coil 1")
        .replace("> 20 %", "> 5 %");
    let gone = text.lines().take(7).collect::<Vec<_>>().join("\n");
    let told = |new: &str| -> Vec<String> {
        let all = diff(&plant(text), &plant(new)).into_iter();
        all.map(|d| format!("{d} | {}", d.meaning.as_deref().unwrap_or_default()))
            .collect()
    };
    assert_eq!(
        told(&changed),
        [
            "+ command A/P stop | A/P stop is a new command",
            "~ command A/P start: place modbus tcp d:502/1 coil 0 = 1 -> \
             modbus tcp d:502/1 coil 7 = 1 | A/P start is written to another place",
            "~ condition A/P start needs A/LT >: limit 20 % -> 5 % | \
             a command is held back at another limit: A/P start needs A/LT >",
        ]
    );
    assert_eq!(
        told(&gone),
        ["- condition A/P start needs A/LT > | \
          this holds back no command any more: A/P start needs A/LT >"]
    );
}

#[test]
fn shifts_and_tariffs_are_told_in_a_language_too() {
    let text = "time utc +03:00
shift EARLY \"Early\" tr \"Sabah\" 06:00..14:00
tariff LOW \"Low\" tr \"Gece\" 22:00..06:00
unit A
";
    let plant = compile(&Files::single("t.plant", text)).plant.unwrap();
    let told = plant.in_language("tr");
    assert_eq!(
        (told.shifts[0].label.as_str(), told.shifts[0].name.as_str()),
        ("Sabah", "EARLY")
    );
    assert_eq!(told.tariffs[0].label, "Gece");
}

#[test]
fn a_report_holds_units_with_everything_in_them() {
    let text = "report ALL \"All\" tr \"Hepsi\" each month\nreport ONE each day of A\nunit A\n  tank T\nunit AB\n";
    let plant = compile(&Files::single("t.plant", text)).plant.unwrap();
    let [all, one] = &plant.reports[..] else {
        panic!("{:?}", plant.reports);
    };
    let held = |r: &Report| ["A", "A/T", "AB"].map(|id| r.holds(id));
    assert_eq!((held(all), held(one)), ([true; 3], [true, true, false]));
    assert_eq!(plant.in_language("tr").reports[0].label, "Hepsi");
}

#[test]
fn a_plan_tells_what_a_changed_service_means() {
    let text = "unit A
  motor M
  service OIL \"Change the oil\" tr \"Yağı değiştir\" on M every 6 months
";
    let plant = |text: &str| compile(&Files::single("t.plant", text)).plant.unwrap();
    let old = plant(text);
    assert_eq!(old.in_language("tr").services[0].text, "Yağı değiştir");
    let told = |new: &str| -> Vec<String> {
        let all = diff(&old, &plant(new)).into_iter();
        all.map(|d| format!("{d} | {}", d.meaning.as_deref().unwrap_or_default()))
            .collect()
    };
    assert_eq!(
        told(&text.replace("6 months", "1 year soon 20 %")),
        [
            "~ service A/M/OIL: due every 6 months -> every 1 year, soon 10 % -> 20 % | \
             A/M/OIL is due at another time"
        ]
    );
    let gone = told(&text.replace("  service OIL", "  # "));
    let first =
        "- service A/M/OIL | A/M/OIL is asked for no longer; what was written down for it stays";
    assert_eq!(gone[0], first);
}
