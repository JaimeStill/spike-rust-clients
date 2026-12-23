//! Opens a small screen of ours on iOS: the fixture's answer in our transcript, and a field below it.
//!
//! eframe, through winit's UIKit backend and wgpu on Metal, does the window, the drawing, and the keyboard.
//! What is typed is printed to the standard error as `field: "…"`, which is how CI reads it back, and `ready` once the
//! screen has been drawn and can be typed into.

#[cfg(target_os = "ios")]
mod screen;

fn main() {
    #[cfg(target_os = "ios")]
    env_logger::init();
    eprintln!("starting");
    #[cfg(target_os = "ios")]
    if let Err(error) = screen::run() {
        eprintln!("ended: {error}");
    }
}
