// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Values that devices tell a broker: what each payload means, silence, a broker that goes and
//! comes back, and a plant that changes meanwhile.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use stationowl_core::lang::{Files, compile};
use stationowl_core::model::{Id, Plant};
use stationowl_mqtt::Broker;
use stationowl_runtime::{
    Addresses, Collector, Options, Quality, Runtime, Store, scan_once, unprotected, variables,
};
use stationowl_sim::{Simulation, Teller};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const NAME: &str = "b:1883";
const TICK: Duration = Duration::from_millis(50);

fn plant(rows: &str) -> Plant {
    let text = format!(
        "
unit A
  measure power P, Q, R
  state S values stopped, running, fault
  state D values open, closed
source mqtt \"{NAME}\"
{rows}"
    );
    compile(&Files::single("t.plant", &text)).plant.unwrap()
}

fn at(broker: &Broker) -> Addresses {
    Addresses::from([(NAME.to_string(), broker.address().to_string())])
}

/// Waits until something is true, for at most ten seconds.
fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let begun = Instant::now();
    while !ready() {
        assert!(
            begun.elapsed() < Duration::from_secs(10),
            "{what} did not happen"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn read(store: &Store, tag: &str) -> (f64, Quality) {
    let reading = store.get(&Id::parse(tag).unwrap()).unwrap();
    (reading.raw, reading.quality)
}

/// The same message again and again until it has the expected effect.
fn tell(broker: &Broker, store: &Store, tag: &str, payload: &[u8], expected: (f64, Quality)) {
    until(
        &format!("{} as {expected:?}", String::from_utf8_lossy(payload)),
        || {
            broker.publish("t", payload, false);
            std::thread::sleep(Duration::from_millis(5));
            read(store, tag) == expected
        },
    );
}

#[test]
fn a_payload_is_a_value_or_bad() {
    use Quality::{Bad, Good};
    let plain = plant("  A/P topic \"t\" scale 2 offset 1 stale 60 s\n");
    let absent = plant("  A/P topic \"t\" scale 2 stale 60 s absent -999, 0\n");
    let words = plant("  A/S topic \"t\" stale 60 s\n");
    let two = plant("  A/D topic \"t\" stale 60 s\n");
    let field = plant("  A/P topic \"t\" field \"v.bar\" stale 60 s\n");
    type Case<'a> = (&'a Plant, &'a str, &'a [(&'a [u8], (f64, Quality))]);
    let cases: [Case; 5] = [
        (
            &absent,
            "A/P",
            &[
                (b"1", (2.0, Good)),
                (b"-999", (2.0, Bad)),
                (b"-998", (-1996.0, Good)),
                (b"\"-999.0\"", (-1996.0, Bad)),
                (b"-499.5", (-999.0, Good)),
                (b"0", (-999.0, Bad)),
            ],
        ),
        (
            &plain,
            "A/P",
            &[
                (b"3.5", (8.0, Good)),
                (b"", (8.0, Bad)),
                (b" -1e2 \n", (-199.0, Good)),
                (b"abc", (-199.0, Bad)),
                (b"\"4\"", (9.0, Good)),
                (b"NaN", (9.0, Bad)),
                (b"0", (1.0, Good)),
                (b"1e999", (1.0, Bad)),
                (b"1", (3.0, Good)),
                (b"true", (3.0, Bad)),
                (b"2", (5.0, Good)),
                (b"{\"v\": 1}", (5.0, Bad)),
                (b"7", (15.0, Good)),
                (b"\xff\xfe", (15.0, Bad)),
                (b"8", (17.0, Good)),
                (b"1,5", (17.0, Bad)),
            ],
        ),
        (
            &words,
            "A/S",
            &[
                (b"running", (1.0, Good)),
                (b"Running", (1.0, Bad)),
                (b"2", (2.0, Good)),
                (b"3", (2.0, Bad)),
                (b"\"stopped\"", (0.0, Good)),
                (b"0.5", (0.0, Bad)),
                (b"1", (1.0, Good)),
                (b"true", (1.0, Bad)),
            ],
        ),
        (
            &two,
            "A/D",
            &[
                (b"true", (1.0, Good)),
                (b"on", (1.0, Bad)),
                (b"false", (0.0, Good)),
            ],
        ),
        (
            &field,
            "A/P",
            &[
                (b"{\"x\": [1], \"v\": {\"bar\": 1.25}}", (1.25, Good)),
                (b"{\"v\": {\"psi\": 18}}", (1.25, Bad)),
                (b"{\"v\": {\"bar\": \"2.5\"}}", (2.5, Good)),
                (b"{\"v\": 3}", (2.5, Bad)),
                (b"{\"v\": {\"bar\": 4}}", (4.0, Good)),
                (b"{\"v\": {\"bar\": null}}", (4.0, Bad)),
                (b"{\"v\": {\"bar\": 5}}", (5.0, Good)),
                (b"{\"v\": {\"bar\": 6}", (5.0, Bad)),
                (b"{\"v\": {\"bar\": 7}}", (7.0, Good)),
                (b"7", (7.0, Bad)),
            ],
        ),
    ];
    for (plant, tag, all) in cases {
        let broker = Broker::start(0, None).unwrap();
        let store = Arc::new(Store::new(plant));
        let _collector = Collector::start(plant, &at(&broker), &store, TICK).unwrap();
        for (payload, expected) in all {
            tell(&broker, &store, tag, payload, *expected);
        }
    }
}

#[test]
fn a_silent_sensor_is_offline_and_the_others_are_not() {
    let plant = plant("  A/P topic \"p\" stale 0.6 s\n  A/Q topic \"q\" stale 0.6 s\n");
    let broker = Broker::start(0, None).unwrap();
    let store = Arc::new(Store::new(&plant));
    let _collector = Collector::start(&plant, &at(&broker), &store, TICK).unwrap();
    let mut seen = Vec::new();
    let mut look = || {
        let quality = read(&store, "A/P").1;
        if seen.last() != Some(&quality) {
            seen.push(quality);
        }
        quality
    };
    // nobody told anything yet: that is not the same as a sensor that is gone
    assert_eq!(look(), Quality::None);
    until("both", || {
        broker.publish("p", b"1", false);
        broker.publish("q", b"1", false);
        look() == Quality::Good && read(&store, "A/Q").1 == Quality::Good
    });
    let silent = Instant::now();
    until("silence", || {
        broker.publish("q", b"2", false);
        look() == Quality::Offline
    });
    let after = silent.elapsed();
    assert!(
        after > Duration::from_millis(500),
        "after {after:?} already"
    );
    assert!(after < Duration::from_secs(3), "after {after:?} only");
    assert_eq!(read(&store, "A/Q"), (2.0, Quality::Good));
    // the last value stays to be seen
    assert_eq!(read(&store, "A/P"), (1.0, Quality::Offline));
    broker.publish("p", b"3", false);
    until("back", || look() == Quality::Good);
    use Quality::{Good, Offline};
    assert_eq!(seen, [Quality::None, Good, Offline, Good]);
}

#[test]
fn a_value_that_was_never_told_is_offline_after_its_time() {
    let plant = plant("  A/P topic \"p\" stale 0.3 s\n  A/Q topic \"q\" stale 60 s\n");
    let broker = Broker::start(0, None).unwrap();
    let store = Arc::new(Store::new(&plant));
    let _collector = Collector::start(&plant, &at(&broker), &store, TICK).unwrap();
    until("offline", || read(&store, "A/P").1 == Quality::Offline);
    assert_eq!(read(&store, "A/Q").1, Quality::None);
}

/// D-101: nobody knows how old a stored message is.
#[test]
fn a_stored_message_counts_only_where_the_plant_says_so() {
    let plant = plant("  A/P topic \"p\" stale 60 s\n  A/Q topic \"q\" retained stale 60 s\n");
    let broker = Broker::start(0, None).unwrap();
    broker.publish("p", b"5", true);
    broker.publish("q", b"5", true);
    let store = Arc::new(Store::new(&plant));
    let _collector = Collector::start(&plant, &at(&broker), &store, TICK).unwrap();
    until("the stored one", || {
        read(&store, "A/Q") == (5.0, Quality::Good)
    });
    assert_eq!(read(&store, "A/P"), (0.0, Quality::None));
    broker.publish("p", b"6", true);
    until("a new one", || read(&store, "A/P") == (6.0, Quality::Good));
}

#[test]
fn a_broker_that_dies_and_comes_back() {
    let plant = plant("  A/P topic \"p\" stale 60 s\n  A/Q topic \"q\" retained stale 60 s\n");
    let broker = Broker::start(0, None).unwrap();
    let (address, others) = (broker.address(), at(&broker));
    broker.publish("q", b"1", true);
    let store = Arc::new(Store::new(&plant));
    let collector = Collector::start(&plant, &others, &store, TICK).unwrap();
    until("both", || {
        broker.publish("p", b"1", false);
        read(&store, "A/P").1 == Quality::Good && read(&store, "A/Q").1 == Quality::Good
    });
    drop(broker);
    let all = |quality| {
        ["A/P", "A/Q"]
            .iter()
            .all(|tag| read(&store, tag).1 == quality)
    };
    until("offline", || all(Quality::Offline));
    let broker = Broker::start(address.port(), None).unwrap();
    broker.publish("q", b"2", true);
    until("the stored one", || {
        read(&store, "A/Q") == (2.0, Quality::Good)
    });
    // that the broker is there again says nothing about the sensor
    assert_eq!(read(&store, "A/P"), (1.0, Quality::Offline));
    broker.publish("p", b"3", false);
    until("the other", || read(&store, "A/P") == (3.0, Quality::Good));
    let begun = Instant::now();
    drop(collector);
    assert!(begun.elapsed() < Duration::from_secs(1));
}

/// Changing the plant again and again does not make a value younger.
#[test]
fn silence_goes_on_when_the_plant_is_changed() {
    let rows = "  A/P topic \"p\" stale 2 s\n";
    let more = format!("{rows}  A/Q topic \"q\" stale 60 s\n");
    let broker = Broker::start(0, None).unwrap();
    let options = Options {
        addresses: at(&broker),
        ..Options::default()
    };
    let first = Runtime::start(plant(rows), &options).unwrap();
    let mut told = Instant::now();
    until("the value", || {
        told = Instant::now();
        broker.publish("p", b"1", false);
        std::thread::sleep(TICK * 4);
        read(first.store(), "A/P").1 == Quality::Good
    });
    std::thread::sleep(Duration::from_millis(1600).saturating_sub(told.elapsed()));
    let second = first
        .change(plant(&more), &options.addresses, "ada", 2)
        .unwrap();
    assert_eq!(read(second.store(), "A/P").1, Quality::Good);
    until("silence", || {
        read(second.store(), "A/P").1 == Quality::Offline
    });
    let after = told.elapsed();
    assert!(after > Duration::from_secs(2), "after {after:?} already");
    assert!(after < Duration::from_millis(3300), "after {after:?} only");
}

/// A broker by hand, because ours lets everybody hear everything.
#[test]
fn a_topic_that_the_broker_refuses_is_bad_and_stays_so() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let others = Addresses::from([(NAME.to_string(), listener.local_addr().unwrap().to_string())]);
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buffer = [0; 1024];
        let _ = stream.read(&mut buffer).unwrap();
        stream.write_all(&[0x20, 2, 0, 0]).unwrap();
        // the topics come by name: p is refused, q is not
        let _ = stream.read(&mut buffer).unwrap();
        stream
            .write_all(&[0x90, 4, buffer[2], buffer[3], 0x80, 0])
            .unwrap();
        stream.write_all(&[0x30, 4, 0, 1, b'q', b'5']).unwrap();
        while stream.read(&mut buffer).is_ok_and(|n| n > 0) {}
    });
    let plant = plant("  A/P topic \"p\" stale 0.3 s\n  A/Q topic \"q\" stale 60 s\n");
    let store = Arc::new(Store::new(&plant));
    let _collector = Collector::start(&plant, &others, &store, TICK).unwrap();
    until("the other", || read(&store, "A/Q") == (5.0, Quality::Good));
    // it is not a sensor that says nothing
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(read(&store, "A/P").1, Quality::Bad);
}

/// A slow sensor would be missing for long if a change of the plant began all over again.
#[test]
fn a_changed_plant_keeps_the_connection_and_what_was_heard() {
    let before = "  A/P topic \"p\" stale 60 s\n  A/Q topic \"q\" retained stale 60 s\n";
    let after = "  A/P topic \"p\" stale 60 s\n  A/Q topic \"q\" retained scale 2 stale 60 s\n  A/R topic \"r\" retained stale 60 s\n";
    let broker = Broker::start(0, None).unwrap();
    let options = Options {
        addresses: at(&broker),
        period: TICK,
        ..Options::default()
    };
    let first = Runtime::start(plant(before), &options).unwrap();
    until("both", || {
        broker.publish("p", b"1", false);
        broker.publish("q", b"1", true);
        read(first.store(), "A/P").1 == Quality::Good
            && read(first.store(), "A/Q").1 == Quality::Good
    });
    broker.publish("r", b"4", true);
    let second = first
        .change(plant(after), &options.addresses, "ada", 2)
        .unwrap();
    // its message is not told again, so it was kept
    assert_eq!(read(second.store(), "A/P"), (1.0, Quality::Good));
    // the stored number means something else now, and is asked for again
    until("the other meaning", || {
        read(second.store(), "A/Q") == (2.0, Quality::Good)
    });
    until("the new topic", || {
        read(second.store(), "A/R") == (4.0, Quality::Good)
    });
    // a new connection would have made it offline
    assert_eq!(read(second.store(), "A/P"), (1.0, Quality::Good));
    broker.publish("p", b"7", false);
    broker.publish("q", b"7", false);
    until("both again", || {
        read(second.store(), "A/P").0 == 7.0 && read(second.store(), "A/Q").0 == 14.0
    });
}

#[test]
fn the_simulated_wells_are_heard_as_they_are() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/well-field");
    let plant = compile(&Files::load(&folder).unwrap()).plant.unwrap();
    let mut simulation = Simulation::new(&plant);
    simulation.run(8000.0);
    let tellers = Teller::all(&plant);
    let [wells] = &tellers[..] else {
        panic!("{tellers:?}");
    };
    assert_eq!((wells.values(), wells.topics.len()), (12, 6));
    let broker = Broker::start(0, None).unwrap();
    let store = std::thread::scope(|scope| {
        let others = Addresses::from([(wells.broker.clone(), broker.address().to_string())]);
        let plant = &plant;
        let heard = scope.spawn(move || scan_once(plant, &others, Duration::from_secs(10)));
        while !heard.is_finished() {
            for told in &wells.topics {
                broker.publish(
                    &told.topic,
                    told.payload(&simulation).as_bytes(),
                    told.retained,
                );
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        heard.join().unwrap()
    });
    let pump = &wells.topics[0];
    let payload = pump.payload(&simulation);
    assert!(payload.starts_with("{\"pressure\":{\"bar\":"), "{payload}");
    assert!(payload.ends_with("\"state\":\"running\"}"), "{payload}");
    for source in plant.sources.iter().filter(|s| s.topic().is_some()) {
        let reading = store.get(&source.tag).unwrap();
        let expected = simulation.value(&source.tag).unwrap();
        assert_eq!(reading.quality, Quality::Good, "{}", source.tag);
        assert!((reading.raw - expected).abs() < 1e-5, "{}", source.tag);
    }
}

#[test]
fn each_broker_has_variables_of_its_own() {
    assert_eq!(
        variables("mqtt-1.site:1883"),
        [
            "STATIONOWL_MQTT_USER_MQTT_1_SITE_1883",
            "STATIONOWL_MQTT_PASSWORD_MQTT_1_SITE_1883"
        ]
    );
    // nothing is said where no password is given
    let plant = plant("  A/P topic \"p\" stale 60 s\n");
    assert!(unprotected(&plant, &Addresses::new()).is_empty());
}
