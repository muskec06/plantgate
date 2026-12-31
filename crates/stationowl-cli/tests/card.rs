// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The language card holds every word of the language, and what it shows is right.

use stationowl_core::model::{
    Kind, Medium, Order, Place, Priority, Quantity, ScreenHint, Tag, ValueType, WordOrder,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

const CARD: &str = include_str!("../../../docs/CARD.md");
/// Whoever adds a word to one of these has to put it on the card.
const READERS: [&str; 3] = [
    include_str!("../../stationowl-core/src/lang/parser.rs"),
    include_str!("../../stationowl-core/src/lang/requirement.rs"),
    include_str!("../../stationowl-core/src/lang/scenario.rs"),
];
const PROPERTIES: [&str; 6] = [
    include_str!("../../stationowl-sim/src/control.rs"),
    include_str!("../../stationowl-sim/src/power.rs"),
    include_str!("../../stationowl-sim/src/heat.rs"),
    include_str!("../../stationowl-sim/src/machine.rs"),
    include_str!("../../stationowl-sim/src/network.rs"),
    include_str!("../../stationowl-sim/src/params.rs"),
];

/// The words that stand in quotes behind one of these beginnings.
fn quoted_after<'a>(source: &'a str, beginnings: &[&str]) -> Vec<&'a str> {
    let code = source.split("#[cfg(test)]").next().unwrap();
    let words = beginnings.iter().flat_map(|beginning| {
        let rest = code.split(beginning).skip(1);
        rest.filter_map(|rest| rest.split('"').next())
    });
    words
        .filter(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase()))
        .collect()
}

/// The words before `=>` in the readers: `"unit" => …`, `"expect" | "reach" => …`.
fn matched(source: &str) -> Vec<&str> {
    let code = source.split("#[cfg(test)]").next().unwrap();
    let arms = code
        .lines()
        .filter_map(|l| Some(l.split_once(" =>")?.0.trim()));
    let words = arms.flat_map(|arm| arm.split(" | "));
    words
        .filter_map(|w| w.strip_prefix('"')?.strip_suffix('"'))
        .collect()
}

#[test]
fn no_word_of_the_language_is_missing() {
    let mut words: BTreeSet<String> = BTreeSet::new();
    for source in READERS {
        let found = quoted_after(source, &["keyword(\"", "word == \""]);
        words.extend(found.into_iter().chain(matched(source)).map(str::to_string));
    }
    assert!(
        words.len() > 35,
        "the readers are written in another way: {words:?}"
    );
    let before = words.len();
    for source in PROPERTIES {
        let asks = ["get(\"", "number(e, \"", "word(e, \"", "raw(e, \"", "== \""];
        words.extend(quoted_after(source, &asks).into_iter().map(str::to_string));
    }
    assert!(
        words.len() > before + 5,
        "the simulator asks in another way"
    );
    words.extend(Kind::ALL.iter().map(ToString::to_string));
    words.extend(Medium::ALL.iter().map(ToString::to_string));
    words.extend(Order::ALL.iter().map(ToString::to_string));
    words.extend(Place::ALL.iter().map(ToString::to_string));
    words.extend(Priority::ALL.iter().map(ToString::to_string));
    words.extend(Quantity::ALL.iter().map(ToString::to_string));
    words.extend(ScreenHint::ALL.iter().map(ToString::to_string));
    words.extend(ValueType::ALL.iter().map(ToString::to_string));
    words.extend(WordOrder::ALL.iter().map(ToString::to_string));
    let there: BTreeSet<&str> = CARD
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .collect();
    let missing: Vec<_> = words
        .iter()
        .filter(|w| !there.contains(w.as_str()))
        .collect();
    assert!(missing.is_empty(), "not on docs/CARD.md: {missing:?}");
    assert!(CARD.lines().count() <= 150);
}

#[test]
fn its_plant_is_a_good_one() {
    let folder = std::env::temp_dir().join(format!("stationowl-card{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let blocks: Vec<&str> = CARD.split("```").skip(1).step_by(2).collect();
    for block in &blocks {
        let (kind, text) = block.split_once('\n').unwrap();
        let name = match kind {
            "plant" => "card.plant",
            "requirement" => "card.req",
            "scenario" => "card.scenario",
            other => panic!("'{other}'"),
        };
        fs::write(folder.join(name), text).unwrap();
    }
    assert_eq!(blocks.len(), 3);
    let run = |args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_stationowl"));
        let out = command.args(args).current_dir(&folder).output().unwrap();
        let text = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
        assert!(out.status.success(), "{args:?}: {text}");
        text
    };
    let told = run(&["check", "."]);
    assert!(
        told.ends_with(" 0 warnings\n") && told.lines().count() == 1,
        "{told}"
    );
    assert_eq!(run(&["review", "."]), "review: 0 findings\n");
    run(&["verify", "."]);
    run(&["sim", ".", "--scenario", "card.scenario"]);
    let text = fs::read_to_string(folder.join("card.plant")).unwrap();
    let plant =
        stationowl_core::lang::compile(&stationowl_core::lang::Files::single("card", &text));
    let tags = plant.plant.unwrap().tags;
    assert!(tags.iter().any(|t| matches!(t, Tag::State(_))));
    fs::remove_dir_all(Path::new(&folder)).unwrap();
}
