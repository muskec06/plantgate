// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Values in registers. Two registers are high word first.

use stationowl_core::model::ValueType;

/// How many registers a value takes.
pub fn registers(value_type: ValueType) -> u16 {
    match value_type {
        ValueType::U32 | ValueType::I32 | ValueType::F32 => 2,
        ValueType::U16 | ValueType::I16 | ValueType::Bool => 1,
    }
}

/// `raw = (value - offset) / scale`, rounded. What does not fit becomes the nearest value that
/// does, because a wrapped number would look like a real one; not-a-number becomes 0.
pub fn encode(value: f64, value_type: ValueType, scale: f64, offset: f64) -> Vec<u16> {
    let raw = (value - offset) / scale;
    let words = |bits: u32| vec![(bits >> 16) as u16, bits as u16];
    // `as` from a float saturates and turns NaN into 0
    match value_type {
        ValueType::U16 => vec![raw.round() as u16],
        ValueType::I16 => vec![raw.round() as i16 as u16],
        ValueType::Bool => vec![u16::from(raw.round() != 0.0 && !raw.is_nan())],
        ValueType::U32 => words(raw.round() as u32),
        ValueType::I32 => words(raw.round() as i32 as u32),
        ValueType::F32 => words((raw as f32).to_bits()),
    }
}

/// `value = raw * scale + offset`; `None` when the number of registers is wrong.
pub fn decode(words: &[u16], value_type: ValueType, scale: f64, offset: f64) -> Option<f64> {
    let long = |high: u16, low: u16| u32::from(high) << 16 | u32::from(low);
    let raw = match (value_type, words) {
        (ValueType::U16, &[word]) => f64::from(word),
        (ValueType::I16, &[word]) => f64::from(word as i16),
        (ValueType::Bool, &[word]) => f64::from(u8::from(word != 0)),
        (ValueType::U32, &[high, low]) => f64::from(long(high, low)),
        (ValueType::I32, &[high, low]) => f64::from(long(high, low) as i32),
        (ValueType::F32, &[high, low]) => f64::from(f32::from_bits(long(high, low))),
        _ => return None,
    };
    Some(raw * scale + offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_type_makes_the_round_trip() {
        let cases = [
            (ValueType::U16, 6553.5, 0.1),
            (ValueType::I16, -40.2, 0.1),
            (ValueType::U32, 400_000_000.0, 0.1),
            (ValueType::I32, -123_456.7, 0.1),
            (ValueType::F32, 51.25, 1.0),
            (ValueType::Bool, 1.0, 1.0),
        ];
        for (value_type, value, scale) in cases {
            for offset in [0.0, -5.0] {
                let shifted = value + offset;
                let words = encode(shifted, value_type, scale, offset);
                assert_eq!(words.len(), usize::from(registers(value_type)));
                let back = decode(&words, value_type, scale, offset).unwrap();
                assert!((back - shifted).abs() < 1e-6, "{value_type} {back}");
            }
        }
        assert_eq!(encode(65537.0, ValueType::U32, 1.0, 0.0), [1, 1]);
        assert_eq!(decode(&[1], ValueType::U32, 1.0, 0.0), None);
    }

    #[test]
    fn what_does_not_fit_saturates() {
        assert_eq!(encode(-1.0, ValueType::U16, 1.0, 0.0), [0]);
        assert_eq!(encode(70_000.0, ValueType::U16, 1.0, 0.0), [65_535]);
        assert_eq!(encode(-40_000.0, ValueType::I16, 1.0, 0.0), [0x8000]);
        assert_eq!(encode(f64::NAN, ValueType::I32, 1.0, 0.0), [0, 0]);
        assert_eq!(encode(f64::NAN, ValueType::Bool, 1.0, 0.0), [0]);
    }
}
