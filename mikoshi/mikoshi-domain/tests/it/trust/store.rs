//! What the system trusts, changed on a runner of GitHub's, which is thrown away after its job, and on no other machine.
//!
//! Each system's own tool adds the authority for all its users, by its administrator, which a runner is without being asked:
//! `update-ca-certificates` on Debian and Ubuntu, `security` on macOS, `certutil` on Windows.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use mikoshi_fixture::tls::Authority;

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
        must(&["sudo", "-n", "cp", self.path(), LINUX]);
        must(&["sudo", "-n", "update-ca-certificates"]);
    }

    #[cfg(target_os = "linux")]
    fn leave(&self) -> bool {
        run(&["sudo", "-n", "rm", "-f", LINUX], None).0
            && run(&["sudo", "-n", "update-ca-certificates", "--fresh"], None).0
    }

    /// Since macOS 11 the system asks a person before it trusts an authority, `sudo` or not, by the right
    /// `com.apple.trust-settings.admin`. It is given for this one command, and then is as it was.
    #[cfg(target_os = "macos")]
    fn enter(&self) {
        with_the_right(|| {
            must(&[
                "sudo",
                "-n",
                "security",
                "add-trusted-cert",
                "-d",
                "-r",
                "trustRoot",
                "-k",
                KEYCHAIN,
                self.path(),
            ]);
        });
    }

    #[cfg(target_os = "macos")]
    fn leave(&self) -> bool {
        let mut is_gone = false;
        with_the_right(|| {
            let untrust = ["sudo", "-n", "security", "remove-trusted-cert", "-d"];
            let untrust = [&untrust[..], &[self.path()]].concat();
            let delete = ["sudo", "-n", "security", "delete-certificate", "-c"];
            let delete = [&delete[..], &[&self.name, KEYCHAIN]].concat();
            is_gone = run(&untrust, None).0 & run(&delete, None).0;
        });
        is_gone
    }

    #[cfg(windows)]
    fn enter(&self) {
        must(&["certutil", "-f", "-addstore", "Root", self.path()]);
    }

    #[cfg(windows)]
    fn leave(&self) -> bool {
        run(&["certutil", "-delstore", "Root", &self.name], None).0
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

#[cfg(target_os = "macos")]
fn with_the_right(work: impl FnOnce()) {
    const RIGHT: &str = "com.apple.trust-settings.admin";
    let asks =
        |act: &str| ["sudo", "-n", "security", "authorizationdb", act, RIGHT].map(str::to_owned);
    let run_with = |act: &str, more: Option<&str>, input: Option<&str>| {
        let mut line = asks(act).to_vec();
        line.extend(more.map(str::to_owned));
        let line: Vec<&str> = line.iter().map(String::as_str).collect();
        run(&line, input)
    };
    let (is_read, rule) = run_with("read", None, None);
    assert!(is_read, "the right can't be read, to be put back");
    assert!(run_with("write", Some("allow"), None).0);
    work();
    assert!(run_with("write", None, Some(&rule)).0);
}

fn must(line: &[&str]) {
    assert!(run(line, None).0, "{line:?} failed");
}

/// Whether it succeeded, and what it wrote. None of the tools waits for a person: `sudo -n` fails where it would ask, and
/// nothing is left to read once `input` is written. The step in CI ends one that hangs.
fn run(line: &[&str], input: Option<&str>) -> (bool, String) {
    let mut child = Command::new(line[0])
        .args(&line[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    _ = stdin.write_all(input.unwrap_or_default().as_bytes());
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    let said = String::from_utf8_lossy(&output.stdout).into_owned();
    let failed = String::from_utf8_lossy(&output.stderr);
    println!("{line:?}: {}\n{failed}", output.status);
    if !output.status.success() {
        println!("{said}");
    }
    (output.status.success(), said)
}
