// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Reads the devices again and again, one thread for each.

use crate::now;
use crate::plan::{Block, blocks};
use crate::store::{Quality, Store};
use plantgate_core::model::{Plant, SourceKind};
use plantgate_modbus::{Client, Error, Exception, Response};
use std::collections::HashMap;
use std::io;
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Time for connecting and for each answer.
const TIMEOUT: Duration = Duration::from_secs(1);
/// First and longest pause before something that did not answer is asked again.
const PAUSE: (Duration, Duration) = (Duration::from_secs(1), Duration::from_secs(30));
/// The port of a device that is written without one.
const PORT: u16 = 502;

/// Other addresses for devices of the plant: `10.0.0.5:502` → `127.0.0.1:5020`.
pub type Addresses = HashMap<String, String>;

/// How well the collector keeps up, over all devices.
#[derive(Debug, Default)]
pub struct Load {
    pub scans: AtomicU64,
    /// Scans that took longer than the period, so that at least one was left out.
    pub late: AtomicU64,
}

/// Something that did not answer and is left alone for a while.
#[derive(Clone, Copy, Debug)]
struct Rest {
    until: Instant,
    pause: Duration,
}

impl Rest {
    fn after(last: Option<Rest>) -> Rest {
        let pause = last.map_or(PAUSE.0, |r| (r.pause * 2).min(PAUSE.1));
        Rest {
            until: Instant::now() + pause,
            pause,
        }
    }
}

struct Device {
    /// `None`: this kind of address cannot be reached.
    address: Option<String>,
    blocks: Vec<Block>,
    client: Option<Client>,
    rest: Option<Rest>,
    /// Stations that do not answer behind a gateway that does.
    silent: HashMap<u8, Rest>,
}

type Results = Vec<(usize, Result<f64, Quality>)>;

impl Device {
    /// The devices of a plant in the order they are first written.
    fn all(plant: &Plant, others: &Addresses) -> Vec<Device> {
        let mut seen: Vec<&str> = Vec::new();
        let mut out = Vec::new();
        for source in &plant.sources {
            if seen.contains(&source.device.as_str()) {
                continue;
            }
            seen.push(&source.device);
            let address = match (others.get(&source.device), source.kind) {
                (Some(other), _) => Some(other.clone()),
                (None, SourceKind::ModbusTcp) => Some(source.device.clone()),
                // a serial port: only through a gateway that is given as another address
                (None, SourceKind::ModbusRtu) => None,
            };
            out.push(Device {
                address,
                blocks: blocks(plant, &source.device),
                client: None,
                rest: None,
                silent: HashMap::new(),
            });
        }
        out
    }

    fn connect(&mut self) -> bool {
        if self.client.is_some() {
            return true;
        }
        if self.rest.is_some_and(|r| Instant::now() < r.until) {
            return false;
        }
        let address = self.address.as_deref().and_then(resolve);
        self.client = address.and_then(|a| Client::connect(a, TIMEOUT).ok());
        self.rest = match self.client {
            Some(_) => None,
            None => Some(Rest::after(self.rest)),
        };
        self.client.is_some()
    }

    /// Reads every block once and stores the results of each station as soon as it is done.
    fn scan(&mut self, store: &Store, stop: &AtomicBool) {
        let mut open: Vec<Block> = std::mem::take(&mut self.blocks);
        // from the back, so that the halves of a divided block come next
        open.reverse();
        let mut results: Results = Vec::new();
        let mut station = None;
        while let Some(block) = open.pop() {
            if station != Some(block.station) {
                store.write(&results, now());
                results.clear();
                station = Some(block.station);
            }
            let halves = if stop.load(Ordering::Relaxed) {
                None
            } else {
                self.read(&block, &mut results)
            };
            match halves {
                // the device refuses the block: find out which part of it
                Some((a, b)) => open.extend([b, a]),
                None => self.blocks.push(block),
            }
        }
        store.write(&results, now());
    }

