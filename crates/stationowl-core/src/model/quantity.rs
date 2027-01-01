// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Quantities and units: a small closed set. A value is stored in the unit it was written in,
//! never converted, so what the engineer typed is what every output shows.

/// Defines an enum whose variants each have one fixed word in the language.
macro_rules! words {
    ($(#[$doc:meta])* $name:ident { $($(#[$about:meta])* $variant:ident = $word:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name { $($(#[$about])* $variant),+ }

        impl $name {
            pub const ALL: &[$name] = &[$($name::$variant),+];

            /// The word used in the language and in every output.
            pub fn word(self) -> &'static str {
                match self { $($name::$variant => $word),+ }
            }

            pub fn from_word(word: &str) -> Option<$name> {
                match word { $($word => Some($name::$variant),)+ _ => None }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.word())
            }
        }
    };
}
pub(crate) use words;

words!(
    /// The unit a number is written in.
    Unit {
        Bar = "bar",
        Percent = "%",
        Celsius = "C",
        LitrePerMinute = "l/min",
        CubicMetrePerHour = "m3/h",
        Rpm = "rpm",
        Kilowatt = "kW",
        Megawatt = "MW",
        Volt = "V",
        Kilovolt = "kV",
        Ampere = "A",
        Kiloampere = "kA",
        KilovoltAmpere = "kVA",
        MegavoltAmpere = "MVA",
        KilovoltAmpereReactive = "kvar",
        MegavoltAmpereReactive = "Mvar",
        /// Power factor: it has no unit, and a number alone would not say what it is.
        PowerFactor = "pf",
        Hertz = "Hz",
        Millimetre = "mm",
        Hour = "h",
        Second = "s",
        Litre = "l",
        CubicMetre = "m3",
        KilowattHour = "kWh",
        MegawattHour = "MWh",
        KilovarHour = "kvarh",
        MegavarHour = "Mvarh",
        WattPerSquareMetre = "W/m2",
    }
);

words!(
    /// What a measure measures.
    Quantity {
        Pressure = "pressure",
        Level = "level",
        Temperature = "temperature",
        Flow = "flow",
        Speed = "speed",
        Power = "power",
        ApparentPower = "apparent-power",
        ReactivePower = "reactive-power",
        /// Real by apparent power, with the sign of the real one.
        PowerFactor = "power-factor",
        /// Harmonics: total distortion of a voltage or a current.
        Distortion = "distortion",
        Voltage = "voltage",
        Current = "current",
        Frequency = "frequency",
        Position = "position",
        Hours = "hours",
        Energy = "energy",
        ReactiveEnergy = "reactive-energy",
        Irradiance = "irradiance",
    }
);

impl Quantity {
    /// The units this quantity may be written in; the first one is the default.
    pub fn units(self) -> &'static [Unit] {
        match self {
            Quantity::Pressure => &[Unit::Bar],
            Quantity::Level => &[Unit::Percent],
            Quantity::Temperature => &[Unit::Celsius],
            Quantity::Flow => &[Unit::LitrePerMinute, Unit::CubicMetrePerHour],
            Quantity::Speed => &[Unit::Rpm],
            Quantity::Power => &[Unit::Kilowatt, Unit::Megawatt],
            Quantity::ApparentPower => &[Unit::KilovoltAmpere, Unit::MegavoltAmpere],
            Quantity::ReactivePower => {
                &[Unit::KilovoltAmpereReactive, Unit::MegavoltAmpereReactive]
            }
            Quantity::PowerFactor => &[Unit::PowerFactor],
            Quantity::Distortion => &[Unit::Percent],
            Quantity::Voltage => &[Unit::Volt, Unit::Kilovolt],
            Quantity::Current => &[Unit::Ampere, Unit::Kiloampere],
            Quantity::Frequency => &[Unit::Hertz],
            Quantity::Position => &[Unit::Percent, Unit::Millimetre],
            Quantity::Hours => &[Unit::Hour],
            Quantity::Energy => &[Unit::KilowattHour, Unit::MegawattHour],
            Quantity::ReactiveEnergy => &[Unit::KilovarHour, Unit::MegavarHour],
            Quantity::Irradiance => &[Unit::WattPerSquareMetre],
        }
    }

    pub fn default_unit(self) -> Unit {
        self.units()[0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_round_trip() {
        for unit in Unit::ALL {
            assert_eq!(Unit::from_word(unit.word()), Some(*unit));
        }
        for quantity in Quantity::ALL {
            assert_eq!(Quantity::from_word(quantity.word()), Some(*quantity));
            assert!(quantity.units().contains(&quantity.default_unit()));
        }
        assert_eq!(Unit::from_word("psi"), None);
    }
}
