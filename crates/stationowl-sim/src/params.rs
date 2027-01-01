// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Reads the equipment properties the simulator knows (D-025). Inside the simulator pressures
//! are in bar, volumes in litres, flows in litres per second and times in seconds.

use stationowl_core::model::{Equipment, Unit, Value};

/// A thousand of the unit that the simulator counts in: kW, kVA, kvar, V, A and their hours.
fn is_thousand(unit: Unit) -> bool {
    matches!(
        unit,
        Unit::Megawatt
            | Unit::MegavoltAmpere
            | Unit::MegavoltAmpereReactive
            | Unit::MegawattHour
            | Unit::MegavarHour
            | Unit::Kilovolt
            | Unit::Kiloampere
    )
}

/// A number in the simulator's own units.
fn internal(number: f64, unit: Option<Unit>) -> f64 {
    match unit {
        Some(Unit::LitrePerMinute) => number / 60.0,
        Some(Unit::CubicMetrePerHour) => number / 3.6,
        Some(Unit::CubicMetre) => number * 1000.0,
        Some(unit) if is_thousand(unit) => number * 1000.0,
        _ => number,
    }
}

/// The inverse of the conversion above, for measures.
pub fn external(number: f64, unit: Unit) -> f64 {
    match unit {
        Unit::LitrePerMinute => number * 60.0,
        Unit::CubicMetrePerHour => number * 3.6,
        Unit::CubicMetre => number / 1000.0,
        unit if is_thousand(unit) => number / 1000.0,
        _ => number,
    }
}

/// The value of a numeric property, if it is written.
pub fn number(equipment: &Equipment, key: &str) -> Option<f64> {
    let (_, value) = equipment.properties.iter().find(|(k, _)| k == key)?;
    match value {
        Value::Number(number, unit) => Some(internal(*number, *unit)),
        _ => None,
    }
}

/// The number as written, for values that are compared with a measure in the same unit.
pub fn raw(equipment: &Equipment, key: &str) -> Option<f64> {
    let (_, value) = equipment.properties.iter().find(|(k, _)| k == key)?;
    match value {
        Value::Number(number, _) => Some(*number),
        _ => None,
    }
}

pub fn word<'a>(equipment: &'a Equipment, key: &str) -> Option<&'a str> {
    let (_, value) = equipment.properties.iter().find(|(k, _)| k == key)?;
    match value {
        Value::Word(word) => Some(word),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_convert_both_ways() {
        for unit in Unit::ALL {
            let back = external(internal(36.0, Some(*unit)), *unit);
            assert!((back - 36.0).abs() < 1e-9, "{unit}");
        }
        assert_eq!(internal(3.6, Some(Unit::CubicMetrePerHour)), 1.0);
    }
}
