// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Every tag of every example, read over Modbus TCP, is what the simulation says.

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Plant, Source, ValueType};
use stationowl_modbus::{Area, Client, Request, Response, Server, Stations, decode, registers};
use stationowl_sim::{Device, Simulation};
use std::path::Path;
use std::time::Duration;

fn example(name: &str) -> Plant {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    compile(&Files::load(&folder).unwrap()).plant.unwrap()
}

/// Reads one source the way a collector would, from its address in the plant alone.
fn read(client: &mut Client, source: &Source) -> f64 {
    let register = source.register().unwrap();
    let request = Request {
        area: Area::from_word(&register.address.area).unwrap(),
        start: register.address.number as u16,
        count: registers(register.value_type),
    };
    let Response(mut words) = client.read(register.station as u8, request).unwrap();
    if let Some(bit) = register.address.bit {
        words[0] = words[0] >> bit & 1;
    }
    decode(
        &words,
        register.value_type,
        register.order,
        source.scale,
        source.offset,
    )
    .unwrap()
}

#[test]
fn every_tag_reads_back() {
    for name in ["hydraulic-unit", "pump-station", "solar-small"] {
        let plant = example(name);
        let mut simulation = Simulation::new(&plant);
        simulation.run(200.0);
        let mut seen = 0;
        for device in Device::all(&plant) {
            let mut stations = Stations::new();
            device.fill(&simulation, &mut stations);
            let server = Server::start("127.0.0.1:0", stations).unwrap();
            let wait = Duration::from_secs(5);
            let mut client = Client::connect(server.address(), wait).unwrap();
            for source in plant.sources.iter().filter(|s| s.device == device.address) {
                let (got, expected) = (
                    read(&mut client, source),
                    simulation.value(&source.tag).unwrap(),
                );
                let resolution = match source.register().unwrap().value_type {
                    ValueType::F32 => expected.abs() * 1e-6,
                    _ => source.scale.abs() / 2.0 + 1e-9,
                };
                let close = (got - expected).abs() <= resolution;
                assert!(close, "{}: read {got}, simulated {expected}", source.tag);
                seen += 1;
            }
        }
        assert_eq!(seen, plant.tags.len(), "{name}");
    }
}

#[test]
fn bits_and_words_share_a_register() {
    let text = "
unit A medium oil
  tank T
  pump P from T to T2
  tank T2
  valve V from T2 to T
  state MODE on A values manual, automatic
  state RUN on P
  state OPEN on V
  source modbus rtu \"/dev/ttyS1\" station 7
    MODE holding 4 u16
    RUN holding 4 bit 3
    OPEN holding 4 bit 9
";
    let plant = compile(&Files::single("t.plant", text)).plant.unwrap();
    let devices = Device::all(&plant);
    assert_eq!(devices.len(), 1);
    assert_eq!((devices[0].values(), devices[0].stations()), (3, vec![7]));
    let mut stations = Stations::new();
    devices[0].fill(&Simulation::new(&plant), &mut stations);
    let request = Request {
        area: Area::Holding,
        start: 4,
        count: 1,
    };
    assert_eq!(
        stations[&7].read(request),
        Ok(Response(vec![1 << 3 | 1 << 9]))
    );
}
