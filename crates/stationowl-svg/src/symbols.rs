// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The symbols: one plain drawing for each kind of equipment (D-014). They are our own, made of
//! simple shapes, and every one touches the middle of its left and right side, where the pipes
//! are. Sizes are pixels: 48 by 48, a tank 80 by 80.

use stationowl_core::model::Kind;

/// The shapes of a symbol. `body` is what changes its fill with the state of the equipment;
/// `line` has no fill.
pub fn shapes(kind: Kind) -> &'static str {
    match kind {
        Kind::Tank => r#"<path class="body" d="M0 6Q40 -6 80 6V74Q40 86 0 74Z"/>"#,
        Kind::Pump => {
            r#"<circle class="body" cx="24" cy="24" r="24"/><path class="line" d="M15 3.6L48 24L15 44.4"/>"#
        }
        Kind::Valve => r#"<path class="body" d="M0 10L24 24L0 38ZM48 10L24 24L48 38Z"/>"#,
        Kind::Motor => {
            r#"<circle class="body" cx="24" cy="24" r="24"/><path class="line" d="M15 34V14L24 27L33 14V34"/>"#
        }
        Kind::Accumulator => {
            r#"<rect class="body" x="9" y="0" width="30" height="48" rx="15"/><path class="line" d="M9 20H39M0 24H9M39 24H48"/>"#
        }
        Kind::Cylinder => {
            r#"<path class="line" d="M22 24H48"/><rect class="body" x="0" y="12" width="36" height="24"/><path class="line" d="M16 12V36M22 12V36M22 24H36"/>"#
        }
        Kind::Filter => {
            r#"<path class="body" d="M0 24L24 0L48 24L24 48Z"/><path class="line dash" d="M24 0V48"/>"#
        }
        Kind::Cooler => {
            r#"<path class="body" d="M0 24L24 0L48 24L24 48Z"/><path class="line" d="M24 36V12M18 18L24 12L30 18"/>"#
        }
        Kind::HeatExchanger => {
            r#"<circle class="body" cx="24" cy="24" r="24"/><path class="line" d="M0 24H11L18 10L30 38L37 24H48"/>"#
        }
        Kind::Generator => {
            r#"<circle class="body" cx="24" cy="24" r="24"/><path class="line" d="M32 15A9 9 0 1 0 32 27V21H25M16 38Q20 32 24 38T32 38"/>"#
        }
        Kind::Breaker => {
            r#"<path class="line" d="M0 24H8M40 24H48"/><rect class="body" x="8" y="8" width="32" height="32"/><path class="line" d="M14 14L34 34M34 14L14 34"/>"#
        }
        Kind::Inverter => {
            r#"<rect class="body" x="0" y="0" width="48" height="48"/><path class="line" d="M0 48L48 0M7 12H21M7 18H21M26 37Q31 28 36 37T45 37"/>"#
        }
        Kind::Meter => {
            r#"<circle class="body" cx="24" cy="24" r="24"/><path class="line" d="M10 31A16 16 0 0 1 38 31M24 35L33 18"/>"#
        }
        Kind::Generic => r#"<rect class="body" x="0" y="4" width="48" height="40" rx="4"/>"#,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_own_drawing() {
        for (i, kind) in Kind::ALL.iter().enumerate() {
            assert_eq!(shapes(*kind).matches("class=\"body\"").count(), 1, "{kind}");
            for other in &Kind::ALL[i + 1..] {
                assert_ne!(shapes(*kind), shapes(*other));
            }
        }
    }
}
