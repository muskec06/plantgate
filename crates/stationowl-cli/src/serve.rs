// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The simulation by the clock, answering on Modbus TCP and telling a broker of its own: `stationowl sim --serve` and
//! `stationowl serve --simulate`.

#![expect(
    clippy::disallowed_methods,
    reason = "the simulator is driven in real time"
)]

use crate::{count, usage};
use stationowl_core::lang::scenario::Scenario;
use stationowl_core::model::{Plant, SourceKind};
use stationowl_modbus::{Server, Stations};
use stationowl_mqtt::Broker;
use stationowl_revisions::door;
use stationowl_runtime::{Addresses, PLAIN};
use stationowl_sim::{Device, Orders, Report, Run, STEP, Simulation, Teller};
use stationowl_web::Prepared;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// A device, its local server and the commands that came to it.
type One = (Device, Arc<Server>, Arc<Orders>);

/// What the devices tell, the local broker, and when each topic is told next.
type Voice = (Teller, Arc<Broker>, Vec<Instant>);

/// The devices and the brokers of a plant on this computer.
#[derive(Clone)]
pub struct Served {
    devices: Vec<One>,
    voices: Vec<Voice>,
}

/// At once, and from then on by its rhythm.
fn voice(teller: Teller, broker: Arc<Broker>) -> Voice {
    let next = vec![Instant::now(); teller.topics.len()];
    (teller, broker, next)
}

/// Where to hear a broker. Ours speaks no TLS, and says so where the plant wants it.
fn place(teller: &Teller, broker: &Broker) -> String {
    let way = match teller.kind {
        SourceKind::MqttTls => PLAIN,
        _ => "",
    };
    format!("{way}{}", broker.address())
}

impl Served {
    /// One local port per device and then per broker from `port` on, or free ones without it.
    pub fn open(
        plant: &Plant,
        simulation: &Simulation,
        port: Option<u16>,
    ) -> Result<Served, ExitCode> {
        let own = |i: usize| {
            let own = match port {
                None => Some(0),
                Some(port) => u16::try_from(i).ok().and_then(|i| port.checked_add(i)),
            };
            own.ok_or_else(|| usage("there are not enough ports above --port-base"))
        };
        let taken =
            |own: u16, e: io::Error| usage(&format!("cannot listen on 127.0.0.1:{own}: {e}"));
        let mut devices = Vec::new();
        for (i, device) in Device::all(plant).into_iter().enumerate() {
            let mut stations = Stations::new();
            device.fill(simulation, &mut stations);
            let own = own(i)?;
            let orders = Arc::new(Orders::new(&device));
            let answers = orders.clone().answers();
            let server = Server::start_with(("127.0.0.1", own), stations, answers)
                .map_err(|e| taken(own, e))?;
            devices.push((device, Arc::new(server), orders));
        }
        let mut voices = Vec::new();
        for (i, teller) in Teller::all(plant).into_iter().enumerate() {
            let own = own(devices.len() + i)?;
            let broker = Broker::start(own, None).map_err(|e| taken(own, e))?;
            voices.push(voice(teller, Arc::new(broker)));
        }
        if devices.is_empty() && voices.is_empty() {
            return Err(usage(
                "this plant has no source, so there is nothing to serve",
            ));
        }
        Ok(Served { devices, voices })
    }

