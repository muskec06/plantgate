// Copyright (C) 2026 Mustafa Keceli. All rights reserved.
// Proprietary: see LICENSE.
//! TLS in front of our broker, which has none, with certificates that are made while a test runs.
//! Also used by the tests of stationowl-runtime.

use rcgen::{BasicConstraints, CertificateParams, CertifiedIssuer, IsCa, KeyPair};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::{RootCertStore, ServerConfig, ServerConnection, SupportedProtocolVersion};
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

pub type Authority = CertifiedIssuer<'static, KeyPair>;

pub fn authority(name: &str) -> Authority {
    let mut params = CertificateParams::new([]).unwrap();
    let kind = rcgen::DnType::CommonName;
    params.distinguished_name.push(kind, name);
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap()
}

/// The one that the client is told to trust.
pub fn ours() -> &'static Authority {
    static OURS: OnceLock<Authority> = OnceLock::new();
    OURS.get_or_init(|| authority("ours"))
}

/// A file of its own that goes with the value.
pub struct File(pub PathBuf);

impl File {
    pub fn new(name: &str, text: &str) -> File {
        let name = format!("stationowl-{}-{name}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::write(&path, text).unwrap();
        File(path)
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A certificate and its key.
pub type Shown = (CertificateDer<'static>, KeyPair);

pub fn shown(names: &[&str], by: &Authority, change: impl FnOnce(&mut CertificateParams)) -> Shown {
    let names: Vec<String> = names.iter().map(ToString::to_string).collect();
    let mut params = CertificateParams::new(names).unwrap();
    change(&mut params);
    let key = KeyPair::generate().unwrap();
    let certificate = params.signed_by(&key, by).unwrap();
    (certificate.der().clone(), key)
}

/// TLS in front of a broker without it, for one connection after the other.
pub struct Front {
    pub address: SocketAddr,
    /// Bytes that came for the broker.
    pub came: Arc<AtomicUsize>,
    /// Connections that the client has ended as TLS wants it.
    pub ended: Arc<AtomicUsize>,
}

pub fn front(
    behind: SocketAddr,
    (certificate, key): Shown,
    versions: &[&'static SupportedProtocolVersion],
    clients: Option<&Authority>,
) -> Front {
    let methods = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ServerConfig::builder_with_provider(methods.clone())
        .with_protocol_versions(versions)
        .unwrap();
    let config = match clients {
        None => config.with_no_client_auth(),
        Some(authority) => {
            let mut roots = RootCertStore::empty();
            roots.add(authority.der().clone()).unwrap();
            let verifier = rustls::server::WebPkiClientVerifier::builder_with_provider(
                Arc::new(roots),
                methods,
            );
            config.with_client_cert_verifier(verifier.build().unwrap())
        }
    };
    let key = PrivatePkcs8KeyDer::from(key.serialize_der());
    let config = config.with_single_cert(vec![certificate], key.into());
    let config = Arc::new(config.unwrap());
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let came = Arc::new(AtomicUsize::new(0));
    let ended = Arc::new(AtomicUsize::new(0));
    let counts = (came.clone(), ended.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let tls = ServerConnection::new(config.clone()).unwrap();
            // a connection that fails just ends
            let _ = carry(tls, stream.unwrap(), behind, &counts);
        }
    });
    Front {
        address,
        came,
        ended,
    }
}

fn carry(
    mut tls: ServerConnection,
    mut outside: TcpStream,
    behind: SocketAddr,
    (came, ended): &(Arc<AtomicUsize>, Arc<AtomicUsize>),
) -> std::io::Result<()> {
    let mut inside = TcpStream::connect(behind)?;
    inside.set_read_timeout(Some(Duration::from_millis(2)))?;
    outside.set_read_timeout(Some(Duration::from_millis(2)))?;
    let quiet = |e: &std::io::Error| matches!(e.kind(), ErrorKind::WouldBlock);
    let mut buffer = [0; 64 * 1024];
    let mut over = false;
    loop {
        while tls.wants_write() {
            tls.write_tls(&mut outside)?;
        }
        match tls.read_tls(&mut outside) {
            // also after the word for the end, which the reader then tells from a cut line
            Ok(0) => {
                let ends = tls.reader().read(&mut buffer).is_ok_and(|n| n == 0);
                ended.fetch_add(usize::from(ends), Ordering::Relaxed);
                return Ok(());
            }
            Ok(_) => {
                if let Err(e) = tls.process_new_packets() {
                    let _ = tls.write_tls(&mut outside);
                    return Err(std::io::Error::other(e));
                }
            }
            Err(e) if quiet(&e) => {}
            Err(e) => return Err(e),
        }
        match tls.reader().read(&mut buffer) {
            Ok(0) => {
                ended.fetch_add(1, Ordering::Relaxed);
                return Ok(());
            }
            Ok(n) => {
                came.fetch_add(n, Ordering::Relaxed);
                let _ = inside.write_all(&buffer[..n]);
            }
            Err(e) if quiet(&e) => {}
            Err(e) => return Err(e),
        }
        if tls.is_handshaking() || over {
            continue;
        }
        match inside.read(&mut buffer) {
            Ok(0) => {
                // the client may have more to say
                tls.send_close_notify();
                over = true;
            }
            Ok(n) => tls.writer().write_all(&buffer[..n])?,
            Err(e) if quiet(&e) => {}
            Err(e) => return Err(e),
        }
    }
}
