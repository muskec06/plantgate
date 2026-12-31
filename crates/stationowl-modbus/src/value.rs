// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Values in registers.

use stationowl_core::model::{ValueType, WordOrder};

/// How many registers a value takes.
pub fn registers(value_type: ValueType) -> u16 {
    match value_type {
        ValueType::U64 | ValueType::I64 | ValueType::F64 => 4,
        ValueType::U32 | ValueType::I32 | ValueType::F32 => 2,
        ValueType::U16 | ValueType::I16 | ValueType::Bool => 1,
    }
}

/// The registers of a value between the order of the device and `abcd`; the way back is the same.
fn ordered(mut words: Vec<u16>, order: WordOrder) -> Vec<u16> {
    let (swap_words, swap_bytes) = match order {
        WordOrder::Abcd => (false, false),
        WordOrder::Cdab => (true, false),
        WordOrder::Badc => (false, true),
        WordOrder::Dcba => (true, true),
    };
    if words.len() > 1 {
        if swap_words {
            words.reverse();
        }
        if swap_bytes {
            words.iter_mut().for_each(|word| *word = word.swap_bytes());
        }
    }
    words
}

/// `raw = (value - offset) / scale`, rounded. What does not fit becomes the nearest value that
/// does, because a wrapped number would look like a real one; not-a-number becomes 0.
pub fn encode(
    value: f64,
    value_type: ValueType,
    order: WordOrder,
    scale: f64,
    offset: f64,
) -> Vec<u16> {
    let raw = (value - offset) / scale;
    let words = |bits: u32| vec![(bits >> 16) as u16, bits as u16];
    let long = |bits: u64| [words((bits >> 32) as u32), words(bits as u32)].concat();
    // `as` from a float saturates and turns NaN into 0
    let registers = match value_type {
        ValueType::U16 => vec![raw.round() as u16],
        ValueType::I16 => vec![raw.round() as i16 as u16],
        ValueType::Bool => vec![u16::from(raw.round() != 0.0 && !raw.is_nan())],
        ValueType::U32 => words(raw.round() as u32),
        ValueType::I32 => words(raw.round() as i32 as u32),
        ValueType::F32 => words((raw as f32).to_bits()),
        ValueType::U64 => long(raw.round() as u64),
        ValueType::I64 => long(raw.round() as i64 as u64),
        ValueType::F64 => long(raw.to_bits()),
    };
    ordered(registers, order)
}

/// All bits of a value, the highest first, whatever the order of the device is.
pub fn bits(words: &[u16], order: WordOrder) -> u64 {
    let words = ordered(words.to_vec(), order);
    words.iter().fold(0, |all, w| all << 16 | u64::from(*w))
}

/// `value = raw * scale + offset`; `None` when the number of registers is wrong.
pub fn decode(
    words: &[u16],
    value_type: ValueType,
    order: WordOrder,
    scale: f64,
    offset: f64,
) -> Option<f64> {
    if words.len() != usize::from(registers(value_type)) {
        return None;
    }
    let bits = bits(words, order);
    let raw = match value_type {
        ValueType::U16 | ValueType::U32 | ValueType::U64 => bits as f64,
        ValueType::I16 => f64::from(bits as i16),
        ValueType::I32 => f64::from(bits as i32),
        ValueType::I64 => bits as i64 as f64,
        ValueType::Bool => f64::from(u8::from(bits != 0)),
        ValueType::F32 => f64::from(f32::from_bits(bits as u32)),
        ValueType::F64 => f64::from_bits(bits),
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
            (ValueType::U64, 9_007_199_254_740.0, 0.001),
            (ValueType::I64, -123_456_789_012.5, 0.1),
            (ValueType::F64, 1234.5678, 1.0),
            (ValueType::Bool, 1.0, 1.0),
        ];
        for (value_type, value, scale) in cases {
            for (offset, &order) in [0.0, -5.0]
                .iter()
                .flat_map(|o| WordOrder::ALL.iter().map(move |w| (*o, w)))
            {
                let shifted = value + offset;
                let words = encode(shifted, value_type, order, scale, offset);
                assert_eq!(words.len(), usize::from(registers(value_type)));
                let back = decode(&words, value_type, order, scale, offset).unwrap();
                assert!((back - shifted).abs() < 1e-6, "{value_type} {order} {back}");
            }
        }
        assert_eq!(
            encode(65537.0, ValueType::U32, WordOrder::Abcd, 1.0, 0.0),
            [1, 1]
        );
        assert_eq!(
            decode(&[1], ValueType::U32, WordOrder::Abcd, 1.0, 0.0),
            None
        );
    }

    #[test]
    fn the_letters_mean_what_manuals_say() {
        // 0x0A0B0C0D, as in the documents of Modbus
        let value = f64::from(0x0A0B_0C0D_u32);
        for (order, registers) in [
            (WordOrder::Abcd, [0x0A0B, 0x0C0D]),
            (WordOrder::Cdab, [0x0C0D, 0x0A0B]),
            (WordOrder::Badc, [0x0B0A, 0x0D0C]),
            (WordOrder::Dcba, [0x0D0C, 0x0B0A]),
        ] {
            assert_eq!(encode(value, ValueType::U32, order, 1.0, 0.0), registers);
            let back = decode(&registers, ValueType::U32, order, 1.0, 0.0);
            assert_eq!(back, Some(value), "{order}");
        }
        // four registers, 0x0102_0304_0506_0708
        let value = 0x0102_0304_0506_0708_u64 as f64;
        for (order, registers) in [
            (WordOrder::Abcd, [0x0102, 0x0304, 0x0506, 0x0708]),
            (WordOrder::Cdab, [0x0708, 0x0506, 0x0304, 0x0102]),
            (WordOrder::Badc, [0x0201, 0x0403, 0x0605, 0x0807]),
            (WordOrder::Dcba, [0x0807, 0x0605, 0x0403, 0x0201]),
        ] {
            let back = decode(&registers, ValueType::U64, order, 1.0, 0.0);
            assert_eq!(back, Some(value), "{order}");
        }
        // one register has no order
        assert_eq!(
            encode(258.0, ValueType::U16, WordOrder::Dcba, 1.0, 0.0),
            [258]
        );
    }

    #[test]
    fn what_does_not_fit_saturates() {
        assert_eq!(encode(-1.0, ValueType::U16, WordOrder::Abcd, 1.0, 0.0), [0]);
        assert_eq!(
            encode(70_000.0, ValueType::U16, WordOrder::Abcd, 1.0, 0.0),
            [65_535]
        );
        assert_eq!(
            encode(-40_000.0, ValueType::I16, WordOrder::Abcd, 1.0, 0.0),
            [0x8000]
        );
        assert_eq!(
            encode(f64::NAN, ValueType::I32, WordOrder::Abcd, 1.0, 0.0),
            [0, 0]
        );
        assert_eq!(
            encode(f64::NAN, ValueType::Bool, WordOrder::Abcd, 1.0, 0.0),
            [0]
        );
    }
}
