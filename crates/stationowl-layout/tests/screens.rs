// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Which screens a plant has and what is on them.

mod common;

use common::{EXAMPLES, example, golden, plant};
use stationowl_core::model::Tag;
use stationowl_layout::{Content, End, Part, screens};
use std::collections::HashSet;

#[test]
fn the_examples_have_the_expected_screens() {
    for name in EXAMPLES {
        let plant = example(name);
        let all = screens(&plant);
        // the 35 screens of the inverters are alike
        let shown = all
            .iter()
            .filter(|s| !s.id.starts_with("PV/INV") || s.id == "PV/INV01");
        let text: Vec<String> = shown.map(|s| s.outline()).collect();
        golden(&format!("screens/{name}.txt"), &text.join("\n"));
    }
}

fn collect(content: &Content, seen: &mut HashSet<String>) {
    let tags = |tags: &[&Tag], seen: &mut HashSet<String>| {
        seen.extend(tags.iter().map(|t| t.id().to_string()));
    };
    tags(&content.values, seen);
    for part in &content.parts {
        match part {
            Part::Equipment(e, t) => {
                seen.insert(e.id.to_string());
                tags(t, seen);
            }
            Part::Node(n, t) => {
                seen.insert(n.id.to_string());
                tags(t, seen);
            }
            Part::Frame(_, inner) => collect(inner, seen),
            Part::Tile(..) | Part::Table(..) => {}
        }
    }
}

#[test]
fn nothing_is_missing_and_every_link_ends_somewhere() {
    for name in EXAMPLES {
        let plant = example(name);
        let mut seen = HashSet::new();
        let all = screens(&plant);
        for screen in &all {
            collect(&screen.content, &mut seen);
            for link in &screen.content.links {
                for end in [&link.from, &link.to] {
                    if let End::Outside(id) = end {
                        assert!(!id.as_str().starts_with(&format!("{}/", screen.id)));
                    }
                }
            }
        }
        let equipment = plant.equipment.iter().map(|e| &e.id);
        let ids = equipment.chain(plant.nodes.iter().map(|n| &n.id));
        for id in ids.chain(plant.tags.iter().map(|t| t.id())) {
            assert!(seen.contains(id.as_str()), "{name}: {id} is on no screen");
        }
        // twice would mean a second place for the same thing
        let ids: HashSet<&String> = all.iter().map(|s| &s.id).collect();
        assert_eq!(ids.len(), all.len());
    }
}

#[test]
fn a_large_unit_shows_tiles_and_a_small_one_everything() {
    let units = |count: usize| {
        let mut text = "unit A medium oil\n  node n\n".to_string();
        for i in 1..=count {
            text += &format!("  unit B{i}\n    pump P from A/n\n    valve V from P\n");
        }
        plant(&text)
    };
    let small = units(3);
    let all = screens(&small);
    assert_eq!(all.len(), 1);
    assert!(matches!(all[0].content.parts[3], Part::Frame(..)));
    let large = units(13);
    let all = screens(&large);
    assert_eq!(all.len(), 14);
    assert!(matches!(all[0].content.parts[3], Part::Tile(..)));
}
