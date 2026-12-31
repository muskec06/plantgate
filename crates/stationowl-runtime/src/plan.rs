// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Which blocks to ask a device for.

use stationowl_core::model::{Plant, Register, Source, Tag};
use stationowl_modbus::{Area, Request, decode, registers};

/// Unused registers or bits that are read along to save a request.
const GAP: u32 = 8;

/// A value inside a block.
#[derive(Clone, Debug)]
pub struct Item {
    /// Position in `Plant::tags`.
    pub place: usize,
    first: u32,
    words: u32,
    /// How many names a state has; its raw value must be one of them.
    names: Option<usize>,
    source: Source,
    register: Register,
}

#[derive(Clone, Debug)]
pub struct Block {
    pub station: u8,
    pub area: Area,
    /// By address.
    pub items: Vec<Item>,
}

impl Item {
    fn end(&self) -> u32 {
        self.first + self.words
    }

    /// The raw value of the tag from the registers of the block, if it makes sense.
    fn value(&self, first: u32, words: &[u16]) -> Option<f64> {
        let at = (self.first - first) as usize;
        let own = words.get(at..at + self.words as usize)?;
        let (source, register) = (&self.source, &self.register);
        let raw = match register.address.bit {
            Some(bit) => f64::from(own[0] >> bit & 1),
            None => decode(own, register.value_type, register.order, 1.0, 0.0)?,
        };
        let value = source.value(raw)?;
        let known = self
            .names
            .is_none_or(|n| value >= 0.0 && value < n as f64 && value.fract() == 0.0);
        known.then_some(value)
    }
}

impl Block {
    fn first(&self) -> u32 {
        self.items.first().map_or(0, |i| i.first)
    }

    fn end(&self) -> u32 {
        self.items.iter().map(Item::end).max().unwrap_or(0)
    }

    pub fn request(&self) -> Request {
        Request {
            area: self.area,
            // the language allows addresses up to 65535 only
            start: self.first() as u16,
            count: (self.end() - self.first()) as u16,
        }
    }

    pub fn values(&self, words: &[u16]) -> impl Iterator<Item = (usize, Option<f64>)> {
        let first = self.first();
        self.items
            .iter()
            .map(move |i| (i.place, i.value(first, words)))
    }

    /// Two blocks instead of a refused one, divided at the widest gap, else in the middle.
    /// `None` when all items are at one address.
    pub fn divide(&self) -> Option<(Block, Block)> {
        let middle = self.items.len() as i64;
        let mut end = 0;
        let mut best = None;
        for (i, item) in self.items.iter().enumerate() {
            if i > 0 && item.first >= end {
                let key = (item.first - end, -(2 * i as i64 - middle).abs());
                if best.is_none_or(|(k, _)| key > k) {
                    best = Some((key, i));
                }
            }
            end = end.max(item.end());
        }
        let (_, at) = best?;
        let part = |items: &[Item]| Block {
            items: items.to_vec(),
            ..*self
        };
        Some((part(&self.items[..at]), part(&self.items[at..])))
    }
}

