// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! A running server, asked over HTTP on this computer (or through a tunnel that ends here).

use stationowl_core::model::Alarm;
use std::io::{Error, Read, Result, Write};
use std::net::{Shutdown, SocketAddr, TcpStream};
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(10);

/// What a server said about itself.
pub struct Running {
    /// The text of its plant.
    pub model: String,
    /// Alarms that are not normal: id, state, whether shelved.
    alarms: Vec<(String, String, bool)>,
}

impl Running {
    /// Why somebody would miss this alarm now.
    pub fn concern(&self, alarm: &Alarm) -> Option<String> {
        let mut all = self.alarms.iter();
        let (id, state, shelved) = all.find(|(id, ..)| id == alarm.id.as_str())?;
        let shelved = if *shelved { ", shelved" } else { "" };
        Some(format!("{id} is {state}{shelved} now and would vanish"))
    }
}

/// Dropping it signs out.
pub struct Server {
    address: SocketAddr,
    /// `name=value` of the session.
    cookie: String,
}

impl Server {
    /// Only this computer: a password must not cross a network unprotected (D-052).
    fn new(text: &str) -> Result<Server> {
        let place = text.strip_prefix("http://").unwrap_or(text);
        let place = place
            .trim_end_matches('/')
            .replace("localhost", "127.0.0.1");
        match place.parse::<SocketAddr>() {
            Ok(address) if address.ip().is_loopback() => Ok(Server {
                address,
                cookie: String::new(),
            }),
            Ok(_) => Err(Error::other(
                "only 127.0.0.1 is asked; for another computer: ssh -L 8420:127.0.0.1:8420 <it>",
            )),
            Err(_) => Err(Error::other("an address is like 127.0.0.1:8420")),
        }
    }

    /// Signs in when the server wants that.
    pub fn open(
        address: &str,
        user: Option<&str>,
        password: impl FnOnce() -> Result<String>,
    ) -> Result<Server> {
        let mut server = Server::new(address)?;
        if server.get("/api/model")?.0 == 401 {
            let Some(name) = user else {
                return Err(Error::other("one must sign in there: --user <name>"));
            };
            server.sign_in(name, &password()?)?;
        }
        Ok(server)
    }

    /// The number and the text of the revision before the one that runs.
    pub fn before(&mut self) -> Result<(u32, String)> {
        let table = self.good("/api/revisions?format=csv")?;
        let number = |line: &str| line.split(',').next()?.parse::<u32>().ok();
        let numbers: Vec<u32> = table.lines().skip(1).filter_map(number).collect();
        let Some(number) = numbers.len().checked_sub(2).map(|i| numbers[i]) else {
            return Err(Error::other("there is no revision before this one"));
        };
        let text = self.good(&format!("/api/model?revision={number}"))?;
        Ok((number, text))
    }

    /// Lets the server run a model instead of the one that is known here.
    pub fn apply(&mut self, old: &str, new: &str, reason: &str, by: &str) -> Result<String> {
        let body = format!(
            "{{\"model\":{},\"after\":{},\"reason\":{},\"by\":{}}}",
            quoted(new),
            quoted(&stationowl_revisions::id(old)),
            quoted(reason),
            quoted(by)
        );
        match self.post("/api/model", &body)? {
            (200, told) => {
                let number = told
                    .split_once("\"revision\":")
                    .map_or("", |(_, rest)| rest);
                let end = number.find(|c: char| !c.is_ascii_digit());
                Ok(number[..end.unwrap_or(number.len())].to_string())
            }
            (_, why) => Err(Error::other(why.trim().to_string())),
        }
    }

    pub fn running(&mut self) -> Result<Running> {
        let model = self.good("/api/model")?;
        let table = self.good("/api/alarms?format=csv")?;
        // the first three columns are never quoted
        let row = |line: &str| {
            let mut cells = line.split(',').map(str::to_string);
            Some((cells.next()?, cells.next()?, !cells.next()?.is_empty()))
        };
        let alarms = table.lines().skip(1).filter_map(row).collect();
        Ok(Running { model, alarms })
    }

    pub fn good(&mut self, target: &str) -> Result<String> {
        match self.get(target)? {
            (200, body) => Ok(body),
            (404, _) => Err(Error::other(format!(
                "it does not know {target}; is it an older version?"
            ))),
            (status, body) => Err(Error::other(format!("{target}: {status} {}", body.trim()))),
        }
    }

    fn sign_in(&mut self, name: &str, password: &str) -> Result<()> {
        let body = format!(
            "{{\"name\":{},\"password\":{}}}",
            quoted(name),
            quoted(password)
        );
        match self.post("/api/session", &body)? {
            (200, _) => Ok(()),
            (_, why) => Err(Error::other(why.trim().to_string())),
        }
    }

    fn get(&mut self, target: &str) -> Result<(u16, String)> {
        self.send("GET", target, "")
    }

    fn post(&mut self, target: &str, body: &str) -> Result<(u16, String)> {
        self.send("POST", target, body)
    }

    fn send(&mut self, method: &str, target: &str, body: &str) -> Result<(u16, String)> {
        let mut stream = TcpStream::connect_timeout(&self.address, WAIT)?;
        stream.set_read_timeout(Some(WAIT))?;
        stream.set_write_timeout(Some(WAIT))?;
        let (host, length) = (self.address, body.len());
        let mut head = format!("{method} {target} HTTP/1.1\r\nHost: {host}\r\n");
        if !self.cookie.is_empty() {
            head += &format!("Cookie: {}\r\n", self.cookie);
        }
        if method == "POST" {
            head += &format!("Origin: http://{host}\r\nContent-Type: application/json\r\n");
            head += &format!("Content-Length: {length}\r\n");
        }
        stream.write_all(format!("{head}\r\n{body}").as_bytes())?;
        stream.shutdown(Shutdown::Write)?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        let strange = || Error::other("this is not a stationowl server");
        let (head, body) = answer.split_once("\r\n\r\n").ok_or_else(strange)?;
        let status = head.split(' ').nth(1).and_then(|s| s.parse().ok());
        for (name, value) in head.lines().filter_map(|l| l.split_once(':')) {
            // half a plant would look like a changed one
            if name.eq_ignore_ascii_case("content-length") && value.trim().parse() != Ok(body.len())
            {
                return Err(Error::other("the answer was cut off"));
            }
            if name.eq_ignore_ascii_case("set-cookie") {
                let pair = value.split(';').next().unwrap_or_default();
                self.cookie = pair.trim().to_string();
            }
        }
        Ok((status.ok_or_else(strange)?, body.to_string()))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if !self.cookie.is_empty() {
            // a session that cannot be ended here ends by itself
            let _ = self.post("/api/session/end", "{}");
        }
    }
}

/// A JSON string.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}