    /// Reads a block. Returns its halves when they should be tried instead.
    fn read(&mut self, block: &Block, results: &mut Results) -> Option<(Block, Block)> {
        let mut all = |quality: Quality| {
            results.extend(block.items.iter().map(|i| (i.place, Err(quality))));
        };
        let station = block.station;
        let silent = self.silent.get(&station).copied();
        if silent.is_some_and(|r| Instant::now() < r.until) || !self.connect() {
            all(Quality::Offline);
            return None;
        }
        let client = self.client.as_mut()?;
        match client.read(station, block.request()) {
            Ok(Response(words)) => {
                self.silent.remove(&station);
                results.extend(
                    block
                        .values(&words)
                        .map(|(p, v)| (p, v.ok_or(Quality::Bad))),
                );
            }
            Err(Error::Refused(Exception::IllegalAddress | Exception::IllegalValue)) => {
                self.silent.remove(&station);
                if let Some(halves) = block.divide() {
                    return Some(halves);
                }
                all(Quality::Bad);
            }
            // a gateway says that its station does not answer
            Err(Error::Refused(Exception::NoStation | Exception::Other(10))) => {
                self.silent.insert(station, Rest::after(silent));
                all(Quality::Offline);
            }
            Err(Error::Refused(_)) => all(Quality::Bad),
            Err(Error::Io(_) | Error::Protocol) => {
                // what comes later on this connection could be an old answer
                self.client = None;
                self.silent.insert(station, Rest::after(silent));
                all(Quality::Offline);
            }
        }
        None
    }
}

fn resolve(address: &str) -> Option<SocketAddr> {
    let found = match address.contains(':') {
        true => address.to_socket_addrs(),
        false => (address, PORT).to_socket_addrs(),
    };
    found.ok()?.next()
}

/// Reads every device once, all at the same time.
pub fn scan_once(plant: &Plant, others: &Addresses) -> Store {
    let store = Store::new(plant);
    std::thread::scope(|scope| {
        for mut device in Device::all(plant, others) {
            let store = &store;
            scope.spawn(move || device.scan(store, &AtomicBool::new(false)));
        }
    });
    store
}

/// The running threads; dropping it stops them.
#[derive(Debug)]
pub struct Collector {
    load: Arc<Load>,
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

impl Collector {
    pub fn start(
        plant: &Plant,
        others: &Addresses,
        store: &Arc<Store>,
        period: Duration,
    ) -> io::Result<Collector> {
        let mut out = Collector {
            load: Arc::default(),
            stop: Arc::default(),
            threads: Vec::new(),
        };
        for mut device in Device::all(plant, others) {
            let (store, load, stop) = (store.clone(), out.load.clone(), out.stop.clone());
            let run = move || {
                let begun = Instant::now();
                let mut turn: u32 = 0;
                while !stop.load(Ordering::Relaxed) {
                    device.scan(&store, &stop);
                    load.scans.fetch_add(1, Ordering::Relaxed);
                    // by the clock: the next turn that is still ahead
                    let due = begun.elapsed().as_nanos() / period.as_nanos().max(1);
                    let next = u32::try_from(due + 1).unwrap_or(u32::MAX);
                    if next > turn + 1 {
                        load.late.fetch_add(1, Ordering::Relaxed);
                    }
                    turn = next;
                    let at = begun + period * turn;
                    while !stop.load(Ordering::Relaxed) {
                        let left = at.saturating_duration_since(Instant::now());
                        if left.is_zero() {
                            break;
                        }
                        // woken up when the collector stops
                        std::thread::park_timeout(left);
                    }
                }
            };
            out.threads.push(std::thread::Builder::new().spawn(run)?);
        }
        Ok(out)
    }

    pub fn load(&self) -> &Load {
        &self.load
    }
}

impl Drop for Collector {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for thread in &self.threads {
            thread.thread().unpark();
        }
        for thread in self.threads.drain(..) {
            // at the latest after one timeout; a panic there has nothing left to break
            let _ = thread.join();
        }
    }
}
