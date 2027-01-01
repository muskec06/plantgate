// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! TLS below MQTT, with rustls (D-110). The certificate of a broker is always checked: against its
//! name, the time and an authority. There is no way around that in here, and there shall be none.

#![expect(clippy::disallowed_methods, reason = "a broker may not answer")]

use crate::client::Error;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, ServerName};
use rustls::{AlertDescription, CertificateError, ClientConfig, ClientConnection, RootCertStore};
use std::fmt;
use std::io::{self, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Where systems keep the authorities that they trust, in one file.
const SYSTEM: [&str; 4] = [
    // Debian, Ubuntu, Arch, Alpine
    "/etc/ssl/certs/ca-certificates.crt",
    // Fedora, Red Hat
    "/etc/pki/tls/certs/ca-bundle.crt",
    // SUSE
    "/etc/ssl/ca-bundle.pem",
    // macOS
    "/etc/ssl/cert.pem",
];

/// The authorities whose word about a broker counts.
#[derive(Clone, Debug)]
pub struct Trust(Arc<ClientConfig>);

impl Trust {
    /// Those that this computer trusts.
    pub fn system() -> Result<Trust, String> {
        let found = SYSTEM.iter().find(|path| Path::new(path).is_file());
        let path = found.ok_or(
            "this system has no file of trusted authorities where one is known; name one yourself",
        )?;
        let mut roots = RootCertStore::empty();
        // among so many a strange one does no harm: it is just not trusted
        roots.add_parsable_certificates(certificates(Path::new(path))?);
        Trust::of(roots)
    }

    /// Only those in a file (PEM), for a plant that has an authority of its own.
    pub fn file(path: &Path) -> Result<Trust, String> {
        let mut roots = RootCertStore::empty();
        for certificate in certificates(path)? {
            let added = roots.add(certificate);
            added.map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Trust::of(roots)
    }

    fn of(roots: RootCertStore) -> Result<Trust, String> {
        let methods = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = ClientConfig::builder_with_provider(methods)
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_root_certificates(roots)
            .with_no_client_auth();
        Ok(Trust(Arc::new(config)))
    }
}

fn certificates(path: &Path) -> Result<Vec<CertificateDer<'static>>, String> {
    let wrong = |why: &dyn fmt::Display| format!("{}: {why}", path.display());
    let text = std::fs::read(path).map_err(|e| wrong(&e))?;
    let all: Result<Vec<_>, _> = CertificateDer::pem_slice_iter(&text).collect();
    let all = all.map_err(|e| wrong(&e))?;
    if all.is_empty() {
        return Err(wrong(
            &"no certificate in it; it has to begin with -----BEGIN CERTIFICATE-----",
        ));
    }
    Ok(all)
}

/// Why nothing is said to this broker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Distrust {
    /// The certificate is for these names, and the broker was called otherwise.
    Name {
        asked: String,
        valid_for: Vec<String>,
    },
    /// So many days ago.
    Expired(u64),
    /// It begins in the future; mostly a clock is wrong.
    Early,
    /// Signed by nobody who is trusted.
    Authority,
    /// The broker shows the certificate of an authority as its own.
    IsAuthority,
    /// Whoever answers there does not speak TLS.
    NoTls,
    /// Only a version or a method that is not safe any more.
    Old,
    /// The broker wants a certificate from us as well.
    WantsOurs,
    Other(String),
}

impl fmt::Display for Distrust {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Distrust::Name { asked, valid_for } => {
                write!(f, "the certificate of the broker is not for {asked}, ")?;
                match valid_for.as_slice() {
                    [] => f.write_str("it names nobody (subjectAltName is missing)"),
                    // some have hundreds
                    names => {
                        let more = if names.len() > SHOWN { " and others" } else { "" };
                        let names = names[..names.len().min(SHOWN)].join(", ");
                        write!(f, "but for {names}{more}")
                    }
                }
            }
            Distrust::Expired(days) => {
                let days = match days {
                    0 => "less than a day".to_string(),
                    1 => "1 day".to_string(),
                    days => format!("{days} days"),
                };
                write!(f, "the certificate of the broker expired {days} ago")
            }
            Distrust::Early => f.write_str(
                "the certificate of the broker is not valid yet: look at the clock of this computer",
            ),
            Distrust::Authority => {
                f.write_str("the certificate of the broker is signed by nobody who is trusted here")
            }
            Distrust::IsAuthority => f.write_str(
                "the broker shows the certificate of an authority as its own: \
                 it needs one that this authority has signed",
            ),
            Distrust::NoTls => f.write_str("whoever answers there does not speak TLS"),
            Distrust::Old => f.write_str("the broker speaks neither TLS 1.2 nor 1.3 as we do"),
            Distrust::WantsOurs => {
                f.write_str("the broker wants a certificate of the client; stationowl has none")
            }
            Distrust::Other(why) => write!(f, "TLS: {why}"),
        }
    }
}

/// `DnsName("broker.example")` without its wrapping. A stranger wrote the name, so nothing that a
/// terminal could take for a command stays in it.
fn plain(name: &str) -> String {
    let inner = name.split_once('(').and_then(|(_, n)| n.strip_suffix(')'));
    let inner = inner.unwrap_or(name).trim_matches('"');
    let safe = inner.chars().filter(|c| !c.is_control());
    safe.take(LONGEST_NAME).collect()
}

/// How many names of a certificate a message tells.
const SHOWN: usize = 5;
/// Of a host, as DNS allows it.
const LONGEST_NAME: usize = 253;

