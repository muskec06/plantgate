// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `plantgate sim --serve`: the simulation by the clock, answering on Modbus TCP.

use crate::{count, usage, write};
use plantgate_core::model::{Plant, SourceKind};
use plantgate_modbus::{Server, Stations};
use plantgate_sim::{Device, Report, Run, STEP, Simulation};
use std::process::ExitCode;
use std::time::{Duration, Instant};

/// Runs until the end of the run, one local port per device from `port` on. Steps follow the
/// clock; when the computer is late they are caught up, so the values are those of a run
/// without a clock.
pub fn serve(
    plant: &Plant,
    simulation: &mut Simulation,
    mut run: Run,
    port: u16,
    speed: u32,
) -> Result<Report, ExitCode> {
    let devices = Device::all(plant);
    if devices.is_empty() {
        return Err(usage(
            "this plant has no source, so there is nothing to serve",
        ));
    }
    let mut servers = Vec::new();
    let mut out = String::new();
    for (i, device) in devices.iter().enumerate() {
        let mut stations = Stations::new();
        device.fill(simulation, &mut stations);
        let Some(port) = u16::try_from(i).ok().and_then(|i| port.checked_add(i)) else {
            return Err(usage("there are not enough ports above --port-base"));
        };
        let server = Server::start(("127.0.0.1", port), stations)
            .map_err(|e| usage(&format!("cannot listen on 127.0.0.1:{port}: {e}")))?;
        let over = if device.kind == SourceKind::ModbusRtu {
            ", over TCP"
        } else {
            ""
        };
        out.push_str(&format!(
            "{} {} is at {} ({}, {}{over})\n",
            device.kind,
            device.address,
            server.address(),
            count(device.values(), "value"),
            count(device.stations().len(), "station"),
        ));
        servers.push(server);
    }
    write(&out);

    let begun = Instant::now();
    let pace = STEP / f64::from(speed);
    let mut steps: u64 = 0;
    loop {
        let due = (begun.elapsed().as_secs_f64() / pace) as u64;
        // a batch at most, so that values keep changing on a computer that is always late
        for _ in 0..due.saturating_sub(steps).min(1000) {
            steps += 1;
            if !run.moment(simulation) {
                return Ok(run.report);
            }
        }
        for (device, server) in devices.iter().zip(&servers) {
            server.update(|stations| device.fill(simulation, stations));
        }
        let next = Duration::from_secs_f64((steps + 1) as f64 * pace);
        // at high speed the images need not follow every step
        let wait = next.saturating_sub(begun.elapsed());
        std::thread::sleep(wait.max(Duration::from_millis(5)));
    }
}
