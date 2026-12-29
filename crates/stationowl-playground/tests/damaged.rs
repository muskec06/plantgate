// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Texts that somebody has damaged: words and lines of the examples are deleted, doubled,
//! exchanged and cut. Whatever is still a plant is laid out, drawn, run and acted on; whatever is
//! not gets a diagnostic. Nothing may panic. `DAMAGED=20000 cargo test …` tries more.

use stationowl_mcp::Json;
use stationowl_playground::Bench;

const PLANTS: [&str; 3] = [
    include_str!("../../../examples/hydraulic-unit/plant.plant"),
    include_str!("../../../examples/pump-station/plant.plant"),
    include_str!("../../../docs/CARD.md"),
];
/// What is put in place of a word.
const WORDS: [&str; 24] = [
    "0",
    "-1",
    "1e9",
    "1e308",
    "0..0",
    "5..1",
    "65535",
    "4294967296",
    "x",
    "A1..A9",
    "A9..A1",
    ",",
    "\"",
    "\"\"",
    "ş",
    "to",
    "from",
    "on",
    "%",
    "bar",
    "unit",
    "HPU/P1",
    "..",
    "#",
];

/// The same numbers in every run (xorshift).
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }
}

fn damage(text: &str, dice: &mut Dice) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    for _ in 0..=dice.below(3) {
        let (at, other) = (dice.below(lines.len()), dice.below(lines.len()));
        match dice.below(7) {
            0 => drop(lines.remove(at)),
            1 => lines.insert(other, lines[at].clone()),
            2 => lines.swap(at, other),
            3 => lines[at].insert_str(0, "  "),
            4 => {
                let end = dice.below(lines[at].chars().count());
                lines[at] = lines[at].chars().take(end).collect();
            }
            _ => {
                let mut words: Vec<&str> = lines[at].split(' ').collect();
                let word = dice.below(words.len());
                words[word] = WORDS[dice.below(WORDS.len())];
                lines[at] = words.join(" ");
            }
        }
        if lines.is_empty() {
            break;
        }
    }
    lines.join("\n")
}

#[test]
fn a_damaged_text_is_told_or_runs() {
    let count = std::env::var("DAMAGED").ok().and_then(|n| n.parse().ok());
    let count: usize = count.unwrap_or(300);
    // other texts for another number
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15 ^ count as u64);
    let (mut good, mut bad) = (0, 0);
    let card = PLANTS[2].split("```plant\n").nth(1).unwrap();
    let card = card.split("```").next().unwrap();
    for i in 0..count {
        let text = damage([PLANTS[0], PLANTS[1], card][i % 3], &mut dice);
        let run = std::panic::catch_unwind(|| {
            let mut bench = Bench::default();
            let read = bench.read(&text);
            let list = |key: &str| read.get(key).unwrap().as_list().to_vec();
            if read.get("good") != Some(&Json::Bool(true)) {
                assert!(!list("mistakes").is_empty(), "refused without a word");
                return false;
            }
            bench.step(20.0);
            for equipment in list("equipment") {
                let id = equipment.get("id").unwrap().as_text().unwrap();
                for action in equipment.get("actions").unwrap().as_list() {
                    assert!(bench.act(&format!("{} {id}", action.as_text().unwrap())));
                }
            }
            bench.step(20.0);
            for screen in list("screens") {
                let drawing = bench.draw(screen.get("id").unwrap().as_text().unwrap());
                assert!(
                    !drawing.contains("NaN") && !drawing.contains("inf"),
                    "{drawing}"
                );
            }
            true
        });
        match run {
            Ok(true) => good += 1,
            Ok(false) => bad += 1,
            Err(_) => panic!("text {i}:\n{text}"),
        }
    }
    assert!(good > 20 && bad > 20, "{good} good, {bad} bad");
}
