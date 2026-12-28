// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The model through its public API: builder and queries.

mod common;

use plantgate_core::lang::{Files, compile};
use plantgate_core::model::{Builder, Id, Kind, Medium, Priority, Tag};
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
