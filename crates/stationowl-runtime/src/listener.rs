// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! Hears what devices tell a broker. Nobody asks them, so silence has a length: a value that does
//! not come again within its `stale` is as good as a device that does not answer.

#![expect(
    clippy::disallowed_methods,
    reason = "a broker tells when it wants to and may not answer"
)]

use crate::collector::{Addresses, Rest, TIMEOUT, resolve};
use crate::now;
use crate::store::{Quality, Store};
use stationowl_core::json::Json;
use stationowl_core::model::{Plant, Source, SourceKind, Tag, Topic};
use stationowl_mqtt::{Client, Error, Login, Message, Trust};
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How long one turn waits for a message. A stop and a changed plant are noticed after it.
const TICK: Duration = Duration::from_millis(100);
/// Messages of one turn, so that the values are shown and old ones noticed under any load.
const TURN: usize = 10_000;
/// The ports of a broker that is written without one, as it is and with TLS.
const PORT: u16 = 1883;
const PORT_TLS: u16 = 8883;
/// Before the address of a stand-in on this computer that speaks no TLS, though the plant says so:
/// the simulator, or the near end of a tunnel.
pub const PLAIN: &str = "plain:";

/// What lies between us and a broker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    /// The plant says nothing about it.
    Plain,
    /// The plant wants TLS, and this has to be on this computer.
    Near,
    /// With the name that the certificate has to have. It is the one in the plant, also where
    /// another address was given.
    Tls {
        name: String,
        authority: Option<PathBuf>,
    },
}

impl Way {
    /// Where to find the broker of a source, and how.
    pub fn of<'a>(source: &'a Source, others: &'a Addresses) -> (&'a str, Way) {
        let broker = source.device.as_str();
        let address = others.get(broker).map_or(broker, String::as_str);
        if source.kind != SourceKind::MqttTls {
            return (address, Way::Plain);
        }
        if let Some(near) = address.strip_prefix(PLAIN) {
            return (near, Way::Near);
        }
        let way = Way::Tls {
            name: host(broker).to_string(),
            authority: others.authority.clone(),
        };
        (address, way)
    }

    pub fn word(&self) -> &'static str {
        match self {
            Way::Plain => "plain",
            Way::Near => "near",
            Way::Tls { .. } => "tls",
        }
    }

    fn port(&self) -> u16 {
        match self {
            Way::Tls { .. } => PORT_TLS,
            _ => PORT,
        }
    }
}

/// `broker.example` of `broker.example:8883`, `::1` of `[::1]:8883`.
fn host(address: &str) -> &str {
    if let Some((inner, _)) = address.strip_prefix('[').and_then(|a| a.split_once(']')) {
        return inner;
    }
    match address.split_once(':') {
        Some((host, port)) if !port.contains(':') => host,
        _ => address,
    }
}

/// A value that somebody tells the broker.
#[derive(Clone, Debug)]
pub(crate) struct Want {
    /// Position in `Plant::tags`.
    place: usize,
    source: Source,
    topic: Topic,
    /// The values of a state.
    names: Option<Vec<String>>,
}

impl Want {
    /// The raw value of the tag in a payload, if it makes sense.
    fn value(&self, payload: &[u8]) -> Option<f64> {
        let text = std::str::from_utf8(payload).ok()?.trim();
        let Some(path) = &self.topic.field else {
            return match Json::parse(text) {
                Some(json) => self.meaning(&json),
                // a word without quotes
                None => self.word(text),
            };
        };
        let json = Json::parse(text)?;
        let found = path.split('.').try_fold(&json, |json, key| json.get(key));
        self.meaning(found?)
    }

    fn meaning(&self, json: &Json) -> Option<f64> {
        match json {
            Json::Number(text) => self.number(text),
            Json::Text(text) => self.word(text.trim()),
            // the names of a state come first: one may have a value `true`
            Json::Bool(b) => self.word(if *b { "true" } else { "false" }).or_else(|| {
                let two = self.names.as_ref().is_some_and(|names| names.len() == 2);
                two.then_some(f64::from(u8::from(*b)))
            }),
            _ => None,
        }
    }

    /// The name of a value, or a number that is written as a text.
    fn word(&self, text: &str) -> Option<f64> {
        let named = self.names.iter().flatten().position(|name| name == text);
        match named {
            Some(at) => Some(at as f64),
            None => match Json::parse(text)? {
                Json::Number(text) => self.number(&text),
                _ => None,
            },
        }
    }

