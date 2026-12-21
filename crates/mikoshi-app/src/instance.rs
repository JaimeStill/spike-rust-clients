//! One copy of the app for each person: a second launch hands over to the one running, so that two copies never
//! write one settings file. It is the only way two copies speak (0006).
//!
//! **Owns** a socket in the person's state folder while the app runs, and removes it at shutdown. A socket that a
//! crashed copy left answers nobody, and is taken over. On a system without local sockets every launch runs.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use crate::lifecycle::{Failure, Shutdown, Start};

/// What a second launch sends.
const RAISE: &[u8] = b"raise\n";

/// The claim on being the one copy, and what it does when another launch hands over.
pub struct Instance {
    path: PathBuf,
    raise: Arc<dyn Fn() + Send + Sync>,
    listening: Option<(Arc<AtomicBool>, JoinHandle<()>)>,
}

impl Instance {
    /// The claim on the socket at `path`. `raise` is called on another thread whenever a later launch hands over to
    /// this one; it must not block.
    pub fn new(path: impl Into<PathBuf>, raise: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            path: path.into(),
            raise: Arc::new(raise),
            listening: None,
        }
    }

    /// Where the socket is.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[cfg(unix)]
mod local {
    use std::io::{ErrorKind, Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use super::RAISE;

    /// How long a running copy has to take a handover.
    const PATIENCE: Duration = Duration::from_secs(2);

    /// Hands this launch to a copy listening at `path`. `false` when none is.
    pub fn hand_over(path: &Path) -> bool {
        let Ok(mut stream) = UnixStream::connect(path) else {
            return false;
        };
        _ = stream.set_write_timeout(Some(PATIENCE));
        stream.write_all(RAISE).is_ok()
    }

    /// Listens at `path`, taking over a socket that nobody answers.
    pub fn listen(path: &Path) -> std::io::Result<UnixListener> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        match UnixListener::bind(path) {
            Err(error) if error.kind() == ErrorKind::AddrInUse => {
                // Nobody answered it a moment ago, so a crashed copy left it.
                std::fs::remove_file(path)?;
                UnixListener::bind(path)
            }
            bound => bound,
        }
    }

    /// Calls `raise` for each launch handed over, until `is_over`.
    pub fn serve(
        listener: &UnixListener,
        is_over: &AtomicBool,
        raise: &Arc<dyn Fn() + Send + Sync>,
    ) {
        for stream in listener.incoming() {
            if is_over.load(Ordering::Acquire) {
                return;
            }
            let Ok(mut stream) = stream else { continue };
            _ = stream.set_read_timeout(Some(PATIENCE));
            let mut said = [0; RAISE.len()];
            if stream.read_exact(&mut said).is_ok() && said == RAISE {
                raise();
            }
        }
    }

    /// Wakes the listener so that it sees it is over.
    pub fn wake(path: &Path) {
        _ = UnixStream::connect(path);
    }
}

#[cfg(unix)]
impl Start for Instance {
    /// Hands over to a running copy, which [`Failure::HandedOver`] says, or becomes the one copy.
    fn start(&mut self) -> Result<(), Failure> {
        if local::hand_over(&self.path) {
            return Err(Failure::HandedOver);
        }
        let listener = local::listen(&self.path).map_err(|error| {
            Failure::Failed(format!("can't claim {}: {error}", self.path.display()))
        })?;
        let is_over = Arc::new(AtomicBool::new(false));
        let (over, raise) = (Arc::clone(&is_over), Arc::clone(&self.raise));
        let thread = std::thread::Builder::new()
            .name("mikoshi-instance".to_owned())
            .spawn(move || local::serve(&listener, &over, &raise))
            .map_err(|error| Failure::Failed(format!("can't listen for launches: {error}")))?;
        self.listening = Some((is_over, thread));
        Ok(())
    }
}

#[cfg(unix)]
impl Shutdown for Instance {
    /// Stops listening, and removes the socket, so that the next launch runs.
    fn shutdown(&mut self) -> Result<(), Failure> {
        if let Some((is_over, thread)) = self.listening.take() {
            is_over.store(true, Ordering::Release);
            local::wake(&self.path);
            _ = thread.join();
            std::fs::remove_file(&self.path).map_err(|error| {
                Failure::Failed(format!("can't let go of {}: {error}", self.path.display()))
            })?;
        }
        Ok(())
    }
}

#[cfg(not(unix))]
impl Start for Instance {
    /// Every launch runs here: there is no local socket to hand over through.
    fn start(&mut self) -> Result<(), Failure> {
        _ = (&self.raise, &self.listening);
        Ok(())
    }
}

#[cfg(not(unix))]
impl Shutdown for Instance {
    fn shutdown(&mut self) -> Result<(), Failure> {
        Ok(())
    }
}
