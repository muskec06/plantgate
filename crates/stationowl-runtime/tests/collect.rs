// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The collector against the simulated devices of the examples and against broken ones.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Id, Plant};
use stationowl_modbus::{Area, Image, Server, Stations};
use stationowl_runtime::{Addresses, Collector, Quality, Store, scan_once};
use stationowl_sim::{Device, Simulation};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

fn example(name: &str) -> Plant {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    compile(&Files::load(&folder).unwrap()).plant.unwrap()
}

fn id(text: &str) -> Id {
    Id::parse(text).unwrap()
}

/// Waits until something is true, for at most ten seconds.
fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let begun = Instant::now();
    while !ready() {
        assert!(
            begun.elapsed() < Duration::from_secs(10),
            "{what} did not happen"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn every_tag_of_the_examples_is_read() {
    for name in ["hydraulic-unit", "pump-station", "solar-small"] {
        let plant = example(name);
        let mut simulation = Simulation::new(&plant);
        simulation.run(200.0);
        let mut others = Addresses::new();
        let mut servers = Vec::new();
        for device in Device::all(&plant) {
            let mut stations = Stations::new();
            device.fill(&simulation, &mut stations);
            let server = Server::start("127.0.0.1:0", stations).unwrap();
            others.insert(device.address.clone(), server.address().to_string());
            servers.push(server);
        }
        let store = scan_once(&plant, &others, Duration::ZERO);
        for source in &plant.sources {
            let reading = store.get(&source.tag).unwrap();
            assert_eq!(reading.quality, Quality::Good, "{}", source.tag);
            let expected = simulation.value(&source.tag).unwrap();
            let close = (reading.raw - expected).abs() <= source.scale.abs() / 2.0 + 1e-9;
            assert!(
                close,
                "{}: {} instead of {expected}",
                source.tag, reading.raw
            );
        }
        assert_eq!(plant.sources.len(), plant.tags.len());
    }
}

const TEXT: &str = "
unit A
  measure power P1..P4
  state S
source modbus tcp \"one:502\" station 1
  A/P1..A/P3 input 0 u16
source modbus tcp \"one:502\" station 2
  A/P4 input 0 u16
  A/S input 1 u16
";

fn image(values: &[u16]) -> Image {
    let mut image = Image::default();
    image.set(Area::Input, 0, values);
    image
}

#[test]
fn a_wrong_address_or_value_harms_only_its_own_tag() {
    let plant = compile(&Files::single("t.plant", TEXT)).plant.unwrap();
    let mut first = image(&[1]);
    first.set(Area::Input, 2, &[3]);
    let stations = Stations::from([(1, first), (2, image(&[4, 9]))]);
    let server = Server::start("127.0.0.1:0", stations).unwrap();
    let others = Addresses::from([("one:502".to_string(), server.address().to_string())]);
    let store = scan_once(&plant, &others, Duration::ZERO);
    let read = |tag: &str| {
        let reading = store.get(&id(tag)).unwrap();
        (reading.raw, reading.quality)
    };
    assert_eq!(read("A/P1"), (1.0, Quality::Good));
    assert_eq!(read("A/P2"), (0.0, Quality::Bad));
    assert_eq!(read("A/P3"), (3.0, Quality::Good));
    assert_eq!(read("A/P4"), (4.0, Quality::Good));
    // the state has two values and the device says 9
    assert_eq!(read("A/S"), (0.0, Quality::Bad));
}

#[test]
fn a_missing_station_leaves_the_others_alone() {
    let plant = compile(&Files::single("t.plant", TEXT)).plant.unwrap();
    let server = Server::start("127.0.0.1:0", Stations::from([(2, image(&[4, 1]))])).unwrap();
    let others = Addresses::from([("one:502".to_string(), server.address().to_string())]);
    let store = scan_once(&plant, &others, Duration::ZERO);
    assert_eq!(store.get(&id("A/P1")).unwrap().quality, Quality::Offline);
    assert_eq!(store.get(&id("A/S")).unwrap().good(), Some(1.0));
}

#[test]
fn a_device_that_dies_and_comes_back() {
    let plant = compile(&Files::single("t.plant", TEXT)).plant.unwrap();
    let stations = |value: u16| Stations::from([(1, image(&[value, 2, 3])), (2, image(&[4, 1]))]);
    let server = Server::start("127.0.0.1:0", stations(1)).unwrap();
    let address = server.address();
    let others = Addresses::from([("one:502".to_string(), address.to_string())]);
    let store = Arc::new(Store::new(&plant));
    let period = Duration::from_millis(50);
    let collector = Collector::start(&plant, &others, &store, period).unwrap();
    let good = || {
        store
            .snapshot()
            .1
            .iter()
            .filter(|r| r.quality == Quality::Good)
            .count()
    };
    until("the first scan", || good() == 5);
    server.update(|s| s.get_mut(&1).unwrap().set(Area::Input, 0, &[7]));
    until("a new value", || store.get(&id("A/P1")).unwrap().raw == 7.0);

    drop(server);
    until("offline", || {
        store
            .snapshot()
            .1
            .iter()
            .all(|r| r.quality == Quality::Offline)
    });
    // the last good value stays visible
    assert_eq!(store.get(&id("A/P1")).unwrap().raw, 7.0);

    let _server = Server::start(address, stations(8)).unwrap();
    until("good again", || good() == 5);
    assert_eq!(store.get(&id("A/P1")).unwrap().raw, 8.0);
    assert!(collector.load().scans.load(Ordering::Relaxed) > 5);
    let begun = Instant::now();
    drop(collector);
    assert!(begun.elapsed() < Duration::from_secs(1));
}
