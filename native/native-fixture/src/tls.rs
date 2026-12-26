//! TLS in front of a service on loopback, with certificates of an authority of a test's own.
//!
//! An [`Authority`] is made anew and lives in memory, its key too: only what a store is to trust, [`Authority::pem`], is
//! ever written. A [`Relay`] shows a certificate and passes what comes on to the service behind it as it is, streams
//! among it, and counts what it was sent once a handshake was over.

use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, DnType, ExtendedKeyUsagePurpose, IsCa,
    KeyPair, KeyUsagePurpose,
};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection};

use crate::server::SOON;

const DAY: Duration = Duration::from_secs(24 * 3600);

/// When a certificate is valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Valid {
    /// From yesterday, for a month.
    Now,
    /// Until yesterday.
    Before,
    /// From tomorrow.
    Later,
}

/// Signs certificates that nobody trusts until a store holds its own.
#[derive(Debug)]
pub struct Authority {
    issuer: CertifiedIssuer<'static, KeyPair>,
    name: String,
}

impl Default for Authority {
    fn default() -> Self {
        Self::new()
    }
}

impl Authority {
    /// One that no other test has, by its key and by its name.
    pub fn new() -> Self {
        let name = format!("A test's authority {}", since_epoch().as_nanos());
        let mut params = CertificateParams::new([]).unwrap();
        params.distinguished_name.push(DnType::CommonName, &*name);
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        set_time(&mut params, since_epoch() - DAY * 60, DAY * 120);
        let issuer = CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap();
        Self { issuer, name }
    }

    /// Its common name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its own certificate, for a store that is to trust it.
    pub fn pem(&self) -> String {
        self.issuer.pem()
    }

    /// A certificate for the service at `host`, a name or an address. It is as short as Apple asks of one (support.apple.com
    /// 103769): at most 825 days.
    pub fn sign(&self, host: &str, valid: Valid) -> Shown {
        let mut params = CertificateParams::new([host.to_owned()]).unwrap();
        params.distinguished_name.push(DnType::CommonName, host);
        params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        params.use_authority_key_identifier_extension = true;
        let from = match valid {
            Valid::Now => since_epoch() - DAY,
            Valid::Before => since_epoch() - DAY * 31,
            Valid::Later => since_epoch() + DAY,
        };
        set_time(&mut params, from, DAY * 30);
        let key = KeyPair::generate().unwrap();
        let certificate = params.signed_by(&key, &self.issuer).unwrap();
        Shown::new(vec![certificate.der().clone()], &key)
    }

    /// The same, shown with the authority's own certificate after it, as many services do.
    pub fn sign_with_own(&self, host: &str) -> Shown {
        let mut shown = self.sign(host, Valid::Now);
        shown.chain.push(self.issuer.der().clone());
        shown
    }
}

fn since_epoch() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap()
}

fn set_time(params: &mut CertificateParams, from: Duration, length: Duration) {
    params.not_before = rcgen::date_time_ymd(1970, 1, 1) + from;
    params.not_after = params.not_before + length;
}

/// A certificate with its key, as a relay shows it.
#[derive(Debug)]
pub struct Shown {
    chain: Vec<CertificateDer<'static>>,
    key: PrivatePkcs8KeyDer<'static>,
}

impl Shown {
    fn new(chain: Vec<CertificateDer<'static>>, key: &KeyPair) -> Self {
        let key = PrivatePkcs8KeyDer::from(key.serialize_der());
        Self { chain, key }
    }

    fn config(self) -> Arc<ServerConfig> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(self.chain, self.key.into())
            .unwrap();
        Arc::new(config)
    }
}

/// Speaks TLS on loopback, and passes what it is sent on to a service that doesn't.
#[derive(Debug)]
pub struct Relay {
    address: SocketAddr,
    config: Arc<Mutex<Arc<ServerConfig>>>,
    endings: Receiver<usize>,
}

impl Relay {
    /// One before the service at `behind`, on a port that is free.
    pub fn new(behind: SocketAddr, shown: Shown) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let config = Arc::new(Mutex::new(shown.config()));
        let (ended, endings) = channel();
        let shows = Arc::clone(&config);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let (stream, ended) = (stream.unwrap(), ended.clone());
                let config = Arc::clone(&shows.lock().unwrap());
                thread::spawn(move || pass(&stream, config, behind, &ended));
            }
        });
        Self {
            address,
            config,
            endings,
        }
    }

    /// Shows another certificate from the next connection on, as a service does whose certificate was renewed.
    pub fn show(&self, shown: Shown) {
        *self.config.lock().unwrap() = shown.config();
    }

    /// The API's base URL by `host`, which has to lead to this machine.
    pub fn url(&self, host: &str) -> String {
        format!("https://{host}:{}/api", self.address.port())
    }

    /// How many bytes the next connection to end brought after its handshake, once it has ended.
    pub fn was_sent(&self) -> usize {
        self.endings.recv_timeout(SOON).unwrap()
    }
}

fn pass(client: &TcpStream, config: Arc<ServerConfig>, behind: SocketAddr, ended: &Sender<usize>) {
    let connection = Mutex::new(ServerConnection::new(config).unwrap());
    let mut sent = 0;
    let mut service: Option<TcpStream> = None;
    thread::scope(|scope| {
        let mut bytes = [0; 16 << 10];
        while let Ok(length @ 1..) = (&*client).read(&mut bytes) {
            let Some(plain) = opened(&connection, client, &bytes[..length]) else {
                break;
            };
            if plain.is_empty() {
                continue;
            }
            sent += plain.len();
            let service = service.get_or_insert_with(|| {
                let service = TcpStream::connect(behind).unwrap();
                let answers = service.try_clone().unwrap();
                let connection = &connection;
                scope.spawn(move || pass_back(answers, connection, client));
                service
            });
            if service.write_all(&plain).is_err() {
                break;
            }
        }
        // It ends the thread that passes back, which the scope waits for.
        for stream in [Some(client), service.as_ref()].into_iter().flatten() {
            _ = stream.shutdown(Shutdown::Both);
        }
    });
    _ = ended.send(sent);
}

/// What `sealed` holds, or nothing where the client ended the connection or refused the certificate. The connection is held
/// only here and in [`pass_back`], and never while a read waits, so neither way waits for the other.
fn opened(
    connection: &Mutex<ServerConnection>,
    mut client: &TcpStream,
    mut sealed: &[u8],
) -> Option<Vec<u8>> {
    let mut connection = connection.lock().unwrap();
    let mut plain = Vec::new();
    while !sealed.is_empty() {
        connection.read_tls(&mut sealed).ok()?;
        let state = connection.process_new_packets();
        while connection.wants_write() {
            connection.write_tls(&mut client).ok()?;
        }
        let mut part = vec![0; state.ok()?.plaintext_bytes_to_read()];
        connection.reader().read_exact(&mut part).ok()?;
        plain.append(&mut part);
    }
    Some(plain)
}

fn pass_back(mut service: TcpStream, connection: &Mutex<ServerConnection>, mut client: &TcpStream) {
    let mut bytes = [0; 16 << 10];
    loop {
        let length = service.read(&mut bytes).unwrap_or(0);
        let mut connection = connection.lock().unwrap();
        if length == 0 {
            connection.send_close_notify();
        }
        // It is all sent before the next, so none of it is ever too much to keep.
        let is_kept = connection.writer().write_all(&bytes[..length]).is_ok();
        while connection.wants_write() {
            if connection.write_tls(&mut client).is_err() {
                return;
            }
        }
        if length == 0 || !is_kept {
            _ = client.shutdown(Shutdown::Write);
            return;
        }
    }
}
