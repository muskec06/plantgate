// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Collector, alarms and history as one running thing.

use crate::alarms::{Change, Engine, Event, Refusal, Status, Subject};
use crate::collector::{Addresses, Collector, Load};
use crate::days::Days;
use crate::energy::Ledger;
use crate::history::{History, restore};
use crate::services::Shelf;
use crate::store::{Reading, Store};
use crate::{Millis, now};
use stationowl_core::model::{Id, Plant, Source, Tag};
use std::collections::{HashMap, VecDeque};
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
    /// How much faster than the clock simulated devices run.
    pub speed: u32,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            addresses: Addresses::new(),
            period: Duration::from_secs(1),
            data: None,
            keep: 30,
            speed: 1,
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
    ledger: Option<Ledger>,
    days: Option<Days>,
    /// Why the last writing of the history failed.
    trouble: Option<String>,
    /// The same of the amounts of energy.
    unkept: Option<String>,
    /// The same of the days that are over.
    unclosed: Option<String>,
    events: VecDeque<Event>,
    /// Number of all events so far; the last one in `events` has this number.
    count: u64,
}

impl Watched {
    fn count_energy(&mut self, time: Millis, readings: &[Reading]) {
        if let Some(ledger) = &mut self.ledger
            && let Some(result) = ledger.look(time, readings)
        {
            self.unkept = result.err().map(|e| e.to_string());
        }
    }

