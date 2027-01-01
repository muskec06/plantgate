// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! `stationowl read`: every device once.

use crate::{count, usage, write};
use stationowl_core::lists::{Table, names};
use stationowl_core::model::{Plant, Register, Source, SourceKind, Tag, ValueType, WordOrder};
use stationowl_modbus::{bits, decode, registers};
use stationowl_mqtt::Trust;
use stationowl_runtime::{Addresses, PLAIN, Quality, ask, scan_once};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

/// The `--device A=B` options.
pub fn addresses(plant: &Plant, settings: &[(&str, &str)]) -> Result<Addresses, ExitCode> {
    let mut out = Addresses::new();
    for (_, value) in settings.iter().filter(|(key, _)| *key == "--device") {
        let Some((device, other)) = value.split_once('=') else {
            return Err(usage("'--device' looks like 10.0.0.5:502=127.0.0.1:5020"));
        };
        if !plant.sources.iter().any(|s| s.device == device) {
            return Err(usage(&format!("the plant has no device '{device}'")));
        }
        if let Some(near) = other.strip_prefix(PLAIN) {
            let tls = |s: &Source| s.device == device && s.kind == SourceKind::MqttTls;
            if !plant.sources.iter().any(tls) {
                return Err(usage(&format!(
                    "'{PLAIN}' is for a broker that the plant has with TLS"
                )));
            }
            let here = (near.parse::<SocketAddr>()).is_ok_and(|a| a.ip().is_loopback());
            if !here {
                return Err(usage(&format!(
                    "'{PLAIN}' leaves TLS out, so only 127.0.0.1:<port> may follow it"
                )));
            }
        }
        out.insert(device.to_string(), other.to_string());
    }
    if let Some((_, file)) = settings.iter().rev().find(|(key, _)| *key == "--authority") {
        // also where no broker needs it yet: the plant may be changed meanwhile
        Trust::file(Path::new(file)).map_err(|e| usage(&format!("--authority: {e}")))?;
        out.authority = Some(PathBuf::from(file));
    }
    Ok(out)
}

/// How long `read` listens to a broker. Nobody can ask it for a value.
const TOLD: Duration = Duration::from_secs(10);

/// Prints the values. Exit code 1 when not all of them are good.
pub fn read(plant: &Plant, settings: &[(&str, &str)], csv: bool, limit: usize) -> ExitCode {
    let others = match addresses(plant, settings) {
        Ok(others) => others,
        Err(code) => return code,
    };
    let (_, readings) = scan_once(plant, &others, TOLD).snapshot();
    let silent = plant.tags.iter().zip(&readings).filter(|(tag, reading)| {
        let told = |s: &Source| s.tag == *tag.id() && s.topic().is_some();
        reading.quality == Quality::None && plant.sources.iter().any(told)
    });
    let silent = silent.count();
    let good = readings
        .iter()
        .filter(|r| r.quality == Quality::Good)
        .count();
    let rows = plant.tags.iter().zip(&readings).map(|(tag, reading)| {
        let unit = match tag {
            Tag::Measure(m) => m.unit.to_string(),
            Tag::State(_) => String::new(),
        };
        let value = reading.good().map_or(String::new(), |raw| tag.show(raw));
        vec![
            tag.id().to_string(),
            value,
            unit,
            reading.quality.to_string(),
        ]
    });
    let table = Table {
        columns: names(&["tag", "value", "unit", "quality"]),
        rows: rows.collect(),
    };
    let text = if csv {
        table.to_csv()
    } else {
        table.to_text(limit)
    };
    let late = match silent {
        0 => String::new(),
        n => format!("; {n} not told within {} s", TOLD.as_secs()),
    };
    let mut summary = format!("{good} of {} good{late}\n", count(readings.len(), "value"));
    let outside = (plant.tags.iter().zip(&readings)).filter_map(|(tag, reading)| {
        let value = reading.good()?;
        let out = matches!(tag, Tag::Measure(m) if m.range.is_some()) && !fits(tag, value);
        out.then(|| tag.id().to_string())
    });
    let outside: Vec<String> = outside.collect();
    if !outside.is_empty() {
        summary += &format!(
            "outside the range: {} (type, order, scale, or a number that means 'no value': --raw)\n",
            outside.join(", ")
        );
    }
    let written = write(&text) && (csv || write(&summary));
    ExitCode::from(match written {
        true => u8::from(good < readings.len()),
        false => 2,
    })
}

/// Prints what the device sends for one tag, and what it would mean if it were encoded otherwise.
pub fn raw(plant: &Plant, settings: &[(&str, &str)], tag: &str) -> ExitCode {
    let others = match addresses(plant, settings) {
        Ok(others) => others,
        Err(code) => return code,
    };
    let Some(found) = plant.tags.iter().find(|t| t.id().to_string() == tag) else {
        return usage(&format!("the plant has no measure or state '{tag}'"));
    };
    let Some(source) = plant.sources.iter().find(|s| s.tag == *found.id()) else {
        return usage(&format!("{tag} has no source"));
    };
    let Some(register) = source.register() else {
        return usage(&format!("{tag} comes over MQTT; '--raw' shows registers"));
    };
    match ask(source, &others) {
        Ok(words) => ExitCode::from(if write(&meanings(found, source, register, &words)) {
            0
        } else {
            2
        }),
        Err(why) => {
            eprintln!("{}\n{why}", place(source, register));
            ExitCode::from(1)
        }
    }
}

