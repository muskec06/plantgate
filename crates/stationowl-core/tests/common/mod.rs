// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Plants shared by the integration tests.

use stationowl_core::model::{
    Builder, Kind, Op, Plant, Priority, Quantity, Unit, Value, ValueType,
};

/// The hydraulic unit of docs/PROJECT.md §3.
pub fn hydraulic_unit() -> Plant {
    Builder::new("Hydro unit 1")
        .unit("HPU", "Hydraulic power unit", |u| {
            u.node("header");
            u.node("servo");
            u.equipment(Kind::Tank, "T1")
                .property("volume", Value::Number(800.0, Some(Unit::Litre)));
            for pump in ["P1", "P2"] {
                u.equipment(Kind::Pump, pump)
                    .property("mode", Value::Word("duty-standby".into()))
                    .from("T1")
                    .to("header");
            }
            for accumulator in ["A1", "A2", "A3", "A4"] {
                u.equipment(Kind::Accumulator, accumulator).on("header");
            }
            u.equipment(Kind::Valve, "Y9")
                .label("Main valve")
                .from("header")
                .to("servo");
            u.equipment(Kind::Cooler, "C1").on("T1");
            u.measure(Quantity::Pressure, "PT1", "header", (0.0, 200.0));
            u.measure(Quantity::Level, "LT1", "T1", (0.0, 100.0));
            u.measure(Quantity::Temperature, "TT1", "T1", (0.0, 90.0));
            u.alarm("PT1", Op::Lt, 120.0, Priority::High, "Header pressure low");
            u.alarm("LT1", Op::Lt, 20.0, Priority::High, "Oil level low");
            let device = ("10.0.0.5:502", 1);
            u.modbus("PT1", device, ("input", 100), ValueType::U16, 0.1);
            u.modbus("LT1", device, ("input", 101), ValueType::U16, 0.1);
            u.modbus("TT1", device, ("input", 102), ValueType::I16, 0.1);
        })
        .build()
        .expect("a valid plant")
}
