// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Reads the devices again and again and listens to the brokers, one thread for each.

#![expect(
    clippy::disallowed_methods,
    reason = "devices are asked at their time and may not answer"
)]

use crate::listener::{Listener, Want, Way, wants};
use crate::now;
use crate::plan::{Block, blocks};
use crate::store::{Quality, Store};
use stationowl_core::model::{Plant, Source, SourceKind};
use stationowl_modbus::{Area, Client, Error, Exception, Request, Response, registers};
use std::collections::{BTreeMap, HashMap};
use std::io;
use std::net::{SocketAddr, ToSocketAddrs};
use std::ops::{Deref, DerefMut};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Time for connecting and for each answer.
pub(crate) const TIMEOUT: Duration = Duration::from_secs(1);
/// First and longest pause before something that did not answer is asked again.
const PAUSE: (Duration, Duration) = (Duration::from_secs(1), Duration::from_secs(30));
/// Pauses before a device that has hung up is called again.
const AGAIN: [Duration; 3] = [
    Duration::ZERO,
    Duration::from_millis(50),
    Duration::from_millis(200),
];
/// The port of a device that is written without one.
const PORT: u16 = 502;

/// Other addresses for devices of the plant: `10.0.0.5:502` → `127.0.0.1:5020`, and whom to trust
/// behind them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Addresses {
    others: HashMap<String, String>,
    /// The file of the authority for brokers with TLS, where not those of the system count.
    pub authority: Option<PathBuf>,
}

impl Addresses {
    pub fn new() -> Addresses {
        Addresses::default()
    }
}

impl<I: IntoIterator<Item = (String, String)>> From<I> for Addresses {
    fn from(others: I) -> Addresses {
        Addresses {
            others: others.into_iter().collect(),
            authority: None,
        }
    }
}

impl Deref for Addresses {
    type Target = HashMap<String, String>;

    fn deref(&self) -> &HashMap<String, String> {
        &self.others
    }
}

impl DerefMut for Addresses {
    fn deref_mut(&mut self) -> &mut HashMap<String, String> {
        &mut self.others
    }
}

/// How well the collector keeps up, over all devices.
#[derive(Debug, Default)]
pub struct Load {
    pub scans: AtomicU64,
    /// Scans that took longer than the period, so that at least one was left out.
    pub late: AtomicU64,
}

/// Something that did not answer and is left alone for a while.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Rest {
    until: Instant,
    pause: Duration,
}

impl Rest {
    pub fn after(last: Option<Rest>) -> Rest {
        let pause = last.map_or(PAUSE.0, |r| (r.pause * 2).min(PAUSE.1));
        Rest {
            until: Instant::now() + pause,
            pause,
        }
    }

    pub fn is_over(self) -> bool {
        Instant::now() >= self.until
    }
}