    fn close_days(&mut self, time: Millis) {
        let Some(days) = &mut self.days else {
            return;
        };
        if let Some(result) = days.look(time) {
            self.unclosed = result.err().map(|e| e.to_string());
        }
        if let Some(history) = &mut self.history {
            history.hold(days.needs());
        }
    }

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

/// What stays when the plant is changed.
struct Kept {
    collector: Mutex<Collector>,
    load: Arc<Load>,
    data: Option<PathBuf>,
    /// Held as long as this runs, so that no second process writes to the folder.
    _lock: Option<File>,
}

/// A plant that is being watched; dropping it stops all of it, unless another one goes on.
pub struct Runtime {
    plant: Arc<Plant>,
    store: Arc<Store>,
    watched: Arc<Mutex<Watched>>,
    stop: Arc<AtomicBool>,
    watcher: Option<JoinHandle<()>>,
    kept: Arc<Kept>,
    shelf: Shelf,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Runtime {
    pub fn start(plant: Plant, options: &Options) -> io::Result<Runtime> {
        let mut engine = Engine::new(&plant);
        let (mut history, mut ledger, mut held) = (None, None, None);
        let mut days = None;
        if let Some(folder) = &options.data {
            std::fs::create_dir_all(folder)?;
            let file = File::create(folder.join("lock"))?;
            match file.try_lock() {
                Ok(()) => held = Some(file),
                Err(TryLockError::WouldBlock) => {
                    let text = "another stationowl process writes to this folder";
                    return Err(io::Error::new(io::ErrorKind::ResourceBusy, text));
                }
                Err(TryLockError::Error(e)) => return Err(e),
            }
            stationowl_revisions::format::mark(folder)?;
            restore(folder, &plant, &mut engine)?;
            history = Some(History::open(folder, &plant, options.keep)?);
            days = Some(Days::open(folder, &plant)?);
            ledger = Some(Ledger::open(folder, &plant, options.speed, now())?);
        }
        let store = Arc::new(Store::new(&plant));
        let collector = Collector::start(&plant, &options.addresses, &store, options.period)?;
        let kept = Kept {
            load: collector.load().clone(),
            collector: Mutex::new(collector),
            data: options.data.clone(),
            _lock: held,
        };
        let watched = Watched {
            engine,
            history,
            ledger,
            days,
            trouble: None,
            unkept: None,
            unclosed: None,
            events: VecDeque::new(),
            count: 0,
        };
        let mut out = Runtime::new(plant, store, watched, Arc::new(kept));
        out.watch()?;
        Ok(out)
    }

    fn new(plant: Plant, store: Arc<Store>, watched: Watched, kept: Arc<Kept>) -> Runtime {
        Runtime {
            plant: Arc::new(plant),
            store,
            watched: Arc::new(Mutex::new(watched)),
            stop: Arc::default(),
            watcher: None,
            kept,
            shelf: Shelf::default(),
        }
    }

    /// Starts to look at the alarms.
    fn watch(&mut self) -> io::Result<()> {
        let (store, watched, stop) = (self.store.clone(), self.watched.clone(), self.stop.clone());
        let look = move || {
            while !stop.load(Ordering::Relaxed) {
                {
                    let mut watched = lock(&watched);
                    // before the first scan there is nothing to say, and after the last look
                    // another runtime goes on
                    let (version, readings) = store.snapshot();
                    if version > 0 && !stop.load(Ordering::Relaxed) {
                        let time = now();
                        let events = watched.engine.evaluate(&readings, time);
                        // before the files of days that are not kept are deleted
                        watched.close_days(time);
                        watched.record(time, &readings, events);
                        watched.count_energy(time, &readings);
                    }
                }
                std::thread::park_timeout(LOOK);
            }
        };
        self.watcher = Some(std::thread::Builder::new().spawn(look)?);
        Ok(())
    }

    /// Goes on with a changed plant. Tags that are read in the same way keep their value, alarms
    /// their state, devices their connection. After an error this one goes on as before;
    /// otherwise it is over: it tells what it knew last and records nothing any more.
    pub fn change(
        &self,
        plant: Plant,
        addresses: &Addresses,
        by: &str,
        revision: u32,
    ) -> io::Result<Runtime> {
        let kept = &self.kept;
        let store = Arc::new(Store::new(&plant));
        let places = places(&self.plant, &plant);
        let mut collector = lock(&kept.collector);
        // nobody looks at the alarms, acts on them or records until this is over
        let mut watched = lock(&self.watched);
        if self.is_over() {
            return Err(io::Error::other("another plant runs already"));
        }
        let time = now();
        let next = Watched {
            engine: watched.engine.go_on(&plant),
            history: None,
            ledger: None,
            days: None,
            trouble: None,
            unkept: None,
            unclosed: None,
            events: VecDeque::new(),
            // one more than there are events, so that everybody asks for all alarms again
            count: watched.count + 1,
        };
        let mut out = Runtime::new(plant, store.clone(), next, kept.clone());
        // it waits until its alarms are let go below
        let there = out.watched.clone();
        let mut next = lock(&there);
        out.watch()?;
        let ready = || self.store.hand_over(&store, places);
        if let Err(e) = collector.change(&out.plant, addresses, &store, ready) {
            out.stop.store(true, Ordering::Relaxed);
            drop(next);
            return Err(e);
        }
        self.stop.store(true, Ordering::Relaxed);
        let missed = watched.engine.missed(&out.plant, time);
        watched.record(time, &[], missed);
        next.history = watched.history.take().map(|h| h.go_on(&out.plant));
        next.days = watched.days.take().map(|mut days| {
            days.go_on(&out.plant);
            days
        });
        if let Some(ledger) = watched.ledger.take() {
            let (ledger, done) = ledger.go_on(&out.plant, time);
            next.ledger = Some(ledger);
            next.unkept = done.err().map(|e| e.to_string());
        }
        let applied = Event {
            time,
            subject: Subject::Person(by.to_string()),
            change: Change::Applied,
            value: Some(f64::from(revision)),
            by: None,
        };
        let (version, readings) = store.snapshot();
        let known = if version > 0 { &readings[..] } else { &[] };
        next.record(time, known, vec![applied]);
        drop(next);
        Ok(out)
    }

    /// Whether another plant goes on instead.
    pub fn is_over(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn plant(&self) -> &Plant {
        &self.plant
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn load(&self) -> &Load {
        &self.kept.load
    }

    /// The folder of the history.
    pub fn data(&self) -> Option<&PathBuf> {
        self.kept.data.as_ref()
    }

    /// Why the history could not be written the last time.
    pub fn trouble(&self) -> Option<String> {
        let watched = lock(&self.watched);
        let all = [&watched.trouble, &watched.unkept, &watched.unclosed];
        all.into_iter().flatten().next().cloned()
    }

    /// Writes what the meters counted until now, so that a report has it.
    pub fn save_energy(&self) {
        let time = now();
        let mut watched = lock(&self.watched);
        // the last one that is over has written it already
        if !self.is_over()
            && let Some(ledger) = &mut watched.ledger
            && let Some(result) = ledger.refresh(time)
        {
            watched.unkept = result.err().map(|e| e.to_string());
        }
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

    pub(crate) fn shelf(&self) -> &Shelf {
        &self.shelf
    }

    pub(crate) fn service_event(&self, id: &str, change: Change, number: usize, by: &str) {
        let time = now();
        let event = Event {
            time,
            subject: Subject::Service(id.to_string()),
            change,
            value: Some(number as f64),
            by: Some(by.to_string()),
        };
        lock(&self.watched).record(time, &[], vec![event]);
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

/// Where each tag of a plant is in another one, if it is measured and read in the same way there.
fn places(old: &Plant, new: &Plant) -> Vec<Option<usize>> {
    let sources = |plant: &Plant| -> HashMap<Id, Source> {
        let all = plant.sources.iter();
        all.map(|s| (s.tag.clone(), s.clone())).collect()
    };
    let (before, after) = (sources(old), sources(new));
    let places: HashMap<&Id, usize> = new.tags.iter().map(Tag::id).zip(0..).collect();
    let same = |a: &Tag, b: &Tag| match (a, b) {
        (Tag::Measure(a), Tag::Measure(b)) => a.unit == b.unit,
        (Tag::State(a), Tag::State(b)) => a.values == b.values,
        _ => false,
    };
    let place = |tag: &Tag| {
        let place = *places.get(tag.id())?;
        let goes_on = same(tag, &new.tags[place]) && before.get(tag.id()) == after.get(tag.id());
        goes_on.then_some(place)
    };
    old.tags.iter().map(place).collect()
}

impl Drop for Runtime {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(watcher) = self.watcher.take() {
            watcher.thread().unpark();
            // a panic in it has nothing left to break
            let _ = watcher.join();
            // nobody is told about an error any more; the next one counts from the last good state
            let mut watched = lock(&self.watched);
            watched.days = None;
            if let Some(ledger) = &mut watched.ledger {
                let _ = ledger.save(now());
            }
        }
    }
}
