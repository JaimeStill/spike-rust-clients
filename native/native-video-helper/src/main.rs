//! The program that decodes one video for `native-video`, on Linux, and then is gone.
//!
//! # Purpose
//!
//! It is started with an open file as its input and a socket as its output, and nothing else; or with the word
//! `native_video::wire::KINDS` and no file, and then it says which decoders it finds, and ends. It confines itself, loads the
//! system's GStreamer, and says what `native_video::wire` has words for. It is of layer 2 of `docs/layers.md`, as
//! `native-video` is whose part it is, though it is a program: nothing depends on it, and it knows nothing of any client. It
//! stands beside the program that starts it, and a person's system lacks nothing but video without it.
//!
//! # Owns, derives, keeps
//!
//! One pipeline of GStreamer's. It keeps nothing: it can write nowhere.
//!
//! # Queries, commands, events, reactors
//!
//! Its command is `wire::Asked`, and its events are `wire::Said`. It ends when its socket closes, so none is left behind by
//! a program that was killed.
//!
//! # Lets through
//!
//! Nothing. GStreamer is named in `pipeline.rs` and `plugins.rs`, and what confines it in `confine.rs`.
//!
//! # Limits
//!
//! - **It can read** the file, `/usr`, and the loader's list of libraries; and it can't write a file, start a program, or
//!   reach a network or another process. Where the kernel can't hold it to the files, it says so and doesn't play.
//! - **1 GB of memory.** Past that it ends.
//! - **The plugins** in `plugins.rs`, and no other, whatever is installed.

#[cfg(target_os = "linux")]
mod confine;
#[cfg(target_os = "linux")]
mod pipeline;
#[cfg(target_os = "linux")]
mod plugins;
#[cfg(target_os = "linux")]
mod talk;

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    use native_video::wire::{KINDS, Said, VERSION, Why};

    native_lifecycle::child::begin();
    let Ok(talk) = talk::Talk::take() else {
        return ExitCode::FAILURE;
    };
    let is_confined = confine::memory() && confine::confine(std::io::stdin());
    talk.say(&Said::Hello(VERSION));
    if !is_confined {
        talk.fail(Why::Unconfined);
    }
    plugins::search_nowhere();
    if std::env::args_os().nth(1).is_some_and(|it| it == KINDS) {
        pipeline::kinds(&talk);
    }
    pipeline::play(&talk)
}