    fn number(&self, text: &str) -> Option<f64> {
        let value = self.source.value(text.parse().ok()?)?;
        let known = self
            .names
            .as_ref()
            .is_none_or(|n| value >= 0.0 && value < n.len() as f64 && value.fract() == 0.0);
        known.then_some(value)
    }

    fn stale(&self) -> Duration {
        Duration::try_from_secs_f64(self.topic.stale).unwrap_or(Duration::MAX)
    }
}

/// The values that the plant expects from a broker.
pub(crate) fn wants(plant: &Plant, broker: &str) -> Vec<Want> {
    let tags: HashMap<_, _> = (plant.tags.iter().enumerate())
        .map(|(place, tag)| (tag.id(), (place, tag)))
        .collect();
    let all = plant.sources.iter().filter(|s| s.device == broker);
    all.filter_map(|source| {
        let (place, tag) = tags.get(&source.tag)?;
        Some(Want {
            place: *place,
            source: source.clone(),
            topic: source.topic()?.clone(),
            names: match tag {
                Tag::State(state) => Some(state.values.clone()),
                Tag::Measure(_) => None,
            },
        })
    })
    .collect()
}

/// What is known about a value.
#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    /// Nothing came since then.
    Waiting(Instant),
    Heard(Instant),
    /// Silent for too long, or the broker is gone.
    Old,
    /// The broker does not let us hear it.
    Refused,
}

/// Where the user and the password for a broker stand: `STATIONOWL_MQTT_USER_10_0_3_5_1883`. Each
/// broker has its own, so that none hears the password of another one.
pub fn variables(broker: &str) -> [String; 2] {
    let letter = |c: char| match c.is_ascii_alphanumeric() {
        true => c.to_ascii_uppercase(),
        false => '_',
    };
    let name: String = broker.chars().map(letter).collect();
    ["USER", "PASSWORD"].map(|what| format!("STATIONOWL_MQTT_{what}_{name}"))
}

fn login(broker: &str) -> Login {
    let [user, password] = variables(broker).map(|name| std::env::var(name).ok());
    // two clients of one name would throw each other out, also from two computers
    let number = RandomState::new().hash_one(broker) & 0xffff_ffff_ffff;
    Login {
        name: format!("stationowl-{number:012x}"),
        user,
        password,
    }
}

/// One sentence for each broker that would hear a password over the network as it is.
pub fn unprotected(plant: &Plant, others: &Addresses) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for source in plant.sources.iter().filter(|s| s.topic().is_some()) {
        let broker = &source.device;
        let (address, way) = Way::of(source, others);
        // what is near is refused where it is not on this computer
        if way != Way::Plain {
            continue;
        }
        // a name that is not found is said by the quality of its values
        let near = resolve(address, PORT).is_none_or(|a| a.ip().is_loopback());
        if near || login(broker).password.is_none() {
            continue;
        }
        let text = format!(
            "the password for the broker {broker} goes over the network as it is; write 'source mqtt tls' if the broker speaks TLS"
        );
        if !out.contains(&text) {
            out.push(text);
        }
    }
    out
}

/// Listens to one broker.
#[derive(Debug)]
pub(crate) struct Listener {
    /// As it is written in the plant.
    pub name: String,
    pub address: String,
    pub way: Way,
    login: Login,
    wants: Vec<Want>,
    /// Of each one in `wants`.
    states: Vec<State>,
    /// By topic, the places in `wants`.
    topics: HashMap<String, Vec<usize>>,
    client: Option<Client>,
    rest: Option<Rest>,
    /// What was last said about a refusal, so that it is said once.
    complaint: Option<String>,
    /// More topics were asked for; the answer is not looked at yet.
    asked: bool,
}

type Results = Vec<(usize, Result<f64, Quality>)>;

impl Listener {
    pub fn new(name: &str, address: &str, way: Way, wants: Vec<Want>) -> Listener {
        let mut out = Listener {
            name: name.to_string(),
            address: address.to_string(),
            way,
            login: login(name),
            wants: Vec::new(),
            states: Vec::new(),
            topics: HashMap::new(),
            client: None,
            rest: None,
            complaint: None,
            asked: false,
        };
        out.expect(wants);
        out
    }

    /// What a listener that is already there goes on with.
    pub fn into_wants(self) -> Vec<Want> {
        self.wants
    }

