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
use plantgate_web::Prepared;
use std::io;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The devices of a plant as local servers.
#[derive(Clone)]
pub struct Served(Vec<(Device, Arc<Server>)>);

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
            out.push((device, Arc::new(server)));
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
        let line = |(device, server): &(Device, Arc<Server>)| {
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
        let pair = |(device, server): &(Device, Arc<Server>)| {
            (device.address.clone(), server.address().to_string())
        };
        self.0.iter().map(pair).collect()
    }

    /// Puts the values of this moment into the devices.
    fn show(&self, simulation: &Simulation) {
        for (device, server) in &self.0 {
            server.update(|stations| device.fill(simulation, stations));
        }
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
            self.show(simulation);
            let next = Duration::from_secs_f64((steps + 1) as f64 * pace);
            // at high speed the images need not follow every step
            let wait = next.saturating_sub(begun.elapsed());
            std::thread::sleep(wait.max(Duration::from_millis(5)));
        }
    }

    /// The devices of a changed plant: those that stay keep their server, new ones get one that
    /// does not answer for its stations until the changed plant is simulated.
    fn change(&self, plant: &Plant) -> io::Result<Served> {
        let one = |device: Device| {
            let mut old = self.0.iter();
            let server = match old.find(|(d, _)| d.address == device.address) {
                Some((_, server)) => server.clone(),
                None => Arc::new(Server::start(("127.0.0.1", 0), Stations::new())?),
            };
            Ok((device, server))
        };
        let all = Device::all(plant).into_iter().map(one);
        Ok(Served(all.collect::<io::Result<_>>()?))
    }
}

/// How long after the last event of a scenario a simulated plant has settled, in seconds.
const SETTLED: f64 = 3600.0;

/// A simulated plant that goes on until the process ends and can be changed meanwhile.
pub struct Lab {
    served: Mutex<Served>,
    next: Mutex<Option<(Plant, Served)>>,
}

impl Lab {
    pub fn new(served: Served) -> Arc<Lab> {
        Arc::new(Lab {
            served: Mutex::new(served),
            next: Mutex::default(),
        })
    }

    /// Gets ready for a changed plant; it is simulated from the moment `done` is called.
    pub fn prepare(self: &Arc<Lab>, plant: &Plant) -> io::Result<Prepared> {
        let served = lock(&self.served).change(plant)?;
        let (lab, plant) = (self.clone(), plant.clone());
        Ok(Prepared {
            addresses: served.addresses(),
            done: Box::new(move || {
                *lock(&lab.served) = served.clone();
                *lock(&lab.next) = Some((plant, served));
            }),
        })
    }

    /// Follows the clock like [`Served::drive`]. The scenario goes on after its end.
    pub fn drive(&self, mut simulation: Simulation, mut scenario: Scenario, speed: u32) {
        scenario.duration = f64::INFINITY;
        let settled = scenario.events.iter().map(|e| e.time).fold(0.0, f64::max) + SETTLED;
        let start = || Run::new(&scenario, &[], f64::INFINITY);
        let mut run = start();
        let mut served = lock(&self.served).clone();
        let begun = Instant::now();
        let pace = STEP / f64::from(speed);
        let mut steps: u64 = 0;
        loop {
            if let Some((plant, devices)) = lock(&self.next).take() {
                // the same past with the changed plant, so that it does not start from rest; the
                // devices keep their last values meanwhile
                let time = simulation.time().min(settled);
                simulation = Simulation::new(&plant);
                run = start();
                while simulation.time() < time {
                    run.moment(&mut simulation);
                }
                served = devices;
            }
            let due = (begun.elapsed().as_secs_f64() / pace) as u64;
            for _ in 0..due.saturating_sub(steps).min(1000) {
                steps += 1;
                run.moment(&mut simulation);
            }
            served.show(&simulation);
            let next = Duration::from_secs_f64((steps + 1) as f64 * pace);
            let wait = next.saturating_sub(begun.elapsed());
            std::thread::sleep(wait.max(Duration::from_millis(5)));
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
