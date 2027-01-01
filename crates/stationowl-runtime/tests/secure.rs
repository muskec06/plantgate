// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The collector listens to a broker with TLS, and only to the one that the plant means.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

#[path = "../../stationowl-mqtt/tests/tls/mod.rs"]
#[expect(dead_code, reason = "how a connection ends is tested there")]
mod tls;

use rustls::version::{TLS12, TLS13};
use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Id, Plant};
use stationowl_mqtt::Broker;
use stationowl_runtime::{Addresses, Options, Quality, Reading, Runtime, Store, scan_once};
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tls::{File, Front, authority, front, ours, shown};

const NAME: &str = "broker.example:8883";
const SHORT: Duration = Duration::from_millis(700);

fn plant(how: &str) -> Plant {
    let text = format!(
        "unit A\n  measure power P\n  source {how} \"{NAME}\"\n    P topic \"p\" retained stale 60 s\n"
    );
    compile(&Files::single("t.plant", &text)).plant.unwrap()
}

fn broker() -> Broker {
    let broker = Broker::start(0, None).unwrap();
    broker.publish("p", b"7", true);
    broker
}

fn secure(broker: &Broker, names: &[&str]) -> Front {
    let shown = shown(names, ours(), |_| {});
    front(broker.address(), shown, &[&TLS13, &TLS12], None)
}

fn at(address: impl ToString, authority: Option<&Path>) -> Addresses {
    let mut out = Addresses::from([(NAME.to_string(), address.to_string())]);
    out.authority = authority.map(Path::to_path_buf);
    out
}

fn of(store: &Store) -> Reading {
    store.get(&Id::parse("A/P").unwrap()).unwrap()
}

#[test]
fn a_broker_with_tls_is_heard_when_it_is_the_right_one() {
    let plant = plant("mqtt tls");
    let broker = broker();
    let file = File::new("heard", &ours().pem());
    let wait = Duration::from_secs(10);
    // found at another address, and still asked for the name that the plant has
    let right = secure(&broker, &["broker.example"]);
    let store = scan_once(&plant, &at(right.address, Some(&file.0)), wait);
    assert_eq!((of(&store).raw, of(&store).quality), (7.0, Quality::Good));
    let other = secure(&broker, &["127.0.0.1", "other.example"]);
    let store = scan_once(&plant, &at(other.address, Some(&file.0)), SHORT);
    assert_eq!(of(&store).quality, Quality::Offline);
    // an authority of somebody else, no file at all, and those of the system
    let strange = File::new("strange", &authority("stranger").pem());
    for trusted in [Some(&*strange.0), Some(Path::new("/nowhere.pem")), None] {
        let before = right.came.load(Ordering::Relaxed);
        let store = scan_once(&plant, &at(right.address, trusted), SHORT);
        assert_eq!(of(&store).quality, Quality::Offline, "{trusted:?}");
        assert_eq!(right.came.load(Ordering::Relaxed), before, "{trusted:?}");
    }
    assert_eq!(other.came.load(Ordering::Relaxed), 0);
    // a broker without TLS is not taken for one with it
    let store = scan_once(&plant, &at(broker.address(), Some(&file.0)), SHORT);
    assert_eq!(of(&store).quality, Quality::Offline);
}

#[test]
fn a_stand_in_without_tls_is_on_this_computer() {
    let plant = plant("mqtt tls");
    let broker = broker();
    let wait = Duration::from_secs(10);
    let near = format!("plain:{}", broker.address());
    let store = scan_once(&plant, &at(near, None), wait);
    assert_eq!(of(&store).quality, Quality::Good);
    // an address of another computer: nobody is even called
    let begun = Instant::now();
    let store = scan_once(&plant, &at("plain:192.0.2.1:1883", None), SHORT);
    assert_eq!(of(&store).quality, Quality::Offline);
    assert!(begun.elapsed() < SHORT, "{:?}", begun.elapsed());
}

#[test]
fn a_plant_that_wants_tls_from_now_on_gets_a_new_connection() {
    let broker = broker();
    let file = File::new("change", &ours().pem());
    let options = Options {
        addresses: at(broker.address(), Some(&file.0)),
        ..Options::default()
    };
    let runtime = Runtime::start(plant("mqtt"), &options).unwrap();
    let until = |runtime: &Runtime, quality| {
        let begun = Instant::now();
        while of(runtime.store()).quality != quality {
            assert!(begun.elapsed() < Duration::from_secs(10), "not {quality}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    until(&runtime, Quality::Good);
    // the old connection would go on telling
    let runtime = runtime
        .change(plant("mqtt tls"), &options.addresses, "me", 2)
        .unwrap();
    until(&runtime, Quality::Offline);
}

#[test]
fn nobody_there_is_offline_without_waiting() {
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = free.local_addr().unwrap();
    drop(free);
    let store = Arc::new(scan_once(&plant("mqtt tls"), &at(address, None), SHORT));
    assert_eq!(of(&store).quality, Quality::Offline);
}
