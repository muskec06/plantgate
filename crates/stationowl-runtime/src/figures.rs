// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! What a day was like, from the history.

use crate::Millis;
use crate::alarms::{AlarmState, Change};
use crate::chain::{DAYS, files, records};
use crate::date::{DAY, day};
use crate::history::LONGEST;
use crate::record::{Name, Record};
use crate::store::Quality;
use stationowl_core::model::{Plant, Tag};
use stationowl_figures::{Figures, Kind, Watch};
use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Every value is written again after [`LONGEST`]. When nothing at all comes for longer than this,
/// nobody was looking.
pub(crate) const SILENT: Millis = LONGEST + 60_000;

/// Whether somebody was looking between two records: the last one and the file of which day it is in,
/// and the next one, which may begin a file. A server that goes on writes the first file of the
/// next day; everything else is a new beginning.
pub(crate) fn goes_on(
    (then, of): (Millis, &str),
    begins: bool,
    period: &str,
    time: Millis,
) -> bool {
    let next = !begins || (day(then + SILENT) == period && of != period);
    next && time - then <= SILENT
}

/// The times between these moments, which go up: one less than there are moments. A tag that the
/// plant does not have is left out, because the history does not tell what it was.
pub fn read(folder: &Path, plant: &Plant, moments: &[Millis]) -> io::Result<Vec<Figures>> {
    let names = names(plant);
    read_with(folder, &names, moments, &AtomicBool::new(false))
}

/// What the tags and the alarms of a plant are called.
pub(crate) fn names(plant: &Plant) -> Names {
    let tag = |tag: &Tag| {
        let label = tag.label().to_string();
        let name = match tag {
            Tag::Measure(m) => Name::Measure(label, m.unit.to_string()),
            Tag::State(s) => Name::State(label, s.values.clone()),
        };
        (tag.id().to_string(), name)
    };
    let alarms = plant.alarms.iter();
    let alarms = alarms.map(|a| {
        let name = Name::Alarm(a.text.clone(), a.priority.to_string());
        (a.id.to_string(), name)
    });
    plant.tags.iter().map(tag).chain(alarms).collect()
}

/// By the id. No tag has the id of an alarm.
pub(crate) type Names = BTreeMap<String, Name>;

/// Of the tags with these names. `stop` ends it at once; what it gives then is of no use.
pub(crate) fn read_with(
    folder: &Path,
    names: &Names,
    moments: &[Millis],
    stop: &AtomicBool,
) -> io::Result<Vec<Figures>> {
    let (Some(first), Some(end)) = (moments.first(), moments.last()) else {
        return Ok(Vec::new());
    };
    let kind = |id: &str| match names.get(id)? {
        Name::Measure(..) => Some(Kind::Measure),
        Name::State(..) => Some(Kind::State),
        Name::Alarm(..) => None,
    };
    // what was there when the first one began stands in the file before
    let mut watch = Watch::new(first - DAY);
    let mut out = Vec::new();
    let mut cuts = moments.iter().copied().peekable();
    // when something was written for the last time, and into the file of which day
    let mut last: Option<(Millis, String)> = None;
    let (oldest, newest) = (day(first - DAY), day(*end));
    for (period, _, path) in files(folder, DAYS)? {
        if period < oldest || period > newest {
            continue;
        }
        let mut tags = None;
        for record in records(&path)? {
            if stop.load(Ordering::Relaxed) {
                return Ok(Vec::new());
            }
            let time = match &record {
                Record::Tags(all) => {
                    tags = Some(all.clone());
                    continue;
                }
                Record::Values(time, _) | Record::Alarms(time, _) => *time,
                Record::Event { time, .. } => *time,
                _ => continue,
            };
            let begins = tags.is_some();
            let goes_on = |(then, of): &(Millis, String)| {
                goes_on((*then, of.as_str()), begins, &period, time)
            };
            let goes_on = last.as_ref().is_some_and(goes_on);
            if let Some((then, _)) = last.as_ref().filter(|_| !goes_on) {
                watch.stop(*then);
            }
            while let Some(cut) = cuts.next_if(|cut| *cut <= time) {
                out.push(watch.cut(cut));
            }
            if cuts.peek().is_none() {
                break;
            }
            last = Some((time, period.clone()));
            if let Some(tags) = tags.take() {
                if !goes_on {
                    watch.start(time);
                }
                let tags = tags.iter().map(|t| (&**t, kind(t)));
                watch.tags(time, tags);
            }
            tell(&mut watch, time, &record);
        }
    }
    // after the last record nobody knows
    if let Some((then, _)) = last.filter(|_| cuts.peek().is_some()) {
        watch.stop(then);
    }
    out.extend(cuts.map(|cut| watch.cut(cut)));
    // the time before the first moment
    out.remove(0);
    Ok(out)
}

fn tell(watch: &mut Watch, time: Millis, record: &Record) {
    match record {
        Record::Values(_, values) => {
            for (place, raw, quality) in values {
                let value = (*quality == Quality::Good).then_some(*raw);
                watch.value(time, *place as usize, value);
            }
        }
        Record::Alarms(_, all) => watch.alarms(
            time,
            all.iter().map(|(id, state, since, _)| {
                let on = matches!(state, AlarmState::Active | AlarmState::Acknowledged);
                let waits = matches!(state, AlarmState::Active | AlarmState::Returned);
                (&**id, on, waits.then_some(*since))
            }),
        ),
        Record::Event {
            subject, change, ..
        } => match change {
            Change::Raised => watch.raised(time, subject),
            Change::Returned => watch.returned(time, subject),
            Change::Acknowledged => watch.acknowledged(time, subject),
            Change::Removed => watch.removed(time, subject),
            Change::Lost => watch.lost(time, subject),
            Change::Found => watch.found(time, subject),
            _ => {}
        },
        _ => {}
    }
}
