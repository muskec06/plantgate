// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl past`: the plant at a moment that is over.

use crate::{count, list, print, usage};
use stationowl_core::lists::{Table, names};
use stationowl_core::model::calendar::Clock;
use stationowl_core::model::{Alarm, Plant, Tag};
use stationowl_runtime::energy::{Trouble, moment};
use stationowl_runtime::past::{Moment, Past};
use stationowl_runtime::{Millis, Quality, Status, date, history, now};
use std::path::Path;
use std::process::ExitCode;

pub fn past(
    plant: &Plant,
    ids: Option<&str>,
    settings: &[(&str, &str)],
    (alarms, csv): (bool, bool),
    limit: usize,
) -> ExitCode {
    let setting = |key: &str| {
        let found = settings.iter().rev().find(|(k, _)| *k == key);
        found.map(|(_, value)| *value)
    };
    let Some(folder) = setting("--data") else {
        return usage("'past' needs the folder of a server: --data <folder>");
    };
    let data = Path::new(folder);
    if !data.is_dir() {
        return usage(&format!("there is no folder '{folder}'"));
    }
    let Some(at) = setting("--at") else {
        return usage("'past' needs a time at the plant: --at 2027-01-02T06:00");
    };
    let ids: Vec<&str> = ids.map_or(Vec::new(), |ids| ids.split(',').collect());
    let under = |id: &str, of: &str| {
        let rest = id.strip_prefix(of);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    // a tag belongs to its equipment, whatever its own id is
    let is = |tag: &Tag, of: &str| under(tag.id().as_str(), of) || under(tag.owner().as_str(), of);
    if let Some(none) = ids.iter().find(|of| !plant.tags.iter().any(|t| is(t, of))) {
        return usage(&format!(
            "'{none}' has no values; 'stationowl tags' lists them"
        ));
    }
    let wanted = |tag: &Tag| ids.is_empty() || ids.iter().any(|of| is(tag, of));
    let clock = plant.clock.unwrap_or_default();
    let found = moment(plant, at).and_then(|time| {
        if time > now() {
            return Err(Trouble::Question(format!("'{at}' is not over yet")));
        }
        let past = Past::open(data, plant, time).map_err(Trouble::Disk)?;
        past.map(|past| past.moment())
            .map_or_else(|| Err(nothing(data, clock)), Ok)
    });
    let moment = match found {
        Ok(moment) => moment,
        Err(Trouble::Question(text)) => return usage(&text),
        Err(Trouble::Disk(e)) => return usage(&format!("{folder}: {e}")),
    };
    let values = values(plant, &moment, wanted);
    let on = on(plant, &moment, clock, wanted);
    if csv {
        return list(if alarms { &on } else { &values }, true, limit);
    }
    let mut out = head(&moment, clock);
    if on.rows.is_empty() {
        let none = if moment.seen {
            "no alarm was on"
        } else {
            "no alarm was on before"
        };
        out.push_str(&format!("{none}\n"));
    } else {
        out.push_str(&format!("\n{}", on.to_text(limit)));
    }
    if !alarms {
        out.push_str(&format!("\n{}", values.to_text(limit)));
    }
    print(&out)
}

fn nothing(data: &Path, clock: Clock) -> Trouble {
    match history::begin(data) {
        Ok(Some(first)) => Trouble::Question(format!(
            "nothing is recorded of that time; the first record is of {}",
            local(clock, first)
        )),
        Ok(None) => Trouble::Question("nothing is recorded there".to_string()),
        Err(e) => Trouble::Disk(e),
    }
}

/// `2027-01-02 06:00:00`, as a clock at the plant shows it.
fn local(clock: Clock, time: Millis) -> String {
    let text = date::iso(time + clock.ahead(time) * 60_000);
    text[..19].replace('T', " ")
}

fn head(moment: &Moment, clock: Clock) -> String {
    let mut out = format!("{} at the plant\n", local(clock, moment.time));
    if !moment.seen {
        let last = local(clock, moment.last);
        out.push_str(&format!(
            "nobody was looking: what follows is what was known before, at {last}\n"
        ));
    }
    if moment.missing > 0 {
        let tags = count(moment.missing, "value");
        out.push_str(&format!(
            "the plant was another one: {tags} of today not recorded\n"
        ));
    }
    if moment.others > 0 {
        let tags = count(moment.others, "value");
        out.push_str(&format!(
            "the plant was another one: {tags} recorded that it no longer has\n"
        ));
    }
    out
}

fn values(plant: &Plant, moment: &Moment, wanted: impl Fn(&Tag) -> bool) -> Table {
    let all = plant.tags.iter().zip(&moment.readings);
    let rows = all.filter(|(tag, _)| wanted(tag)).map(|(tag, reading)| {
        let unit = match tag {
            Tag::Measure(m) => m.unit.to_string(),
            Tag::State(_) => String::new(),
        };
        // of a device that does not answer nobody knows it
        let known =
            reading.good().is_some() || reading.quality == Quality::None && reading.time != 0;
        let value = match known {
            true => tag.show(reading.raw),
            false => String::new(),
        };
        let quality = match moment.seen {
            true => reading.quality.word(),
            false => "unseen",
        };
        vec![
            tag.id().to_string(),
            value,
            unit,
            quality.to_string(),
            tag.label().to_string(),
        ]
    });
    Table {
        columns: names(&["tag", "value", "unit", "quality", "label"]),
        rows: rows.collect(),
    }
}

fn on(plant: &Plant, moment: &Moment, clock: Clock, wanted: impl Fn(&Tag) -> bool) -> Table {
    let tag = |alarm: &Alarm| plant.tags.iter().find(|t| *t.id() == alarm.tag);
    let all = (plant.alarms.iter().zip(&moment.alarms).enumerate())
        .filter(|(i, (alarm, _))| moment.stands(*i) && tag(alarm).is_some_and(&wanted));
    let row = |(_, (alarm, status)): (usize, (&Alarm, &Status))| {
        let shelved = status.shelved_until;
        vec![
            alarm.id.to_string(),
            status.state.word().to_string(),
            local(clock, status.since),
            shelved.map_or(String::new(), |until| local(clock, until)),
            alarm.priority.to_string(),
            alarm.text.clone(),
        ]
    };
    Table {
        columns: names(&[
            "alarm",
            "state",
            "since",
            "shelved_until",
            "priority",
            "text",
        ]),
        rows: all.map(row).collect(),
    }
}
