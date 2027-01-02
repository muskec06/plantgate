// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What an equipment is doing, and the words a state may use for it.

use crate::params;
use stationowl_core::model::{Equipment, Kind};

/// The state of one equipment.
#[derive(Clone, Debug)]
pub struct Machine {
    pub kind: Kind,
    /// Running, open or closed for current (breaker), as commanded.
    pub active: bool,
    /// Tripped, faulty or clogged.
    pub fault: bool,
    /// Commanded by hand; automatic control leaves it alone.
    pub manual: bool,
    /// Inverter without grid or sun.
    pub waiting: bool,
    /// It has voltage, as far as the plant says where that comes from.
    pub supplied: bool,
    /// Rated electrical power, kW.
    pub rated: Option<f64>,
    /// Voltage of the incoming side of a transformer, V.
    pub incoming: Option<f64>,
    /// Nominal voltage, V.
    pub voltage: Option<f64>,
    /// Electrical power now, kW.
    pub power: f64,
    /// Reactive power now, kvar.
    pub reactive: f64,
    /// kvar for each kW of its own.
    pub per_kilowatt: f64,
    /// kWh, kvarh and h since the start.
    pub energy: f64,
    pub reactive_energy: f64,
    /// Against the arrows.
    pub energy_given: f64,
    pub reactive_given: f64,
    pub hours: f64,
    /// Degrees Celsius.
    pub temperature: f64,
    /// Valve or cylinder travel, 0 to 1.
    pub position: f64,
}

/// What an equipment does, in the terms states are named in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Condition {
    Running,
    Stopped,
    Waiting,
    Fault,
    Open,
    Closed,
    Earthed,
    Tripped,
    Clean,
    Clogged,
    Extended,
    Retracted,
}

impl Condition {
    /// Value names that mean this, best first. docs/LANGUAGE.md lists them.
    fn words(self) -> &'static [&'static str] {
        match self {
            Condition::Running => &["running", "on"],
            Condition::Stopped => &["stopped", "off", "ready", "standby"],
            Condition::Waiting => &["standby", "ready", "stopped", "off"],
            Condition::Fault => &["fault", "tripped", "failed", "stopped", "off"],
            Condition::Open => &["open", "off"],
            Condition::Closed => &["closed", "on"],
            Condition::Earthed => &["earthed", "closed", "on"],
            // it is open; `fault` of a position says that nobody knows
            Condition::Tripped => &["tripped", "open", "off", "fault"],
            Condition::Clean => &["clean", "normal", "ok", "off"],
            Condition::Clogged => &["clogged", "dirty", "fault", "on"],
            Condition::Extended => &["extended", "applied", "out", "on"],
            Condition::Retracted => &["retracted", "released", "in", "off"],
        }
    }
}

impl Machine {
    pub fn new(e: &Equipment) -> Machine {
        let normally = |word| params::word(e, "normally") == Some(word);
        Machine {
            kind: e.kind,
            active: match e.kind {
                Kind::Valve => !normally("closed"),
                Kind::Breaker | Kind::Disconnector => !normally("open"),
                kind => kind != Kind::EarthingSwitch,
            },
            fault: false,
            manual: false,
            waiting: false,
            supplied: true,
            incoming: params::number(e, "voltage"),
            rated: params::number(e, "rated"),
            // behind a transformer there is another one
            voltage: params::number(e, "secondary").or_else(|| params::number(e, "voltage")),
            power: 0.0,
            reactive: 0.0,
            per_kilowatt: params::number(e, "power-factor").map_or(0.0, |pf| pf.acos().tan()),
            energy: 0.0,
            reactive_energy: 0.0,
            energy_given: 0.0,
            reactive_given: 0.0,
            hours: 0.0,
            temperature: params::number(e, "temperature").unwrap_or(match e.kind {
                Kind::Tank => 30.0,
                _ => crate::AMBIENT,
            }),
            position: 0.0,
        }
    }

    /// Commanded on and able to; what is turned by a motor needs voltage for it.
    pub fn works(&self) -> bool {
        let turned = matches!(self.kind, Kind::Motor | Kind::Pump | Kind::Drive);
        self.active && !self.fault && (self.supplied || !turned)
    }

    /// Whether power can go on behind it.
    pub fn passes(&self) -> bool {
        match self.kind {
            // it leads to earth, and nobody gets power there
            Kind::EarthingSwitch => false,
            Kind::Breaker | Kind::Disconnector | Kind::Drive => self.works(),
            _ => true,
        }
    }

    fn condition(&self) -> Option<Condition> {
        use Condition::*;
        let works = self.works();
        let either = |yes, no| Some(if works { yes } else { no });
        match self.kind {
            kind if kind.runs() && self.fault => Some(Fault),
            Kind::Inverter if works && self.waiting => Some(Waiting),
            kind if kind.runs() => either(Running, Stopped),
            Kind::Valve => either(Open, Closed),
            Kind::Breaker if self.fault => Some(Tripped),
            Kind::Breaker | Kind::Disconnector => either(Closed, Open),
            Kind::EarthingSwitch => either(Earthed, Open),
            Kind::Filter => Some(if self.fault { Clogged } else { Clean }),
            Kind::Cylinder => Some(if self.position > 0.1 {
                Extended
            } else {
                Retracted
            }),
            _ => None,
        }
    }

    /// Which of a state's values holds; `None` when none of them says anything about this kind.
    pub fn state(&self, values: &[String]) -> Option<usize> {
        // an open valve is "on", an open switch is "off"
        let swap = |word| match (self.kind, word) {
            (Kind::Valve, "on") => "off",
            (Kind::Valve, "off") => "on",
            (_, word) => word,
        };
        let words = self.condition()?.words().iter();
        words
            .map(|word| swap(word))
            .find_map(|word| values.iter().position(|v| v.eq_ignore_ascii_case(word)))
    }
}
