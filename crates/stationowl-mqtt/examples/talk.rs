// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Both sides of the crate for `scripts/mqtt-test.py`, which lets them talk to an MQTT of others.
//!
//! `talk secure PORT AUTHORITY HOST NAME USER PASSWORD TOPIC…` does the same over TLS;
//! `talk listen PORT NAME USER PASSWORD TOPIC…` prints each message; `talk serve PORT USER PASSWORD`
//! publishes what stands in the lines of the input: `topic payload`, kept when the line begins with `!`.

use stationowl_mqtt::{Broker, Client, Login, Trust};
use std::io::{BufRead, Write};
use std::time::Duration;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let port: u16 = args[1].parse().expect("a port");
    let some = |text: &String| (!text.is_empty()).then(|| text.clone());
    let say = |line: &str| {
        println!("{line}");
        std::io::stdout().flush().expect("somebody reads");
    };
    if args[0] == "serve" {
        let key = some(&args[2]).zip(some(&args[3]));
        let broker = Broker::start(port, key).expect("a free port");
        say("ready");
        for line in std::io::stdin().lock().lines() {
            let line = line.expect("a line");
            let (topic, payload) = line.split_once(' ').expect("topic payload");
            let kept = topic.strip_prefix('!');
            broker.publish(kept.unwrap_or(topic), payload.as_bytes(), kept.is_some());
        }
        return;
    }
    let secure = (args[0] == "secure").then(|| {
        let of: Vec<String> = args.drain(2..4).collect();
        (
            Trust::file(of[0].as_ref()).expect("an authority"),
            of[1].clone(),
        )
    });
    let login = Login {
        name: args[2].clone(),
        user: some(&args[3]),
        password: some(&args[4]),
    };
    let address = ([127, 0, 0, 1], port).into();
    let (topics, patience) = (&args[5..], Duration::from_secs(5));
    let come = match &secure {
        None => Client::connect(address, &login, topics, patience),
        Some((trust, host)) => {
            Client::connect_secure(address, (trust, host), &login, topics, patience)
        }
    };
    let mut client = match come {
        Ok(client) => client,
        Err(e) => return say(&e.to_string()),
    };
    say(&format!("ready, refused {:?}", client.refused()));
    loop {
        match client.next(Duration::from_secs(1)) {
            Ok(Some(message)) => {
                let how = if message.retained { "kept" } else { "live" };
                let payload = String::from_utf8_lossy(&message.payload);
                say(&format!("{how} {} {}", message.topic, payload));
            }
            Ok(None) => {}
            Err(e) => return say(&e.to_string()),
        }
    }
}
