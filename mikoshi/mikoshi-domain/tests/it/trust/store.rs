//! What the system trusts, changed on a runner of GitHub's, which is thrown away after its job, and on no other machine.
//!
//! Each system's own tool adds the authority for all its users, by its administrator, which a runner is without being asked:
//! `update-ca-certificates` on Debian and Ubuntu, `security` on macOS, `certutil` on Windows.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use mikoshi_fixture::tls::Authority;

/// The longest that one of them may take.
const LIMIT: Duration = Duration::from_secs(60);

/// Ends the test anywhere but on a runner that GitHub hosts, in the one step that asks for this.
pub fn is_a_runners() {
    // GitHub sets the first two (docs.github.com, "Variables reference"), a runner of one's own has another word in the
    // second, and scripts/check/trust.sh sets the third.
    for (name, value) in [
        ("GITHUB_ACTIONS", "true"),
        ("RUNNER_ENVIRONMENT", "github-hosted"),
        ("TRUST_STORE_MAY_CHANGE", "yes"),
    ] {
        let has = std::env::var(name).is_ok_and(|it| it == value);
        assert!(
            has,
            "this test changes what the system trusts, and runs on a GitHub runner alone: {name} isn't {value}"
        );
    }
}

/// An authority that the system trusts for as long as this lives.
pub struct Trusted {
    name: String,
    file: PathBuf,
}

impl Trusted {
    pub fn add(authority: &Authority) -> Self {
        is_a_runners();
        let file = format!("authority-{}.crt", std::process::id());
        let file = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(file);
        std::fs::write(&file, authority.pem()).unwrap();
        // It is there before the store is touched, so that a tool that fails half way is cleaned up after too.
        let trusted = Self {
            name: authority.name().to_owned(),
            file,
        };
        trusted.enter();
        trusted
    }

    fn path(&self) -> &str {
        self.file.to_str().unwrap()
    }

    #[cfg(target_os = "linux")]
    fn enter(&self) {
        assert!(run(&["sudo", "-n", "cp", self.path(), LINUX]));
        assert!(run(&["sudo", "-n", "update-ca-certificates"]));
    }

    #[cfg(target_os = "linux")]
    fn leave(&self) -> bool {
        run(&["sudo", "-n", "rm", "-f", LINUX])
            && run(&["sudo", "-n", "update-ca-certificates", "--fresh"])
    }

    /// The store of all users first, and else the runner's own user's.
    #[cfg(target_os = "macos")]
    fn enter(&self) {
        let trust = ["security", "add-trusted-cert", "-r", "trustRoot"];
        let of_all = [&["sudo", "-n"], &trust[..], &["-d", "-k", KEYCHAIN]].concat();
        let is_trusted = run(&[&of_all[..], &[self.path()]].concat())
            || run(&[&trust[..], &[self.path()]].concat());
        assert!(is_trusted, "macOS didn't let the authority be trusted");
    }

    #[cfg(target_os = "macos")]
    fn leave(&self) -> bool {
        let untrust = ["security", "remove-trusted-cert"];
        let delete = ["security", "delete-certificate", "-c", &self.name];
        let of_all = run(&[&["sudo", "-n"], &untrust[..], &["-d", self.path()]].concat());
        let of_one = run(&[&untrust[..], &[self.path()]].concat());
        run(&[&["sudo", "-n"], &delete[..], &[KEYCHAIN]].concat());
        run(&delete);
        of_all || of_one
    }

    #[cfg(windows)]
    fn enter(&self) {
        assert!(run(&["certutil", "-f", "-addstore", "Root", self.path()]));
    }

    #[cfg(windows)]
    fn leave(&self) -> bool {
        run(&["certutil", "-delstore", "Root", &self.name])
    }
}

impl Drop for Trusted {
    fn drop(&mut self) {
        let is_gone = self.leave();
        _ = std::fs::remove_file(&self.file);
        // A second panic would end the process before it says what the first was.
        if !std::thread::panicking() {
            assert!(is_gone, "{} is still trusted", self.name);
        }
    }
}

#[cfg(target_os = "linux")]
const LINUX: &str = "/usr/local/share/ca-certificates/mikoshi-test.crt";
#[cfg(target_os = "macos")]
const KEYCHAIN: &str = "/Library/Keychains/System.keychain";

/// Whether it succeeded within [`LIMIT`]. A tool that waits for a person, as macOS's may, is ended then.
fn run(line: &[&str]) -> bool {
    let mut child = Command::new(line[0])
        .args(&line[1..])
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    let since = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break Some(status);
        }
        if since.elapsed() > LIMIT {
            _ = child.kill();
            _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    println!("{line:?}: {status:?}");
    status.is_some_and(|it| it.success())
}
