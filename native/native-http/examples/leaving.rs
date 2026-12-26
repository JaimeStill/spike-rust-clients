//! A hunt for issue 246, on a throwaway branch: a process that ends while the client's threads begin a TLS handshake.
//! usage: leaving closed|kept return|exit MICROSECONDS. `closed` drops the runtime as the app does, `kept` leaves it running.
use std::process::ExitCode;
use std::time::Duration;

use native_core::request::Access;
use native_http::client::{Client, Options};
use native_http::runtime::Runtime;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let wait = Duration::from_micros(args[2].parse().unwrap());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("https://{}/api", listener.local_addr().unwrap());
    let client = Client::new(&url, Access::ReadOnly, Options::default()).unwrap();
    let runtime = Runtime::new().unwrap();
    let tasks: Vec<_> = (0..4)
        .map(|_| {
            let client = client.clone();
            runtime.spawn(async move {
                _ = client.get::<u32>(&["x"], &[]).await;
            })
        })
        .collect();
    std::thread::sleep(wait);
    if args[0] == "closed" {
        drop(tasks);
        drop(runtime);
    } else {
        std::mem::forget((tasks, runtime));
    }
    if args[1] == "exit" {
        std::process::exit(0);
    }
    ExitCode::SUCCESS
}