/// The blocks of one device address.
pub fn blocks(plant: &Plant, device: &str) -> Vec<Block> {
    let places: std::collections::HashMap<_, _> = plant
        .tags
        .iter()
        .enumerate()
        .map(|(i, t)| (t.id(), (i, t)))
        .collect();
    let mut items: Vec<(u8, Area, Item)> = Vec::new();
    for source in plant.sources.iter().filter(|s| s.device == device) {
        // what comes over MQTT is not asked for
        let Some(register) = source.register() else {
            continue;
        };
        // the language lets nothing else through
        let (Some(area), Ok(station), Some((place, tag))) = (
            Area::from_word(&register.address.area),
            u8::try_from(register.station),
            places.get(&source.tag),
        ) else {
            continue;
        };
        let item = Item {
            place: *place,
            first: register.address.number,
            words: u32::from(registers(register.value_type)),
            names: match tag {
                Tag::State(s) => Some(s.values.len()),
                Tag::Measure(_) => None,
            },
            source: source.clone(),
            register: register.clone(),
        };
        items.push((station, area, item));
    }
    items.sort_by_key(|(station, area, item)| (*station, *area, item.first));
    let mut out: Vec<Block> = Vec::new();
    for (station, area, item) in items {
        if let Some(block) = out.last_mut()
            && (block.station, block.area) == (station, area)
            && item.first <= block.end() + GAP
            && item.end() - block.first() <= u32::from(area.max_count())
        {
            block.items.push(item);
            continue;
        }
        out.push(Block {
            station,
            area,
            items: vec![item],
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use stationowl_core::lang::{Files, compile};

    fn plan(rows: &str) -> Vec<Block> {
        let text = format!(
            "unit A\n  measure power P1..P9\n  state S1..S3\n  source modbus tcp \"d\"\n{rows}"
        );
        blocks(
            &compile(&Files::single("t.plant", &text)).plant.unwrap(),
            "d",
        )
    }

    fn shape(blocks: &[Block]) -> Vec<(u16, u16)> {
        blocks
            .iter()
            .map(|b| (b.request().start, b.request().count))
            .collect()
    }

    #[test]
    fn neighbours_are_read_together() {
        let all = plan(
            "    P1..P4 input 0 u16\n    P5 input 12 u32\n    P6 input 23 u16\n    P7 holding 0 u16\n",
        );
        assert_eq!(shape(&all), [(0, 1), (0, 14), (23, 1)]);
        // 125 registers are the most one request may have
        let long: String = (0..9)
            .map(|i| format!("    P{} input {} f32\n", i + 1, i * 9))
            .collect();
        assert_eq!(shape(&plan(&long)), [(0, 74)]);
        let wide = "    P1..P9 input 0 u16\n    S1 discrete 3\n    S2 discrete 5\n";
        assert_eq!(shape(&plan(wide)), [(3, 3), (0, 9)]);
    }

    #[test]
    fn a_refused_block_is_divided_at_its_widest_gap() {
        let all = plan(
            "    P1..P3 input 0 u16\n    P4 input 6 u16\n    S1 input 7 bit 1\n    S2 input 7 bit 2\n",
        );
        let (a, b) = all[0].divide().unwrap();
        assert_eq!(shape(&[a.clone(), b.clone()]), [(0, 3), (6, 2)]);
        let (c, d) = a.divide().unwrap();
        assert_eq!(c.items.len() + d.items.len(), 3);
        let (_, bits) = b.divide().unwrap();
        assert!(bits.divide().is_none());
    }

    #[test]
    fn a_number_that_means_no_value_is_none() {
        // the row, the registers without a value, and others that are one
        let cases: [(&str, &[u16], &[u16], f64); 9] = [
            (
                "i16 scale 0.5 offset 2 absent 0x8000",
                &[0x8000],
                &[0x8001],
                -16381.5,
            ),
            ("i16 absent -32768, 0x7FFF", &[0x7FFF], &[0x7FFE], 32766.0),
            ("u16 absent 65535", &[0xFFFF], &[0x7FFF], 32767.0),
            (
                "i32 absent 0x80000000",
                &[0x8000, 0],
                &[0x8000, 1],
                -2_147_483_647.0,
            ),
            (
                "u32 order cdab absent 0xFFFF0000",
                &[0, 0xFFFF],
                &[0xFFFF, 0],
                65535.0,
            ),
            ("f32 absent -9999.9", &[0xC61C, 0x3F9A], &[0x3F80, 0], 1.0),
            (
                "f32 absent 0x7F7FFFFF",
                &[0x7F7F, 0xFFFF],
                &[0x3F80, 0],
                1.0,
            ),
            (
                "i64 absent 0x8000000000000000",
                &[0x8000, 0, 0, 0],
                &[0, 0, 0, 1],
                1.0,
            ),
            (
                "u64 absent 0xFFFFFFFFFFFFFFFF",
                &[0xFFFF; 4],
                &[0, 0, 0, 2],
                2.0,
            ),
        ];
        for (row, without, with, value) in cases {
            let all = plan(&format!("    P1 input 0 {row}\n"));
            let read = |words: &[u16]| all[0].values(words).next().unwrap().1;
            assert_eq!(read(without), None, "{row}");
            assert_eq!(read(with), Some(value), "{row}");
        }
        // a state may have such a number too
        let all = plan("    S1 input 0 u16 absent 1\n");
        let read = |word: u16| all[0].values(&[word]).next().unwrap().1;
        assert_eq!((read(0), read(1)), (Some(0.0), None));
    }

    #[test]
    fn nonsense_is_no_value() {
        let all = plan(
            "    P1 input 0 f32\n    S1 input 2 u16\n    S2 input 3 bit 7\n    P2 input 4 i16 scale 0.1\n",
        );
        let read = |words: &[u16]| all[0].values(words).map(|v| v.1).collect::<Vec<_>>();
        let nan = (f32::NAN.to_bits() >> 16) as u16;
        assert_eq!(
            read(&[nan, 0, 7, 0x80, 0xFFFF]),
            [None, None, Some(1.0), Some(-0.1)]
        );
        assert_eq!(
            read(&[0, 0, 1, 0x7F, 0]),
            [Some(0.0), Some(1.0), Some(0.0), Some(0.0)]
        );
        // too few registers
        assert_eq!(read(&[0]), [None; 4]);
    }
}
