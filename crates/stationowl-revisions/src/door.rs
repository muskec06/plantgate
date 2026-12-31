// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! The way from the server to the commander, both on this computer (D-089). The commander writes
//! into `command.door` where it listens, with a key; whoever may read the data folder may ask it.
//! It shows that it knows the key before anything is told to it, because after its end another
//! program may listen at that port. The key opens nothing else: who commands proves it to the
//! commander with a password.
//!
//! Also `simulated.txt`: where the simulator answers for the devices of the plant.

#![expect(
    clippy::disallowed_methods,
    reason = "every knock has a name of its own"
)]

use crate::hash;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

pub const FILE: &str = "command.door";
pub const SIMULATED: &str = "simulated.txt";
/// Longest question or answer.
pub const LONGEST: u64 = 64 * 1024;
const CONNECT: Duration = Duration::from_secs(2);
/// The commander reads devices before it answers.
const ANSWER: Duration = Duration::from_secs(20);

/// Why there is no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    /// No commander is there; it was told nothing.
    Absent,
    /// It was asked and did not answer: nobody knows what it did.
    Unsure,
}

fn replace(path: &Path, text: &str) -> io::Result<()> {
    let draft = path.with_extension("new");
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&draft)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&draft, path)
}

/// Written by a commander that listens on this port of 127.0.0.1.
pub fn open(data: &Path, port: u16, key: &str) -> io::Result<()> {
    replace(&data.join(FILE), &format!("{port} {key}\n"))
}

/// What a commander answers to a question that nobody asked before.
pub fn proof(key: &str, question: &str) -> String {
    hash(format!("commander\n{key}\n{question}").as_bytes())
}

/// Asks the commander of a data folder. A question and its answer are short lines.
pub fn ask(data: &Path, question: &[&str]) -> Result<Vec<String>, Lost> {
    if question.iter().any(|line| line.contains(['\n', '\r'])) {
        return Err(Lost::Absent);
    }
    let Ok((stream, key)) = enter(data) else {
        return Err(Lost::Absent);
    };
    let talk = |mut stream: TcpStream| {
        let mut text = key;
        for line in question {
            text += "\n";
            text += line;
        }
        stream.write_all(text.as_bytes())?;
        stream.shutdown(Shutdown::Write)?;
        stream.set_read_timeout(Some(ANSWER))?;
        let mut answer = String::new();
        stream.take(LONGEST).read_to_string(&mut answer)?;
        Ok::<_, io::Error>(answer)
    };
    match talk(stream) {
        Ok(answer) if !answer.is_empty() => Ok(answer.lines().map(str::to_string).collect()),
        _ => Err(Lost::Unsure),
    }
}

/// A connection to a commander that has shown who it is, and the key.
fn enter(data: &Path) -> io::Result<(TcpStream, String)> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let wrong = || io::Error::from(ErrorKind::InvalidData);
    let text = fs::read_to_string(data.join(FILE))?;
    let (port, key) = text.trim_end().split_once(' ').ok_or_else(wrong)?;
    let port: u16 = port.parse().map_err(|_| wrong())?;
    let mut stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), CONNECT)?;
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(CONNECT))?;
    stream.set_read_timeout(Some(CONNECT))?;
    let time = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let nanos = time.unwrap_or_default().as_nanos();
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let question = format!("{nanos}-{}-{count}", std::process::id());
    stream.write_all(format!("{question}\n").as_bytes())?;
    let mut line = String::new();
    BufReader::new((&stream).take(200)).read_line(&mut line)?;
    if line.trim_end() == proof(key, &question) {
        Ok((stream, key.to_string()))
    } else {
        Err(wrong())
    }
}

/// Says where the simulator answers for each device; `None` where the plant is not simulated.
pub fn simulate<'a>(
    data: &Path,
    devices: Option<impl IntoIterator<Item = (&'a String, &'a String)>>,
) -> io::Result<()> {
    let path = data.join(SIMULATED);
    let Some(devices) = devices else {
        return match fs::remove_file(path) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    };
    let mut lines: Vec<String> = (devices.into_iter())
        .map(|(device, address)| format!("{device}\t{address}\n"))
        .collect();
    lines.sort();
    replace(&path, &lines.concat())
}

/// The devices that are simulated and where, as the server has last said.
pub fn simulated(data: &Path) -> io::Result<Vec<(String, String)>> {
    let text = match fs::read_to_string(data.join(SIMULATED)) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        text => text?,
    };
    let pair = |line: &str| {
        let (device, address) = line.split_once('\t')?;
        Some((device.to_string(), address.to_string()))
    };
    Ok(text.lines().filter_map(pair).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// Listens like a commander with this key and keeps what it hears.
    fn listener(key: &'static str) -> (u16, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let heard = Arc::<Mutex<Vec<String>>>::default();
        let kept = heard.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let answer = proof(key, line.trim_end());
                stream.write_all(format!("{answer}\n").as_bytes()).unwrap();
                let mut rest = String::new();
                reader.read_to_string(&mut rest).unwrap();
                let silent = rest.contains("nothing");
                kept.lock().unwrap().push(rest);
                if !silent {
                    stream.write_all(b"ok\nmore\n").unwrap();
                }
            }
        });
        (port, heard)
    }

    #[test]
    fn nothing_is_told_to_somebody_else() {
        let data = std::env::temp_dir().join(format!("stationowl-door-{}", std::process::id()));
        fs::create_dir_all(&data).unwrap();
        assert_eq!(ask(&data, &["may"]), Err(Lost::Absent), "no file");
        let (port, heard) = listener("right");
        open(&data, port, "right").unwrap();
        assert_eq!(ask(&data, &["may", "", "x"]).unwrap(), ["ok", "more"]);
        assert_eq!(ask(&data, &["nothing"]), Err(Lost::Unsure));
        assert_eq!(
            heard.lock().unwrap()[..],
            ["right\nmay\n\nx", "right\nnothing"]
        );
        assert_eq!(
            ask(&data, &["may\nenter"]),
            Err(Lost::Absent),
            "a line more"
        );

        // another program has the port now
        let (port, heard) = listener("wrong");
        open(&data, port, "right").unwrap();
        assert_eq!(ask(&data, &["enter", "a password"]), Err(Lost::Absent));
        assert!(heard.lock().unwrap().iter().all(String::is_empty));
        fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn the_simulator_is_found_and_forgotten() {
        let data = std::env::temp_dir().join(format!("stationowl-door2-{}", std::process::id()));
        fs::create_dir_all(&data).unwrap();
        let devices = [("d:502", "127.0.0.1:1"), ("/dev/a b", "127.0.0.1:2")];
        let mut devices = devices.map(|(a, b)| (a.to_string(), b.to_string()));
        simulate(&data, Some(devices.iter().map(|(a, b)| (a, b)))).unwrap();
        devices.sort();
        assert_eq!(simulated(&data).unwrap(), devices);
        let nobody = None::<Vec<(&String, &String)>>;
        simulate(&data, nobody.clone()).unwrap();
        simulate(&data, nobody).unwrap();
        assert!(simulated(&data).unwrap().is_empty());
        fs::remove_dir_all(&data).unwrap();
    }
}