impl Distrust {
    fn of(e: rustls::Error) -> Distrust {
        use rustls::Error as E;
        match e {
            E::InvalidCertificate(why) => Distrust::certificate(why),
            E::InvalidMessage(_) | E::InappropriateMessage { .. } => Distrust::NoTls,
            E::AlertReceived(AlertDescription::ProtocolVersion) | E::PeerIncompatible(_) => {
                Distrust::Old
            }
            E::AlertReceived(AlertDescription::CertificateRequired) => Distrust::WantsOurs,
            E::AlertReceived(why) => Distrust::Other(format!("the broker says {why:?}")),
            e => Distrust::Other(e.to_string()),
        }
    }

    fn certificate(why: CertificateError) -> Distrust {
        use CertificateError as C;
        match why {
            C::NotValidForNameContext {
                expected,
                presented,
            } => Distrust::Name {
                asked: expected.to_str().into_owned(),
                valid_for: presented.iter().map(|name| plain(name)).collect(),
            },
            C::ExpiredContext { time, not_after } => {
                let ago = time.as_secs().saturating_sub(not_after.as_secs());
                Distrust::Expired(ago / 86_400)
            }
            C::NotValidYet | C::NotValidYetContext { .. } => Distrust::Early,
            // the second: an authority of the same name, made again with another key
            C::UnknownIssuer | C::BadSignature => Distrust::Authority,
            C::Other(why) if why.to_string().contains("CaUsedAsEndEntity") => Distrust::IsAuthority,
            why => Distrust::Other(why.to_string()),
        }
    }
}

/// A connection to a broker whose certificate was checked.
pub(crate) struct Secure {
    tls: ClientConnection,
    stream: TcpStream,
}

impl Secure {
    /// Greets; the whole greeting may take until the deadline.
    pub fn greet(
        stream: TcpStream,
        trust: &Trust,
        name: &str,
        deadline: Instant,
    ) -> Result<Secure, Error> {
        let known = ServerName::try_from(name.to_string());
        let wrong = |_| Distrust::Other(format!("no certificate can be for the name '{name}'"));
        let known = known.map_err(|e| Error::Distrust(wrong(e)))?;
        let tls = ClientConnection::new(trust.0.clone(), known);
        let tls = tls.map_err(|e| Error::Distrust(Distrust::of(e)))?;
        let mut secure = Secure { tls, stream };
        while secure.tls.is_handshaking() {
            let left = deadline.saturating_duration_since(Instant::now());
            // a broker without TLS waits for more, or hangs up
            let ended = left.is_zero()
                || match secure.flush().and_then(|()| secure.take(left)) {
                    Ok(()) => false,
                    Err(Error::Io(e)) if gone(&e) => true,
                    Err(e) => return Err(e),
                };
            if ended {
                return Err(Error::Distrust(Distrust::NoTls));
            }
        }
        secure.flush()?;
        Ok(secure)
    }

    /// One read from the network, and what it means for TLS.
    fn take(&mut self, wait: Duration) -> Result<(), Error> {
        self.stream.set_read_timeout(Some(wait))?;
        match self.tls.read_tls(&mut self.stream) {
            Ok(0) => return Err(Error::Io(ErrorKind::UnexpectedEof.into())),
            Ok(_) => {}
            Err(e) if again(&e) => return Ok(()),
            Err(e) => return Err(Error::Io(e)),
        }
        if let Err(e) = self.tls.process_new_packets() {
            // the broker is told why, if it still listens
            let _ = self.flush();
            return Err(Error::Distrust(Distrust::of(e)));
        }
        Ok(())
    }

    /// Something that the broker said, or `None` when nothing came within `wait`; it may also be
    /// `None` before that, when what came was not for us.
    pub fn read(&mut self, buffer: &mut [u8], wait: Duration) -> Result<Option<usize>, Error> {
        if let Some(n) = self.ready(buffer)? {
            return Ok(Some(n));
        }
        self.take(wait)?;
        // an answer to that, such as new keys, goes with the next ping
        self.ready(buffer)
    }

    fn ready(&mut self, buffer: &mut [u8]) -> Result<Option<usize>, Error> {
        match self.tls.reader().read(buffer) {
            Ok(n) => Ok(Some(n)),
            Err(e) if again(&e) => Ok(None),
            Err(e) => Err(Error::Io(e)),
        }
    }

    pub fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.tls.writer().write_all(bytes)?;
        while self.tls.wants_write() {
            self.tls.write_tls(&mut self.stream)?;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), Error> {
        Ok(self.write(&[])?)
    }

    /// Says that nothing more comes, so that the end cannot be taken for a cut line.
    pub fn close(&mut self) {
        self.tls.send_close_notify();
        let _ = self.flush();
    }
}

/// Nothing came in time.
pub(crate) fn again(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
    )
}

fn gone(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        ErrorKind::UnexpectedEof | ErrorKind::ConnectionReset | ErrorKind::BrokenPipe
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_strangers_are_told_without_their_tricks() {
        assert_eq!(plain("DnsName(\"a.b\")"), "a.b");
        assert_eq!(plain("IpAddress(10.0.0.7)"), "10.0.0.7");
        assert_eq!(plain("DirectoryName"), "DirectoryName");
        assert_eq!(plain("DnsName(\"a\u{1b}[2J\nb\")"), "a[2Jb");
        assert_eq!(plain(&"x".repeat(9999)).len(), 253);
        let many = Distrust::Name {
            asked: "a".into(),
            valid_for: vec!["b".into(); 6],
        };
        assert!(
            many.to_string()
                .ends_with("but for b, b, b, b, b and others")
        );
    }
}
