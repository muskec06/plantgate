// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A small broker for tests and the simulator. It listens on this computer only, and only the
//! program that runs it can publish: a client that tries is sent away.

#![expect(
    clippy::disallowed_methods,
    reason = "a client may stop in the middle of a packet"
)]

use crate::packet::{Connect, Packet, Piece, REFUSED, Splitter, wild};
use std::collections::{HashMap, HashSet};
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Connections served at once; further ones are closed at once.
pub const MAX_CONNECTIONS: usize = 32;
/// How often a waiting connection looks whether the broker stops.
const TICK: Duration = Duration::from_millis(100);
/// A new connection must say who it is within this time.
const HELLO: Duration = Duration::from_secs(2);
/// A client that has not taken so many packets is too slow and sent away.
const WAITING: usize = 20_000;

/// A client that has come in.
struct Guest {
    name: String,
    topics: HashSet<String>,
    out: SyncSender<Vec<u8>>,
    stream: TcpStream,
}

#[derive(Default)]
struct Hub {
    guests: HashMap<usize, Guest>,
    /// The last message of each topic that was published to be kept.
    kept: HashMap<String, Vec<u8>>,
}

impl Hub {
    fn dismiss(&mut self, number: usize) {
        if let Some(guest) = self.guests.remove(&number) {
            let _ = guest.stream.shutdown(Shutdown::Both);
        }
    }
}

/// Who may come in.
type Key = Option<(String, String)>;

/// A running broker; dropping it stops it.
pub struct Broker {
    address: SocketAddr,
    hub: Arc<Mutex<Hub>>,
    stop: Arc<AtomicBool>,
    accept: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for Broker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Broker({})", self.address)
    }
}

impl Broker {
    /// Listens on 127.0.0.1. Port 0 takes a free one, see [`Broker::address`]. With a user and a
    /// password only who knows them comes in.
    pub fn start(port: u16, key: Key) -> std::io::Result<Broker> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let address = listener.local_addr()?;
        // accept must return now and then to notice the stop
        listener.set_nonblocking(true)?;
        let hub = Arc::new(Mutex::new(Hub::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let accept = {
            let (hub, stop) = (hub.clone(), stop.clone());
            std::thread::spawn(move || accept(&listener, &hub, &key.into(), &stop))
        };
        Ok(Broker {
            address,
            hub,
            stop,
            accept: Some(accept),
        })
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Tells everybody who asked for the topic. `keep` holds the message for those who come later.
    pub fn publish(&self, topic: &str, payload: &[u8], keep: bool) {
        let mut hub = lock(&self.hub);
        if keep {
            hub.kept.insert(topic.to_string(), payload.to_vec());
        }
        let bytes = published(topic, payload, false);
        let slow: Vec<usize> = hub
            .guests
            .iter()
            .filter(|(_, g)| g.topics.contains(topic) && g.out.try_send(bytes.clone()).is_err())
            .map(|(number, _)| *number)
            .collect();
        slow.into_iter().for_each(|number| hub.dismiss(number));
    }
}

impl Drop for Broker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(accept) = self.accept.take() {
            let _ = accept.join();
        }
        let mut hub = lock(&self.hub);
        let all: Vec<usize> = hub.guests.keys().copied().collect();
        all.into_iter().for_each(|number| hub.dismiss(number));
    }
}

fn lock(hub: &Mutex<Hub>) -> MutexGuard<'_, Hub> {
    hub.lock().unwrap_or_else(PoisonError::into_inner)
}

fn published(topic: &str, payload: &[u8], retained: bool) -> Vec<u8> {
    let packet = Packet::Publish {
        topic: topic.to_string(),
        payload: payload.to_vec(),
        retained,
    };
    packet.encode()
}

/// Counts a connection for as long as it lives.
struct Seat(Arc<AtomicUsize>);