    /// One line per device and broker.
    pub fn describe(&self) -> String {
        let line = |(device, server, _): &One| {
            let over = match device.kind {
                SourceKind::ModbusRtu => ", over TCP",
                _ => "",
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
        let told = |(teller, broker, _): &Voice| {
            format!(
                "{} {} is at {} ({}, {})\n",
                teller.kind,
                teller.broker,
                place(teller, broker),
                count(teller.values(), "value"),
                count(teller.topics.len(), "topic"),
            )
        };
        let devices = self.devices.iter().map(line);
        devices.chain(self.voices.iter().map(told)).collect()
    }

    /// Where to find each device and broker.
    pub fn addresses(&self) -> Addresses {
        let pair =
            |(device, server, _): &One| (device.address.clone(), server.address().to_string());
        let told = |(teller, broker, _): &Voice| (teller.broker.clone(), place(teller, broker));
        let devices = self.devices.iter().map(pair);
        Addresses::from(devices.chain(self.voices.iter().map(told)))
    }

    /// Puts the values of this moment into the devices, and tells the brokers what is due.
    fn show(&mut self, simulation: &Simulation) {
        for (device, server, _) in &self.devices {
            server.update(|stations| device.fill(simulation, stations));
        }
        let now = Instant::now();
        for (teller, broker, next) in &mut self.voices {
            for (told, next) in teller.topics.iter().zip(next) {
                if now >= *next {
                    broker.publish(
                        &told.topic,
                        told.payload(simulation).as_bytes(),
                        told.retained,
                    );
                    // by the clock; what a late computer missed is not told later
                    let every = Duration::from_secs_f64(told.every);
                    *next = (*next + every).max(now);
                }
            }
        }
    }

    /// Carries out the commands that came since the last time.
    fn obey(&self, simulation: &mut Simulation) {
        for (id, order) in self.devices.iter().flat_map(|(_, _, orders)| orders.take()) {
            // one for an equipment that a changed plant does not have any more is lost
            simulation.order(&id, order);
        }
    }

    /// Runs until the end of the run. Steps follow the clock; when the computer is late they are
    /// caught up, so the values are those of a run without a clock.
    pub fn drive(&mut self, simulation: &mut Simulation, mut run: Run, speed: u32) -> Report {
        let begun = Instant::now();
        let pace = STEP / f64::from(speed);
        let mut steps: u64 = 0;
        loop {
            self.obey(simulation);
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
            let mut old = self.devices.iter();
            if let Some((_, server, orders)) = old.find(|(d, ..)| d.address == device.address) {
                return Ok((device, server.clone(), orders.clone()));
            }
            let orders = Arc::new(Orders::default());
            let answers = orders.clone().answers();
            let server = Server::start_with(("127.0.0.1", 0), Stations::new(), answers)?;
            Ok((device, Arc::new(server), orders))
        };
        let all = Device::all(plant).into_iter().map(one);
        let told = |teller: Teller| {
            let mut old = self.voices.iter();
            let broker = match old.find(|(t, ..)| t.broker == teller.broker) {
                Some((_, broker, _)) => broker.clone(),
                None => Arc::new(Broker::start(0, None)?),
            };
            Ok(voice(teller, broker))
        };
        Ok(Served {
            devices: all.collect::<io::Result<_>>()?,
            voices: (Teller::all(plant).into_iter().map(told)).collect::<io::Result<_>>()?,
        })
    }
}

/// How long after the last event of a scenario a simulated plant has settled, in seconds.
const SETTLED: f64 = 3600.0;

/// A simulated plant that goes on until the process ends and can be changed meanwhile.
pub struct Lab {
    served: Mutex<Served>,
    next: Mutex<Option<(Plant, Served)>>,
    data: Option<PathBuf>,
}

impl Lab {
    /// With the data folder in which a commander looks for it.
    pub fn new(served: Served, data: Option<PathBuf>) -> Arc<Lab> {
        Arc::new(Lab {
            served: Mutex::new(served),
            next: Mutex::default(),
            data,
        })
    }

    /// Gets ready for a changed plant; it is simulated from the moment `done` is called.
    pub fn prepare(self: &Arc<Lab>, plant: &Plant) -> io::Result<Prepared> {
        let served = lock(&self.served).change(plant)?;
        let (lab, plant) = (self.clone(), plant.clone());
        Ok(Prepared {
            addresses: served.addresses(),
            done: Box::new(move || {
                if let Some(folder) = &lab.data
                    && let Err(e) = door::simulate(folder, Some(served.addresses().iter()))
                {
                    eprintln!("stationowl: {}: {e}", door::SIMULATED);
                }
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
                served.obey(&mut simulation);
                let time = simulation.time().min(settled);
                let old = std::mem::replace(&mut simulation, Simulation::new(&plant));
                run = start();
                while simulation.time() < time {
                    run.moment(&mut simulation);
                }
                simulation.take_over(&old);
                served = devices;
                for (device, _, orders) in &served.devices {
                    orders.change(device);
                }
            }
            served.obey(&mut simulation);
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
