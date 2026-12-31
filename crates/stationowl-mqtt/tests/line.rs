// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Client and broker of this crate with each other.

#![expect(clippy::disallowed_methods, reason = "tests wait and measure")]

use stationowl_mqtt::{Broker, Client, Error, Login, Refusal};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(5);

fn login(name: &str, password: Option<&str>) -> Login {
    Login {
        name: name.to_string(),
        user: password.map(|_| "reader".to_string()),
        password: password.map(str::to_string),
    }
}

fn topics(names: &[&str]) -> Vec<String> {
    names.iter().map(ToString::to_string).collect()
}

fn heard(client: &mut Client) -> (String, String, bool) {
    let message = client.next(PATIENCE).unwrap().expect("a message");
    let payload = String::from_utf8(message.payload).unwrap();
    (message.topic, payload, message.retained)
}

#[test]
fn a_client_hears_what_it_asked_for() {
    let broker = Broker::start(0, None).unwrap();
    broker.publish("kept", b"last", true);
    broker.publish("other", b"no", true);
    let asked = topics(&["kept", "live"]);
    let mut client =
        Client::connect(broker.address(), &login("n", None), &asked, PATIENCE).unwrap();
    assert!(client.refused().is_empty());
    let is = |topic: &str, payload: &str, kept| (topic.to_string(), payload.to_string(), kept);
    assert_eq!(heard(&mut client), is("kept", "last", true));
    broker.publish("other", b"no", false);
    broker.publish("live", b"1", false);
    // whoever is there already hears it as a live one
    broker.publish("kept", b"new", true);
    assert_eq!(heard(&mut client), is("live", "1", false));
    assert_eq!(heard(&mut client), is("kept", "new", false));
    let begun = Instant::now();
    assert!(client.next(Duration::from_millis(50)).unwrap().is_none());
    assert!(begun.elapsed() >= Duration::from_millis(50));
    drop(broker);
    assert!(matches!(client.next(PATIENCE), Err(Error::Io(_))));
}

#[test]
fn many_topics_are_asked_for_and_all_are_heard() {
    let broker = Broker::start(0, None).unwrap();
    let asked: Vec<String> = (0..5000)
        .map(|n| format!("station/unit{n}/a/long/name"))
        .collect();
    let mut client =
        Client::connect(broker.address(), &login("n", None), &asked, PATIENCE).unwrap();
    for topic in &asked {
        broker.publish(topic, b"1", false);
    }
    for topic in &asked {
        assert_eq!(heard(&mut client).0, *topic);
    }
}

#[test]
fn only_who_knows_the_password_comes_in() {
    let key = Some(("reader".to_string(), "secret word".to_string()));
    let broker = Broker::start(0, key).unwrap();
    let come = |password| Client::connect(broker.address(), &login("n", password), &[], PATIENCE);
    assert!(come(Some("secret word")).is_ok());
    for wrong in [None, Some(""), Some("secret")] {
        let refusal = come(wrong).unwrap_err();
        assert!(
            matches!(refusal, Error::Refused(Refusal::Password)),
            "{refusal}"
        );
    }
    assert!(!format!("{:?}", login("n", Some("secret word"))).contains("secret"));
}

#[test]
fn a_name_belongs_to_the_last_who_comes_with_it() {
    let broker = Broker::start(0, None).unwrap();
    let asked = topics(&["a"]);
    let come = || Client::connect(broker.address(), &login("n", None), &asked, PATIENCE);
    let mut first = come().unwrap();
    let mut second = come().unwrap();
    assert!(first.next(PATIENCE).is_err());
    broker.publish("a", b"1", false);
    assert_eq!(heard(&mut second).1, "1");
}