    /// Goes on with the values of a changed plant. Those that are read in the same way stay what
    /// they are; the topics of the others are asked for on the same connection, which brings what
    /// the broker has stored. Topics that nobody wants any more are heard and left out.
    pub fn expect(&mut self, wants: Vec<Want>) {
        let old: HashMap<_, _> = (self.wants.iter().zip(&self.states))
            .map(|(want, state)| (&want.source.tag, (want, *state)))
            .collect();
        let begun = State::Waiting(Instant::now());
        let state = |want: &Want| match old.get(&want.source.tag) {
            Some((was, state)) if was.source == want.source && was.names == want.names => *state,
            _ => begun,
        };
        let states: Vec<State> = wants.iter().map(state).collect();
        self.topics.clear();
        for (i, want) in wants.iter().enumerate() {
            let places = self.topics.entry(want.topic.name.clone()).or_default();
            places.push(i);
        }
        let fresh = wants.iter().zip(&states).filter(|(_, s)| **s == begun);
        let fresh: HashSet<&String> = fresh.map(|(want, _)| &want.topic.name).collect();
        let mut fresh: Vec<String> = fresh.into_iter().cloned().collect();
        fresh.sort_unstable();
        (self.wants, self.states) = (wants, states);
        if let Some(client) = &mut self.client {
            match client.listen(&fresh) {
                Ok(()) => self.asked = true,
                // the next turn connects again and says so
                Err(_) => self.client = None,
            }
        }
    }

    /// Comes in if it is time to try. Says what has changed by that.
    fn connect(&mut self, results: &mut Results) -> bool {
        if self.client.is_some() {
            return true;
        }
        if self.rest.is_none_or(|r| r.is_over()) {
            let mut topics: Vec<String> = self.topics.keys().cloned().collect();
            topics.sort_unstable();
            match self.call(&topics) {
                Ok(client) => {
                    self.rest = None;
                    for state in &mut self.states {
                        *state = State::Waiting(Instant::now());
                    }
                    self.client = Some(client);
                    self.refusals(results);
                    return true;
                }
                Err(why) => {
                    self.rest = Some(Rest::after(self.rest));
                    // that nobody answers is seen on the screen, a wrong password is not
                    if !why.is_empty() {
                        self.complain(why);
                    }
                }
            }
        }
        self.lost(results);
        false
    }

    /// An error without words is one that the screen shows well enough: nobody answers.
    fn call(&self, topics: &[String]) -> Result<Client, String> {
        let address = resolve(&self.address, self.way.port()).ok_or("no such address")?;
        let (login, patience) = (&self.login, TIMEOUT);
        let client = match &self.way {
            Way::Near if !address.ip().is_loopback() => {
                return Err(format!("'{PLAIN}' is for an address of this computer only"));
            }
            Way::Plain | Way::Near => Client::connect(address, login, topics, patience),
            Way::Tls { name, authority } => {
                // read each time, so that a new file counts without a new start
                let trust = match authority {
                    None => Trust::system()?,
                    Some(file) => Trust::file(file)?,
                };
                Client::connect_secure(address, (&trust, name), login, topics, patience)
            }
        };
        client.map_err(|e| match e {
            Error::Io(_) => String::new(),
            other => other.to_string(),
        })
    }

    /// Topics that this user may not hear.
    fn refusals(&mut self, results: &mut Results) {
        let refused = self.client.iter().flat_map(|c| c.refused());
        let refused: Vec<String> = refused.cloned().collect();
        for topic in &refused {
            for &i in self.topics.get(topic).into_iter().flatten() {
                self.states[i] = State::Refused;
                results.push((self.wants[i].place, Err(Quality::Bad)));
            }
        }
        match refused.first() {
            None => self.complaint = None,
            Some(first) => {
                let text = format!("refused to tell {} topics, such as {first}", refused.len());
                self.complain(text);
            }
        }
    }

    /// Once for each reason; the server writes nothing else about its devices.
    fn complain(&mut self, why: String) {
        if self.complaint.as_ref() != Some(&why) {
            eprintln!("stationowl: broker {}: {why}", self.name);
            self.complaint = Some(why);
        }
    }

    fn lost(&mut self, results: &mut Results) {
        self.client = None;
        for (want, state) in self.wants.iter().zip(&mut self.states) {
            if *state != State::Old {
                *state = State::Old;
                results.push((want.place, Err(Quality::Offline)));
            }
        }
    }

    fn hear(&mut self, message: &Message, results: &mut Results) {
        for &i in self.topics.get(&message.topic).into_iter().flatten() {
            let want = &self.wants[i];
            if message.retained && !want.topic.retained {
                continue;
            }
            self.states[i] = State::Heard(Instant::now());
            let value = want.value(&message.payload);
            results.push((want.place, value.ok_or(Quality::Bad)));
        }
    }