struct Device {
    /// As it is written in the plant.
    name: String,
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
            if source.register().is_none() {
                continue;
            }
            seen.push(&source.device);
            let address = match (others.get(&source.device), source.kind) {
                (Some(other), _) => Some(other.clone()),
                (None, SourceKind::ModbusTcp) => Some(source.device.clone()),
                // a serial port: only through a gateway that is given as another address
                (None, _) => None,
            };
            out.push(Device {
                name: source.device.clone(),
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
        if self.rest.is_some_and(|r| !r.is_over()) {
            return false;
        }
        let address = self.address.as_deref().and_then(|a| resolve(a, PORT));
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

    /// One answer. A device that has closed a connection which worked before (`used`) is called
    /// again; one that lets in a single client may need a moment to see that the old one is gone.
    fn ask(&mut self, station: u8, request: Request, used: bool) -> Result<Response, Error> {
        let mut pauses = if used { AGAIN.iter() } else { [].iter() };
        loop {
            let gone = || Error::Io(io::ErrorKind::NotConnected.into());
            let client = self.client.as_mut().ok_or_else(gone)?;
            match (client.read_patiently(station, request), pauses.next()) {
                (Err(e), Some(pause)) if e.is_closed() => {
                    self.client = None;
                    std::thread::sleep(*pause);
                    self.connect();
                }
                (done, _) => return done,
            }
        }
    }

    /// Reads a block. Returns its halves when they should be tried instead.
    fn read(&mut self, block: &Block, results: &mut Results) -> Option<(Block, Block)> {
        let mut all = |quality: Quality| {
            results.extend(block.items.iter().map(|i| (i.place, Err(quality))));
        };
        let station = block.station;
        let silent = self.silent.get(&station).copied();
        let used = self.client.is_some();
        if silent.is_some_and(|r| !r.is_over()) || !self.connect() {
            all(Quality::Offline);
            return None;
        }
        match self.ask(station, block.request(), used) {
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
            Err(Error::Io(_) | Error::Protocol | Error::Station(_)) => {
                // what comes later on this connection could be an old answer
                self.client = None;
                self.silent.insert(station, Rest::after(silent));
                all(Quality::Offline);
            }
        }
        None
    }
}

/// The first address of a name. `port` holds where none is written.
pub(crate) fn resolve(address: &str, port: u16) -> Option<SocketAddr> {
    let found = match address.contains(':') {
        true => address.to_socket_addrs(),
        false => (address, port).to_socket_addrs(),
    };
    found.ok()?.next()
}

/// The registers of one source, or its bit, as the device sends them; nothing beside them is asked
/// for. An error says what to look at.
pub fn ask(source: &Source, others: &Addresses) -> Result<Vec<u16>, String> {
    let Some(register) = source.register() else {
        return Err("it comes over MQTT and has no registers".to_string());
    };
    let device = &source.device;
    let address = match (others.get(device), source.kind) {
        (Some(other), _) => other,
        (None, SourceKind::ModbusTcp) => device,
        (None, _) => {
            return Err(format!(
                "{device} needs --device and the address of a gateway"
            ));
        }
    };
    // the language lets nothing else through
    let (Some(area), Ok(station), Ok(start)) = (
        Area::from_word(&register.address.area),
        u8::try_from(register.station),
        u16::try_from(register.address.number),
    ) else {
        return Err("this address does not exist".to_string());
    };
    let peer = resolve(address, PORT).ok_or(format!("{address} is no address"))?;
    let count = registers(register.value_type);
    let request = Request { area, start, count };
    let mut client =
        Client::connect(peer, TIMEOUT).map_err(|e| format!("nobody answers at {address}: {e}"))?;
    match client.read_patiently(station, request) {
        Ok(Response(words)) => Ok(words),
        Err(Error::Refused(why @ Exception::IllegalAddress)) => Err(format!(
            "{why:?}: the device has nothing there; many manuals count from 1, or write 40001 for holding 0"
        )),
        Err(Error::Refused(why @ Exception::NoStation)) => Err(format!(
            "{why:?}: nobody at the gateway is station {station}"
        )),
        Err(Error::Refused(why @ Exception::Busy)) => Err(format!(
            "{why:?}: the device had no time, four times in a row; ask again"
        )),
        Err(Error::Station(other)) => Err(format!(
            "station {station} was asked and station {other} answers; try 'station {other}' if the \
             manual allows it"
        )),
        Err(Error::Refused(why)) => {
            let area = &register.address.area;
            Err(format!(
                "{why:?}: the device refuses; does it have {area} addresses?"
            ))
        }
        Err(e) => Err(format!(
            "{address} is there but station {station} says nothing useful: {e}"
        )),
    }
}

/// Reads every device once and listens to every broker until it has told each value, but no longer
/// than `wait`; all at the same time.
pub fn scan_once(plant: &Plant, others: &Addresses, wait: Duration) -> Store {
    let store = Store::new(plant);
    std::thread::scope(|scope| {
        for line in Line::all(plant, others) {
            let store = &store;
            scope.spawn(move || match line {
                Line::Asked(mut device) => device.scan(store, &AtomicBool::new(false)),
                Line::Heard(mut listener) => listener.once(store, wait),
            });
        }
    });
    store
}

/// Where values come from: a device that is asked, or a broker that is listened to.
enum Line {
    Asked(Device),
    Heard(Box<Listener>),
}

/// What an unchanged line goes on with.
enum Work {
    Ask(Vec<Block>),
    Listen(Vec<Want>),
}

impl Line {
    fn all(plant: &Plant, others: &Addresses) -> Vec<Line> {
        let mut out: Vec<Line> = Device::all(plant, others)
            .into_iter()
            .map(Line::Asked)
            .collect();
        let mut seen: Vec<&str> = Vec::new();
        for source in plant.sources.iter().filter(|s| s.topic().is_some()) {
            let broker = source.device.as_str();
            if !seen.contains(&broker) {
                seen.push(broker);
                let (address, way) = Way::of(source, others);
                let listener = Listener::new(broker, address, way, wants(plant, broker));
                out.push(Line::Heard(Box::new(listener)));
            }
        }
        out
    }

    /// What it is, among all lines and after a change of the plant.
    fn key(&self) -> Key {
        match self {
            Line::Asked(device) => ("", device.name.clone()),
            // another way to it is another connection
            Line::Heard(listener) => (listener.way.word(), listener.name.clone()),
        }
    }

    fn address(&self) -> Option<String> {
        match self {
            Line::Asked(device) => device.address.clone(),
            Line::Heard(listener) => Some(listener.address.clone()),
        }
    }

    fn into_work(self) -> Work {
        match self {
            Line::Asked(device) => Work::Ask(device.blocks),
            Line::Heard(listener) => Work::Listen(listener.into_wants()),
        }
    }
}

/// How a broker is listened to, or nothing for a device, and its name in the plant.
type Key = (&'static str, String);

/// What a thread reads and where it puts it.
struct Task {
    work: Work,
    store: Arc<Store>,
}

/// Asks a device by the clock until it is told to stop.
fn ask_on(
    mut device: Device,
    mut store: Arc<Store>,
    next: &Mutex<Option<Task>>,
    stop: &AtomicBool,
    load: &Load,
    period: Duration,
) {
    let begun = Instant::now();
    let mut turn: u32 = 0;
    while !stop.load(Ordering::Relaxed) {
        if let Some(task) = take(next) {
            store = task.store;
            if let Work::Ask(blocks) = task.work {
                device.blocks = blocks;
            }
        }
        device.scan(&store, stop);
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
}

/// Listens to a broker until it is told to stop.
fn hear_on(
    mut listener: Box<Listener>,
    mut store: Arc<Store>,
    next: &Mutex<Option<Task>>,
    stop: &AtomicBool,
) {
    while !stop.load(Ordering::Relaxed) {
        if let Some(task) = take(next) {
            store = task.store;
            if let Work::Listen(wants) = task.work {
                listener.expect(wants);
            }
        }
        listener.turn(&store);
    }
}

fn take(next: &Mutex<Option<Task>>) -> Option<Task> {
    next.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// The thread of one device or broker.
struct Worker {
    /// A changed plant for the next scan; the connection stays.
    next: Arc<Mutex<Option<Task>>>,
    address: Option<String>,
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

impl Worker {
    fn start(
        line: Line,
        store: &Arc<Store>,
        load: &Arc<Load>,
        period: Duration,
    ) -> io::Result<Worker> {
        let next: Arc<Mutex<Option<Task>>> = Arc::default();
        let stop: Arc<AtomicBool> = Arc::default();
        let address = line.address();
        let run = {
            let (next, stop) = (next.clone(), stop.clone());
            let (store, load) = (store.clone(), load.clone());
            move || match line {
                Line::Asked(device) => ask_on(device, store, &next, &stop, &load, period),
                Line::Heard(listener) => hear_on(listener, store, &next, &stop),
            }
        };
        Ok(Worker {
            next,
            address,
            stop,
            thread: std::thread::Builder::new().spawn(run)?,
        })
    }

    fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.thread().unpark();
    }
}

/// The running threads; dropping it stops them.
pub struct Collector {
    load: Arc<Load>,
    period: Duration,
    workers: BTreeMap<Key, Worker>,
    /// Told to stop, but perhaps still waiting for an answer.
    leaving: Vec<Worker>,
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
            period,
            workers: BTreeMap::new(),
            leaving: Vec::new(),
        };
        for line in Line::all(plant, others) {
            let name = line.key();
            let worker = Worker::start(line, store, &out.load, period)?;
            out.workers.insert(name, worker);
        }
        Ok(out)
    }

    /// Goes on with a changed plant. A device that stays keeps its connection and its rhythm.
    /// After an error everything is as it was. `ready` runs when nothing can fail any more and
    /// before the first thread is told.
    pub(crate) fn change(
        &mut self,
        plant: &Plant,
        others: &Addresses,
        store: &Arc<Store>,
        ready: impl FnOnce(),
    ) -> io::Result<()> {
        let mut fresh = BTreeMap::new();
        let mut stay = BTreeMap::new();
        for line in Line::all(plant, others) {
            let name = line.key();
            let old = self.workers.get(&name);
            if old.is_some_and(|w| w.address == line.address()) {
                stay.insert(name, line.into_work());
                continue;
            }
            match Worker::start(line, store, &self.load, self.period) {
                Ok(worker) => {
                    fresh.insert(name, worker);
                }
                Err(e) => {
                    self.leave(fresh.into_values());
                    return Err(e);
                }
            }
        }
        ready();
        for (name, worker) in std::mem::take(&mut self.workers) {
            match stay.remove(&name) {
                Some(work) => {
                    let store = store.clone();
                    let mut next = worker.next.lock().unwrap_or_else(PoisonError::into_inner);
                    *next = Some(Task { work, store });
                    drop(next);
                    self.workers.insert(name, worker);
                }
                None => self.leave(std::iter::once(worker)),
            }
        }
        self.workers.extend(fresh);
        Ok(())
    }

    fn leave(&mut self, workers: impl Iterator<Item = Worker>) {
        self.leaving.retain(|w| !w.thread.is_finished());
        for worker in workers {
            worker.stop();
            self.leaving.push(worker);
        }
    }

    pub fn load(&self) -> &Arc<Load> {
        &self.load
    }
}

impl Drop for Collector {
    fn drop(&mut self) {
        let workers = std::mem::take(&mut self.workers);
        self.leave(workers.into_values());
        for worker in self.leaving.drain(..) {
            // at the latest after one timeout; a panic there has nothing left to break
            let _ = worker.thread.join();
        }
    }
}