impl Drop for Seat {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

fn accept(listener: &TcpListener, hub: &Arc<Mutex<Hub>>, key: &Arc<Key>, stop: &Arc<AtomicBool>) {
    let open = Arc::new(AtomicUsize::new(0));
    let mut number = 0;
    while !stop.load(Ordering::Relaxed) {
        let Ok((stream, _)) = listener.accept() else {
            // nobody there, or out of handles: both pass
            std::thread::sleep(TICK / 10);
            continue;
        };
        if open.load(Ordering::Relaxed) >= MAX_CONNECTIONS {
            continue;
        }
        open.fetch_add(1, Ordering::Relaxed);
        number += 1;
        let (hub, key, stop) = (hub.clone(), key.clone(), stop.clone());
        let seat = Seat(open.clone());
        // when no thread can be made the closure is dropped, and with it the seat and the stream
        let _ = std::thread::Builder::new().spawn(move || {
            let _seat = seat;
            // a connection that fails just ends
            let _ = serve(stream, number, &hub, &key, &stop);
            lock(&hub).dismiss(number);
        });
    }
}

/// `None` ends the connection, whatever the reason.
fn serve(
    mut stream: TcpStream,
    number: usize,
    hub: &Mutex<Hub>,
    key: &Key,
    stop: &AtomicBool,
) -> Option<()> {
    stream.set_nonblocking(false).ok()?;
    stream.set_nodelay(true).ok()?;
    stream.set_read_timeout(Some(TICK)).ok()?;
    stream.set_write_timeout(Some(HELLO)).ok()?;
    let mut splitter = Splitter::default();
    let first = packet(&mut stream, &mut splitter, Some(HELLO), stop)?;
    let Packet::Connect(connect) = first else {
        return None;
    };
    let code = welcome(&connect, key);
    stream.write_all(&Packet::ConnAck(code).encode()).ok()?;
    if code != 0 {
        return None;
    }
    let (out, waiting) = sync_channel(WAITING);
    let writer = stream.try_clone().ok()?;
    std::thread::Builder::new()
        .spawn(move || write(writer, &waiting))
        .ok()?;
    {
        let mut hub = lock(hub);
        // one name, one client: whoever comes last
        let old = hub
            .guests
            .iter()
            .find(|(_, guest)| !connect.client.is_empty() && guest.name == connect.client);
        if let Some(old) = old.map(|(number, _)| *number) {
            hub.dismiss(old);
        }
        let guest = Guest {
            name: connect.client,
            topics: HashSet::new(),
            out: out.clone(),
            stream: stream.try_clone().ok()?,
        };
        hub.guests.insert(number, guest);
    }
    let patience = match connect.keep_alive {
        0 => None,
        seconds => Some(Duration::from_millis(u64::from(seconds) * 1500)),
    };
    loop {
        match packet(&mut stream, &mut splitter, patience, stop)? {
            Packet::PingReq => out.try_send(Packet::PingResp.encode()).ok()?,
            Packet::Subscribe { id, topics } => {
                let mut hub = lock(hub);
                let code = |topic: &String| if wild(topic) { REFUSED } else { 0 };
                let codes = topics.iter().map(code).collect();
                out.try_send(Packet::SubAck { id, codes }.encode()).ok()?;
                let topics = topics.into_iter().filter(|topic| !wild(topic));
                for topic in topics {
                    if let Some(payload) = hub.kept.get(&topic) {
                        out.try_send(published(&topic, payload, true)).ok()?;
                    }
                    hub.guests.get_mut(&number)?.topics.insert(topic);
                }
            }
            // a goodbye, and what a client has no reason to send
            _ => return None,
        }
    }
}

fn welcome(connect: &Connect, key: &Key) -> u8 {
    let told = connect.user.as_deref().zip(connect.password.as_deref());
    match key {
        _ if connect.level != 4 => 1,
        Some((user, password)) if told != Some((user, password.as_bytes())) => 4,
        _ => 0,
    }
}

/// The next packet of a client. `patience` is how long a whole one may take.
fn packet(
    stream: &mut TcpStream,
    splitter: &mut Splitter,
    patience: Option<Duration>,
    stop: &AtomicBool,
) -> Option<Packet> {
    let begun = Instant::now();
    loop {
        match splitter.next().ok()? {
            Some(Piece::Packet(packet)) => return Some(packet),
            Some(Piece::Skipped(_)) => return None,
            None => {}
        }
        if stop.load(Ordering::Relaxed) || patience.is_some_and(|p| begun.elapsed() > p) {
            return None;
        }
        let mut buffer = [0; 4096];
        match stream.read(&mut buffer) {
            Ok(0) => return None,
            Ok(n) => splitter.push(&buffer[..n]),
            Err(e) => match e.kind() {
                ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted => {}
                _ => return None,
            },
        }
    }
}

/// Ends when nobody can send any more, or the client does not take what is sent.
fn write(mut stream: TcpStream, waiting: &Receiver<Vec<u8>>) {
    while let Ok(mut bytes) = waiting.recv() {
        // many small packets in one go
        while bytes.len() < 32 * 1024 {
            let Ok(more) = waiting.try_recv() else { break };
            bytes.extend(more);
        }
        if stream.write_all(&bytes).is_err() {
            let _ = stream.shutdown(Shutdown::Both);
            return;
        }
    }
}
