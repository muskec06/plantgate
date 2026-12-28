// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Collector, alarms and history as one running thing.

use crate::alarms::{Change, Engine, Event, Refusal, Status, Subject};
use crate::collector::{Addresses, Collector, Load};
use crate::history::{History, restore};
use crate::store::{Reading, Store};
use crate::{Millis, now};
use plantgate_core::model::{Id, Plant};
use std::collections::VecDeque;
use std::fs::{File, TryLockError};
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

/// How often alarms are looked at; delays are kept to within this time.
const LOOK: Duration = Duration::from_millis(200);
/// Events in memory, for those who follow them.
const EVENTS: usize = 1000;

#[derive(Clone, Debug)]
pub struct Options {
    pub addresses: Addresses,
    /// Time between two scans of a device.
    pub period: Duration,
    /// Folder of the history; `None` keeps nothing.
    pub data: Option<PathBuf>,
    /// Days of history.
    pub keep: u32,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            addresses: Addresses::new(),
            period: Duration::from_secs(1),
            data: None,
            keep: 30,
        }
    }
}

/// What somebody does with an alarm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Acknowledge,
    Shelve { until: Millis },
    Unshelve,
}

struct Watched {
    engine: Engine,
    history: Option<History>,
    /// Why the last writing of the history failed.
    trouble: Option<String>,
    events: VecDeque<Event>,
    /// Number of all events so far; the last one in `events` has this number.
    count: u64,
}

impl Watched {
    fn record(&mut self, time: Millis, readings: &[Reading], events: Vec<Event>) {
        if let Some(history) = &mut self.history {
            // the plant is watched on, with a full disk too
            let result = history.append(time, readings, &self.engine, &events);
            self.trouble = result.err().map(|e| e.to_string());
        }
        self.count += events.len() as u64;
        self.events.extend(events);
        let extra = self.events.len().saturating_sub(EVENTS);
        self.events.drain(..extra);
    }
}

/// A plant that is being watched; dropping it stops all of it.
pub struct Runtime {
    plant: Arc<Plant>,
    store: Arc<Store>,
    collector: Collector,
    watched: Arc<Mutex<Watched>>,
    stop: Arc<AtomicBool>,
    watcher: Option<JoinHandle<()>>,
    data: Option<PathBuf>,
    /// Held as long as this runs, so that no second process writes to the folder.
    _lock: Option<File>,
}

fn lock(watched: &Mutex<Watched>) -> MutexGuard<'_, Watched> {
    watched.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Runtime {
    pub fn start(plant: Plant, options: &Options) -> io::Result<Runtime> {
        let plant = Arc::new(plant);
        let mut engine = Engine::new(&plant);
        let (mut history, mut held) = (None, None);
        if let Some(folder) = &options.data {
            std::fs::create_dir_all(folder)?;
            let file = File::create(folder.join("lock"))?;
            match file.try_lock() {
                Ok(()) => held = Some(file),
                Err(TryLockError::WouldBlock) => {
                    let text = "another plantgate process writes to this folder";
                    return Err(io::Error::new(io::ErrorKind::ResourceBusy, text));
                }
                Err(TryLockError::Error(e)) => return Err(e),
            }
            restore(folder, &plant, &mut engine)?;
            history = Some(History::open(folder, &plant, options.keep)?);
        }
        let store = Arc::new(Store::new(&plant));
        let watched = Arc::new(Mutex::new(Watched {
            engine,
            history,
            trouble: None,
            events: VecDeque::new(),
            count: 0,
        }));
        let stop = Arc::new(AtomicBool::new(false));
        let collector = Collector::start(&plant, &options.addresses, &store, options.period)?;
        let watcher = {
            let (store, watched, stop) = (store.clone(), watched.clone(), stop.clone());
            std::thread::Builder::new().spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let (version, readings) = store.snapshot();
                    // before the first scan there is nothing to say
                    if version > 0 {
                        let time = now();
                        let mut watched = lock(&watched);
                        let events = watched.engine.evaluate(&readings, time);
                        watched.record(time, &readings, events);
                    }
                    std::thread::park_timeout(LOOK);
                }
            })?
        };
        Ok(Runtime {
            plant,
            store,
            collector,
            watched,
            stop,
            watcher: Some(watcher),
            data: options.data.clone(),
            _lock: held,
        })
    }

    pub fn plant(&self) -> &Plant {
        &self.plant
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn load(&self) -> &Load {
        self.collector.load()
    }

    /// The folder of the history.
    pub fn data(&self) -> Option<&PathBuf> {
        self.data.as_ref()
    }

    /// Why the history could not be written the last time.
    pub fn trouble(&self) -> Option<String> {
        lock(&self.watched).trouble.clone()
    }

    /// The status of each alarm in the order of `Plant::alarms`, and the number of events that
    /// led to it.
    pub fn alarms(&self) -> (u64, Vec<Status>) {
        let watched = lock(&self.watched);
        (watched.count, watched.engine.status().to_vec())
    }

    /// Events after a number, with the new number. `None` when some of them are forgotten: ask
    /// for [`Runtime::alarms`] again.
    pub fn events(&self, after: u64) -> Option<(u64, Vec<Event>)> {
        let watched = lock(&self.watched);
        let missed = usize::try_from(watched.count.checked_sub(after)?).ok()?;
        let first = watched.events.len().checked_sub(missed)?;
        Some((
            watched.count,
            watched.events.range(first..).cloned().collect(),
        ))
    }

    /// Does something with an alarm, records it and tells everybody.
    pub fn act(&self, alarm: &Id, act: Act, by: &str) -> Result<Event, Refusal> {
        let time = now();
        let mut watched = lock(&self.watched);
        let event = match act {
            Act::Acknowledge => watched.engine.acknowledge(alarm, by, time),
            Act::Shelve { until } => watched.engine.shelve(alarm, until, by, time),
            Act::Unshelve => watched.engine.unshelve(alarm, by, time),
        }?;
        watched.record(time, &[], vec![event.clone()]);
        Ok(event)
    }

    /// Records who came, went or was refused.
    pub fn person(&self, name: &str, change: Change) {
        let time = now();
        let event = Event {
            time,
            subject: Subject::Person(name.to_string()),
            change,
            value: None,
            by: None,
        };
        lock(&self.watched).record(time, &[], vec![event]);
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(watcher) = self.watcher.take() {
            watcher.thread().unpark();
            // a panic in it has nothing left to break
            let _ = watcher.join();
        }
    }
}
