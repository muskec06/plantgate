// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The plant's field devices as register images, filled from the simulation.

use crate::Simulation;
use stationowl_core::model::{Command, Plant, Source, SourceKind};
use stationowl_modbus::{Area, Image, Stations, encode};

/// One device address of the plant and the values it answers for.
#[derive(Clone, Debug)]
pub struct Device {
    pub kind: SourceKind,
    /// As written in the plant: `10.0.0.5:502`.
    pub address: String,
    sources: Vec<(Area, u8, Source)>,
    commands: Vec<Command>,
}

impl Device {
    /// The devices of a plant in the order they are first written.
    pub fn all(plant: &Plant) -> Vec<Device> {
        let mut devices: Vec<Device> = Vec::new();
        for source in &plant.sources {
            // the language lets nothing else through
            let (Some(area), Ok(station)) = (
                Area::from_word(&source.address.area),
                u8::try_from(source.station),
            ) else {
                continue;
            };
            let same = |d: &&mut Device| d.kind == source.kind && d.address == source.device;
            let entry = (area, station, source.clone());
            match devices.iter_mut().find(same) {
                Some(device) => device.sources.push(entry),
                None => devices.push(Device {
                    kind: source.kind,
                    address: source.device.clone(),
                    sources: vec![entry],
                    commands: Vec::new(),
                }),
            }
        }
        for command in &plant.commands {
            let same = |d: &&mut Device| d.kind == command.kind && d.address == command.device;
            match devices.iter_mut().find(same) {
                Some(device) => device.commands.push(command.clone()),
                // it takes commands and tells nothing
                None => devices.push(Device {
                    kind: command.kind,
                    address: command.device.clone(),
                    sources: Vec::new(),
                    commands: vec![command.clone()],
                }),
            }
        }
        for device in &mut devices {
            // whole registers first: single bits are then set inside them
            device
                .sources
                .sort_by_key(|(_, _, s)| s.address.bit.is_some());
        }
        devices
    }

    /// How many values it holds.
    pub fn values(&self) -> usize {
        self.sources.len()
    }

    /// What it can be told to do.
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// The stations behind the address, lowest first.
    pub fn stations(&self) -> Vec<u8> {
        let mut stations: Vec<u8> = self
            .sources
            .iter()
            .map(|(_, station, _)| *station)
            .collect();
        stations.sort_unstable();
        stations.dedup();
        stations
    }

    /// Writes the present values into the images.
    pub fn fill(&self, simulation: &Simulation, stations: &mut Stations) {
        for (area, station, source) in &self.sources {
            let value = simulation.value(&source.tag).unwrap_or(0.0);
            let words = encode(
                value,
                source.value_type,
                source.order,
                source.scale,
                source.offset,
            );
            let image: &mut Image = stations.entry(*station).or_default();
            let Ok(number) = u16::try_from(source.address.number) else {
                continue;
            };
            match source.address.bit {
                Some(bit) => image.set_bit(*area, number, bit, words[0] != 0),
                None => image.set(*area, number, &words),
            }
        }
    }
}
