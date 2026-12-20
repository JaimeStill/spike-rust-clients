//! One file to bring into share, and a store to bring it to.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::Duration;

use mikoshi_domain::error::Error;
use mikoshi_domain::uploads::{Cancelled, Now, Order, Placed, Reached, Uploads};
use mikoshi_fixture::store::Store;
use native_sdk::events::Reconnect;
use native_sdk::upload::Options;

use super::{SHARE, Service, context_id};

pub const TEXT: &[u8] = b"what was said on the tape";

pub struct Case {
    pub store: Store,
    pub service: Service,
    pub order: Order,
}

/// An empty folder for `test`, under the build's own folder for tests.
pub fn folder(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

impl Case {
    pub fn new(test: &str, store: Store) -> Self {
        let service = store.serve(|_, _| false);
        Self::over(test, store, service)
    }

    pub fn over(test: &str, store: Store, service: Service) -> Self {
        let path = folder(&format!("order-{test}")).join("tape.txt");
        fs::write(&path, TEXT).unwrap();
        let order = Order {
            path,
            context: context_id(SHARE),
            reached: Reached::Nothing,
        };
        Self {
            store,
            service,
            order,
        }
    }

    fn uploads(&self) -> Uploads {
        let delay = Duration::from_millis(1);
        let retry = Reconnect {
            attempts: 3,
            delay,
            longest_delay: delay,
        };
        let options = Options {
            retry,
            ..Options::default()
        };
        Uploads::new(self.service.client(), options)
    }

    pub fn send(&self, order: &Order) -> (Result<Placed, Error>, Vec<Now>) {
        let (sender, told) = channel();
        let uploads = self.uploads();
        let sent = uploads.send(order, move |now| _ = sender.send(now));
        (self.service.wait(sent), told.iter().collect())
    }

    pub fn cancel(&self, order: &Order) -> Result<Cancelled, Error> {
        self.service.wait(self.uploads().cancel(order))
    }

    /// The order as far as it was told to be.
    pub fn reached(&self, told: &[Now]) -> Order {
        Order {
            reached: told.last().unwrap().reached.clone(),
            ..self.order.clone()
        }
    }

    pub fn lines(&self) -> Vec<String> {
        let requests = self.service.arrived().into_iter();
        requests.map(|request| request.line).collect()
    }
}
