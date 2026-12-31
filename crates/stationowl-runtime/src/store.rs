// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The present value of every tag.

use crate::Millis;
use stationowl_core::model::{Id, Plant};
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    /// Never read.
    #[default]
    None,
    Good,
    /// The device answers but refuses this value or sends nonsense.
    Bad,
    /// The device or station does not answer.
    Offline,
}

impl Quality {
    pub fn word(self) -> &'static str {
        match self {
            Quality::None => "none",
            Quality::Good => "good",
            Quality::Bad => "bad",
            Quality::Offline => "offline",
        }
    }
}

impl fmt::Display for Quality {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.word())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// The last good raw value, whatever the quality is now; 0 before the first one.
    pub raw: f64,
    /// When that value was read, 0 before the first one.
    pub time: Millis,
    pub quality: Quality,
}

impl Reading {
    /// The value, if it can be trusted now.
    pub fn good(self) -> Option<f64> {
        (self.quality == Quality::Good).then_some(self.raw)
    }
}

#[derive(Debug, Default)]
struct Inner {
    readings: Vec<Reading>,
    /// The version at which each one last changed.
    changed: Vec<u64>,
    version: u64,
    /// The store that has taken over, and the place there of each tag that goes on.
    next: Option<(Arc<Store>, Vec<Option<usize>>)>,
}

/// All tags of a plant, by their position in `Plant::tags`.
#[derive(Debug)]
pub struct Store {
    ids: Vec<Id>,
    places: HashMap<Id, usize>,
    inner: Mutex<Inner>,
    news: Condvar,
}

impl Store {
    pub fn new(plant: &Plant) -> Store {
        let ids: Vec<Id> = plant.tags.iter().map(|t| t.id().clone()).collect();
        let count = ids.len();
        Store {
            places: ids.iter().cloned().zip(0..).collect(),
            ids,
            inner: Mutex::new(Inner {
                readings: vec![Reading::default(); count],
                changed: vec![0; count],
                version: 0,
                next: None,
            }),
            news: Condvar::new(),
        }
    }

    pub fn ids(&self) -> &[Id] {
        &self.ids
    }

    pub fn place(&self, tag: &Id) -> Option<usize> {
        self.places.get(tag).copied()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // every change below is complete before anything can panic
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes in results of a scan in one go: a value is good, an `Err` changes the quality only.
    pub fn write(&self, results: &[(usize, Result<f64, Quality>)], time: Millis) {
        let mut inner = self.lock();
        if let Some((next, places)) = &inner.next {
            // a scan that was under way when the plant changed is not lost
            let place = |place: usize| places.get(place).copied().flatten();
            let results = results.iter().filter_map(|(p, r)| Some((place(*p)?, *r)));
            let (next, results) = (next.clone(), results.collect::<Vec<_>>());
            drop(inner);
            return next.write(&results, time);
        }
        let version = inner.version + 1;
        let mut news = false;
        for (place, result) in results {
            let Some(old) = inner.readings.get(*place).copied() else {
                continue;
            };
            let new = match result {
                Ok(raw) => Reading {
                    raw: *raw,
                    time,
                    quality: Quality::Good,
                },
                Err(quality) => Reading {
                    quality: *quality,
                    ..old
                },
            };
            inner.readings[*place] = new;
            // a newer time alone is no news
            if (new.raw, new.quality) != (old.raw, old.quality) {
                inner.changed[*place] = version;
                news = true;
            }
        }
        if news {
            inner.version = version;
            drop(inner);
            self.news.notify_all();
        }
    }

    /// Gives the readings of the tags that go on to another store. What is written here from now
    /// on goes there; who reads here sees the last moment for ever.
    #[cfg_attr(
        target_family = "wasm",
        expect(dead_code, reason = "no collector there")
    )]
    pub(crate) fn hand_over(&self, next: &Arc<Store>, places: Vec<Option<usize>>) {
        let mut inner = self.lock();
        let mut there = next.lock();
        // never 0, which means that nothing was read yet
        there.version += inner.version;
        let version = there.version;
        for (reading, place) in inner.readings.iter().zip(&places) {
            if let Some(place) = *place {
                there.readings[place] = *reading;
                there.changed[place] = version;
            }
        }
        drop(there);
        inner.next = Some((next.clone(), places));
        drop(inner);
        self.news.notify_all();
    }

    /// All readings of one moment and its version.
    pub fn snapshot(&self) -> (u64, Vec<Reading>) {
        let inner = self.lock();
        (inner.version, inner.readings.clone())
    }

    pub fn get(&self, tag: &Id) -> Option<Reading> {
        let place = self.place(tag)?;
        self.lock().readings.get(place).copied()
    }

    /// What has changed after a version. Waits up to `wait` when nothing has.
    pub fn changes(&self, after: u64, wait: Duration) -> (u64, Vec<(usize, Reading)>) {
        let inner = self.lock();
        let (inner, _) = self
            .news
            .wait_timeout_while(inner, wait, |inner| inner.version <= after)
            .unwrap_or_else(PoisonError::into_inner);
        let changed = inner
            .changed
            .iter()
            .enumerate()
            .filter(|(_, v)| **v > after);
        (
            inner.version,
            changed.map(|(i, _)| (i, inner.readings[i])).collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stationowl_core::lang::{Files, compile};

    #[test]
    fn only_changes_are_news_and_a_bad_value_keeps_the_last_good_one() {
        let text = "unit A\n  measure power P1..P3\n";
        let plant = compile(&Files::single("t.plant", text)).plant.unwrap();
        let store = Store::new(&plant);
        let none = Duration::ZERO;
        assert_eq!(store.changes(0, none), (0, vec![]));
        store.write(&[(0, Ok(5.0)), (1, Ok(0.0)), (9, Ok(1.0))], 100);
        let (version, changes) = store.changes(0, none);
        assert_eq!(changes.iter().map(|c| c.0).collect::<Vec<_>>(), [0, 1]);
        store.write(&[(0, Ok(5.0))], 200);
        assert_eq!(store.changes(version, none), (version, vec![]));
        store.write(&[(0, Err(Quality::Offline))], 300);
        let (_, changes) = store.changes(version, none);
        let kept = Reading {
            raw: 5.0,
            time: 200,
            quality: Quality::Offline,
        };
        assert_eq!(changes, [(0, kept)]);
        assert_eq!(kept.good(), None);
        assert_eq!(store.snapshot().1[2], Reading::default());
        assert_eq!(store.get(&Id::parse("A/P1").unwrap()), Some(kept));
    }

    #[test]
    fn a_reader_waits_for_news() {
        let plant = compile(&Files::single("t.plant", "unit A\n  measure power P\n"))
            .plant
            .unwrap();
        let store = Store::new(&plant);
        std::thread::scope(|scope| {
            let reader = scope.spawn(|| store.changes(0, Duration::from_secs(10)));
            std::thread::sleep(Duration::from_millis(20));
            store.write(&[(0, Ok(1.0))], 1);
            assert_eq!(reader.join().unwrap().1.len(), 1);
        });
    }
}
