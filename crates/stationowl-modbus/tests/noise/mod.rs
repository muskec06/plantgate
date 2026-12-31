// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Bytes that nobody wrote by hand, for the tests of this crate and of the simulator. Every case has
//! a seed of its own; a failure prints it, and `NOISE_SEED` with that number tries it first.
//! `NOISE_TIMES` tries that many times as many cases.

use std::panic::{RefUnwindSafe, catch_unwind};

/// Numbers after SplitMix64, from any seed.
pub struct Noise(pub u64);

impl Noise {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// From 0 up to, not including, `end`.
    pub fn below(&mut self, end: usize) -> usize {
        (self.next() % end as u64) as usize
    }

    pub fn byte(&mut self) -> u8 {
        self.next() as u8
    }

    pub fn word(&mut self) -> u16 {
        // the ends are where mistakes live
        match self.below(4) {
            0 => self.below(4) as u16,
            1 => u16::MAX - self.below(4) as u16,
            _ => self.next() as u16,
        }
    }

    pub fn bytes(&mut self, end: usize) -> Vec<u8> {
        (0..self.below(end)).map(|_| self.byte()).collect()
    }

    /// Changes one thing: a byte becomes another one, or the number next to it, or loses or gains a
    /// bit; the end is cut off; something is put in or added.
    pub fn spoil(&mut self, bytes: &mut Vec<u8>) {
        let at = self.below(bytes.len().max(1));
        match (self.below(7), bytes.get_mut(at)) {
            (0, Some(byte)) => *byte = self.byte(),
            (1, Some(byte)) => *byte = byte.wrapping_add(1),
            (2, Some(byte)) => *byte = byte.wrapping_sub(1),
            (3, Some(byte)) => *byte ^= 1 << self.below(8),
            (4, _) => bytes.truncate(at),
            (5, _) => bytes.insert(at, self.byte()),
            _ => bytes.extend(self.bytes(9)),
        }
    }
}

fn setting(name: &str) -> Option<u64> {
    let text = std::env::var(name).ok()?;
    Some(text.parse().expect("a number"))
}

/// Tries `count` cases and says with which seed they began.
pub fn each(
    what: &str,
    count: u64,
    make: impl Fn(&mut Noise) -> Vec<u8>,
    hold: impl Fn(&[u8]) -> Result<(), String> + RefUnwindSafe,
) {
    let first = setting("NOISE_SEED").unwrap_or(1);
    let count = count * setting("NOISE_TIMES").unwrap_or(1);
    for seed in (0..count).map(|n| first.wrapping_add(n)) {
        let bytes = make(&mut Noise(seed));
        let fault = match catch_unwind(|| hold(&bytes)) {
            Ok(Ok(())) => continue,
            Ok(Err(fault)) => fault,
            Err(_) => "it panics".to_string(),
        };
        let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        panic!("NOISE_SEED={seed} {what}: {fault}; bytes {hex}");
    }
    println!("noise: {what}, {count} cases from NOISE_SEED={first}");
}
