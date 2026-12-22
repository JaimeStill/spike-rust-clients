//! A service that speaks TLS, with a certificate it signed itself.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use rustls::pki_types::PrivatePkcs8KeyDer;
use rustls::{ServerConfig, ServerConnection, Stream};

use super::SOON;

pub struct Secure {
    address: SocketAddr,
    /// What a trust store is given, where a process can name its own: Linux alone.
    #[cfg(target_os = "linux")]
    certificate: String,
    asked: Receiver<bool>,
}

impl Secure {
    /// Serves one connection, and answers its request with `body`.
    pub fn new(body: &'static str) -> Self {
        let made = rcgen::generate_simple_self_signed(["127.0.0.1".to_owned()]).unwrap();
        let key = PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![made.cert.der().clone()], key.into())
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (sender, asked) = channel();
        thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            let answered = answer(socket, config, body);
            sender.send(answered.is_some()).unwrap();
        });
        Self {
            address,
            #[cfg(target_os = "linux")]
            certificate: made.cert.pem(),
            asked,
        }
    }

    pub fn url(&self) -> String {
        format!("https://{}", self.address)
    }

    /// Whether a request got through, once the connection is over.
    pub fn was_asked(&self) -> bool {
        self.asked.recv_timeout(SOON).unwrap()
    }

    /// Writes the certificate where a trust store can be read from.
    #[cfg(target_os = "linux")]
    pub fn certificate_file(&self, name: &str) -> PathBuf {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::write(&path, &self.certificate).unwrap();
        path
    }
}

fn answer(mut socket: TcpStream, config: ServerConfig, body: &str) -> Option<()> {
    let mut connection = ServerConnection::new(Arc::new(config)).unwrap();
    let mut stream = Stream::new(&mut connection, &mut socket);
    stream.read_exact(&mut [0; 4]).ok()?;
    let length = body.len();
    let head = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close";
    let text = format!("{head}\r\ncontent-length: {length}\r\n\r\n{body}");
    stream.write_all(text.as_bytes()).ok()
}