    /// Hears what comes within a moment and stores it, and what did not come for too long.
    pub fn turn(&mut self, store: &Store) {
        let mut results = Results::new();
        if self.connect(&mut results) {
            if std::mem::take(&mut self.asked) {
                self.refusals(&mut results);
            }
            let mut wait = TICK;
            for _ in 0..TURN {
                let Some(client) = &mut self.client else {
                    break;
                };
                match client.next(wait) {
                    Ok(Some(message)) => self.hear(&message, &mut results),
                    Ok(None) => break,
                    Err(_) => {
                        self.rest = Some(Rest::after(None));
                        self.lost(&mut results);
                    }
                }
                wait = Duration::ZERO;
            }
            self.age(&mut results);
        }
        store.write(&results, now());
        if self.client.is_none() {
            std::thread::park_timeout(TICK);
        }
    }

    fn age(&mut self, results: &mut Results) {
        for (want, state) in self.wants.iter().zip(&mut self.states) {
            if let State::Waiting(since) | State::Heard(since) = *state
                && since.elapsed() > want.stale()
            {
                *state = State::Old;
                results.push((want.place, Err(Quality::Offline)));
            }
        }
    }

    /// Listens until every value was told once, but no longer than `wait`.
    pub fn once(&mut self, store: &Store, wait: Duration) {
        let begun = Instant::now();
        let waiting = |s: &State| matches!(s, State::Waiting(_));
        while begun.elapsed() < wait && self.states.iter().any(waiting) {
            self.turn(store);
        }
    }
}

#[cfg(test)]
#[path = "../../stationowl-modbus/tests/noise/mod.rs"]
#[expect(dead_code, reason = "a payload has no words of 16 bits")]
mod noise;

#[cfg(test)]
mod tests {
    use super::noise::{Noise, each};
    use super::*;
    use stationowl_core::lang::{Files, compile};

    const TEXT: &str = "
unit A
  measure power P, Q
  state S values stopped, running, fault
source mqtt \"b:1883\"
  A/P topic \"p\" scale 0.5 offset 3 stale 1 s
  A/Q topic \"q\" field \"v.bar\" stale 1 s
  A/S topic \"s\" stale 1 s
";

    #[test]
    fn without_tls_nobody_outside_is_called() {
        let call = |address: &str| {
            let listener = Listener::new("b", address, Way::Near, Vec::new());
            listener.call(&[]).unwrap_err()
        };
        for far in ["192.0.2.1:1883", "10.0.0.1:1883", "[2001:db8::1]:1883"] {
            assert!(call(far).contains("this computer only"), "{far}");
        }
        // called, and nobody is there
        assert_eq!(call("127.0.0.1:1"), "");
    }

    #[test]
    fn the_host_is_what_a_certificate_names() {
        for (address, name) in [
            ("broker.example:8883", "broker.example"),
            ("broker.example", "broker.example"),
            ("10.0.3.5:8883", "10.0.3.5"),
            ("[::1]:8883", "::1"),
            ("::1", "::1"),
        ] {
            assert_eq!(host(address), name);
        }
    }

    #[test]
    fn a_noisy_payload_is_a_value_that_the_plant_knows_or_none() {
        let plant = compile(&Files::single("t.plant", TEXT)).plant.unwrap();
        let wants = wants(&plant, "b:1883");
        assert_eq!(wants.len(), 3);
        let make = |noise: &mut Noise| {
            let right = [
                "12.5",
                "-1e3",
                "running",
                "\"fault\"",
                "true",
                "{\"v\":{\"bar\":1.5,\"x\":[1,{}]}}",
                "{\"v\":{\"bar\":\"\\u0031\"}}",
            ];
            let mut payload = right[noise.below(right.len())].as_bytes().to_vec();
            for _ in 0..noise.below(4) {
                noise.spoil(&mut payload);
            }
            payload
        };
        each("payloads", 30_000, make, |payload| {
            for want in &wants {
                match (want.value(payload), &want.names) {
                    (Some(v), None) if !v.is_finite() => return Err(format!("{v}")),
                    (Some(v), Some(_)) if ![0.0, 1.0, 2.0].contains(&v) => {
                        return Err(format!("state {v}"));
                    }
                    _ => {}
                }
            }
            Ok(())
        });
    }
}
