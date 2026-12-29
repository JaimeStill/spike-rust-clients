//! A child that begins as one of ours does, and says what is so of it: whether the descriptor of the number it was given is open
//! to it; or, by `tries FOLDER PORT` and `confined FOLDER PORT`, which of what it tries goes through, before it is confined
//! and after.

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod tries;

fn main() {
    native_lifecycle::child::begin();
    let words: Vec<String> = std::env::args().skip(1).collect();
    match &words[..] {
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        [how, folder, port] => {
            // Asked before: once it is held, it isn't told.
            let starter = std::os::unix::process::parent_id();
            // A thread that it has before.
            let own = std::path::Path::new(folder).join("own");
            let (now, waits) = std::sync::mpsc::channel::<()>();
            let early = std::thread::spawn(move || {
                let _ = waits.recv();
                std::fs::File::open(own).map(drop)
            });
            let is_held = how != "confined" || native_lifecycle::child::confine();
            assert!(is_held, "the system doesn't hold it");
            drop(now);
            if let Ok(came) = early.join() {
                tries::say("read a file, on a thread from before", came);
            }
            tries::all(folder.as_ref(), port.parse().unwrap_or_default(), starter);
        }
        [number] => {
            let is_open = std::path::Path::new("/dev/fd").join(number).exists();
            println!("{}", if is_open { "open" } else { "closed" });
        }
        _ => {}
    }
}
