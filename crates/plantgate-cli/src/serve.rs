// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The simulation by the clock, answering on Modbus TCP: `plantgate sim --serve` and
//! `plantgate serve --simulate`.

use crate::{count, usage};
use plantgate_core::lang::scenario::Scenario;
use plantgate_core::model::{Plant, SourceKind};
use plantgate_modbus::{Server, Stations};
use plantgate_runtime::Addresses;
use plantgate_sim::{Device, Report, Run, STEP, Simulation};
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// The devices of a plant as local servers.
pub struct Served(Vec<(Device, Server)>);

impl Served {
    /// One local port per device from `port` on, or free ones without it.
    pub fn open(
        plant: &Plant,
        simulation: &Simulation,
        port: Option<u16>,
    ) -> Result<Served, ExitCode> {
        let mut out = Vec::new();
        for (i, device) in Device::all(plant).into_iter().enumerate() {
            let mut stations = Stations::new();
            device.fill(simulation, &mut stations);
            let own = match port {
                None => Some(0),
                Some(port) => u16::try_from(i).ok().and_then(|i| port.checked_add(i)),
            };
            let Some(own) = own else {
                return Err(usage("there are not enough ports above --port-base"));
            };
            let server = Server::start(("127.0.0.1", own), stations)
                .map_err(|e| usage(&format!("cannot listen on 127.0.0.1:{own}: {e}")))?;
            out.push((device, server));
        }
        if out.is_empty() {
            return Err(usage(
                "this plant has no source, so there is nothing to serve",
            ));
        }
        Ok(Served(out))
    }

    /// One line per device.
    pub fn describe(&self) -> String {
        let line = |(device, server): &(Device, Server)| {
            let over = match device.kind {
                SourceKind::ModbusRtu => ", over TCP",
                SourceKind::ModbusTcp => "",
            };
            format!(
                "{} {} is at {} ({}, {}{over})\n",
                device.kind,
                device.address,
                server.address(),
                count(device.values(), "value"),
                count(device.stations().len(), "station"),
            )
        };
        self.0.iter().map(line).collect()
    }

    /// Where to find each device.
    pub fn addresses(&self) -> Addresses {
        let pair = |(device, server): &(Device, Server)| {
            (device.address.clone(), server.address().to_string())
        };
        self.0.iter().map(pair).collect()
    }

    /// Runs until the end of the run. Steps follow the clock; when the computer is late they are
    /// caught up, so the values are those of a run without a clock.
    pub fn drive(&self, simulation: &mut Simulation, mut run: Run, speed: u32) -> Report {
        let begun = Instant::now();
        let pace = STEP / f64::from(speed);
        let mut steps: u64 = 0;
        loop {
            let due = (begun.elapsed().as_secs_f64() / pace) as u64;
            // a batch at most, so that values keep changing on a computer that is always late
            for _ in 0..due.saturating_sub(steps).min(1000) {
                steps += 1;
                if !run.moment(simulation) {
                    return run.report;
                }
            }
            for (device, server) in &self.0 {
                server.update(|stations| device.fill(simulation, stations));
            }
            let next = Duration::from_secs_f64((steps + 1) as f64 * pace);
            // at high speed the images need not follow every step
            let wait = next.saturating_sub(begun.elapsed());
            std::thread::sleep(wait.max(Duration::from_millis(5)));
        }
    }

    /// Goes on after the end of the scenario, until the process ends.
    pub fn drive_on(&self, simulation: &mut Simulation, mut scenario: Scenario, speed: u32) {
        scenario.duration = f64::INFINITY;
        self.drive(simulation, Run::new(&scenario, &[], f64::INFINITY), speed);
    }
}