fn place(source: &Source, register: &Register) -> String {
    let (kind, device, station) = (source.kind, &source.device, register.station);
    let (address, encoding) = (register.address.place(), register.encoding());
    format!(
        "{}: {kind} {device} station {station}, {address} {encoding}",
        source.tag
    )
}

/// The types of one, two and four registers.
const TYPES: [&[ValueType]; 3] = [
    &[ValueType::U16, ValueType::I16],
    &[ValueType::U32, ValueType::I32, ValueType::F32],
    &[ValueType::U64, ValueType::I64, ValueType::F64],
];

fn meanings(tag: &Tag, source: &Source, register: &Register, words: &[u16]) -> String {
    let mut out = format!("{}\n", place(source, register));
    let single_bit = matches!(register.address.area.as_str(), "coil" | "discrete");
    if single_bit || register.address.bit.is_some() {
        let held = words.first().copied().unwrap_or(0);
        let bit = register.address.bit.unwrap_or(0);
        let value = f64::from(held >> bit & 1) * source.scale + source.offset;
        if !single_bit {
            let set: Vec<_> = (0..16).filter(|b| held >> b & 1 == 1).collect();
            let set: Vec<String> = set.iter().map(ToString::to_string).collect();
            let set = if set.is_empty() {
                "none".to_string()
            } else {
                set.join(" ")
            };
            out += &format!("register {held:04X}, bits that are on: {set}\n");
        }
        return out + &format!("as written: {}\n", tag.show(value));
    }
    let hex: Vec<String> = words.iter().map(|w| format!("{w:04X}")).collect();
    out += &format!("registers {}\n", hex.join(" "));
    let fitting = |t: &&&[ValueType]| usize::from(registers(t[0])) == words.len();
    let types = TYPES.iter().find(fitting).copied().unwrap_or_default();
    let orders = if words.len() > 1 {
        WordOrder::ALL
    } else {
        &[WordOrder::Abcd]
    };
    let mut columns = vec!["order".to_string()];
    columns.extend(types.iter().map(ToString::to_string));
    let (mut rows, mut within) = (Vec::new(), Vec::new());
    for &order in orders {
        let mut row = vec![order.to_string()];
        for &kind in types {
            let raw = decode(words, kind, order, 1.0, 0.0).unwrap_or(f64::NAN);
            let value = raw * source.scale + source.offset;
            let shown = number(value);
            let written = (kind, order) == (register.value_type, register.order);
            row.push(if written { format!("[{shown}]") } else { shown });
            // what is almost nothing as a float is another type
            let float = matches!(kind, ValueType::F32 | ValueType::F64);
            let nothing = float && raw != 0.0 && raw.abs() < 1e-6;
            if fits(tag, value) && !nothing {
                within.push(match orders.len() {
                    1 => kind.to_string(),
                    _ => format!("{kind} {order}"),
                });
            }
        }
        rows.push(row);
    }
    out += &Table { columns, rows }.to_text(usize::MAX);
    let held = bits(words, register.order);
    let length = 4 * words.len();
    if types.iter().any(|&kind| {
        let raw = decode(words, kind, register.order, 1.0, 0.0);
        kind == register.value_type && raw.is_some_and(|raw| source.absent.contains(&raw))
    }) {
        return out + &format!("0x{held:0length$X} means 'no value' in this plant\n");
    }
    // the lowest and the highest number with a sign, and the highest one without
    let top = 1_u64 << (16 * words.len() - 1);
    if [top, top - 1, top | (top - 1)].contains(&held) {
        out += &format!(
            "0x{held:0length$X} often means 'no value': if the manual says so, write 'absent 0x{held:0length$X}'\n"
        );
    }
    let (unit, range) = match tag {
        Tag::Measure(m) => (
            format!(", in {}", m.unit),
            m.range
                .map(|(low, high)| format!("the range {low}..{high}")),
        ),
        Tag::State(s) => (
            String::new(),
            Some(format!("the {} states", s.values.len())),
        ),
    };
    out += &format!(
        "[ ] is as written; scale {} offset {}{unit}\n",
        source.scale, source.offset
    );
    if words.iter().all(|w| *w == 0) {
        return out
            + "every register is 0, which says nothing about type and order: ask again later\n";
    }
    match range {
        Some(range) if within.is_empty() => {
            out + &format!("nothing is in {range}: look at the address, the scale and the length\n")
        }
        Some(range) => out + &format!("in {range}: {}\n", within.join(", ")),
        None => out,
    }
}

fn fits(tag: &Tag, value: f64) -> bool {
    match tag {
        Tag::Measure(m) => m
            .range
            .is_some_and(|(low, high)| value >= low && value <= high),
        Tag::State(s) => value >= 0.0 && value < s.values.len() as f64 && value.fract() == 0.0,
    }
}

/// As many digits as help to compare with a display.
fn number(value: f64) -> String {
    let size = value.abs();
    if !value.is_finite() {
        "no number".to_string()
    } else if size != 0.0 && !(0.001..1e15).contains(&size) {
        format!("{value:.3e}")
    } else {
        let text = format!("{value:.3}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}
