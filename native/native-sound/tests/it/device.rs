//! The system's own device on macOS and Windows. CI's machines may have none, so this holds that either it plays or it is
//! told that nothing can, and says which it was. How it sounds only a person can say: `docs/decisions/0012-media.md`.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use std::sync::mpsc;
use std::time::Duration;

use native_sound::{Decoder, Event, Fault, Player, State, System};

use crate::support::{wav, written};

#[test]
fn a_silent_second_plays_to_its_end_or_nothing_is_there_to_play_it() {
    let sound = Decoder::at(&written("device.wav", &wav(44_100, 44_100).0)).unwrap();
    let (tell, events) = mpsc::channel();
    let player = Player::new(sound, System::new("test"), move |event| {
        let _ = tell.send(event);
    });
    let player = player.unwrap();
    player.volume(0.0);
    player.play();
    let event = events.recv_timeout(Duration::from_secs(30)).unwrap();
    println!("the device: {event:?}");
    match event {
        Event::Ended => {
            assert_eq!(player.now().place, Duration::from_secs(1));
            // Once more, with a pause and a seek.
            player.play();
            player.pause();
            player.seek(Duration::from_millis(900));
            player.play();
            assert_eq!(
                events.recv_timeout(Duration::from_secs(30)),
                Ok(Event::Ended)
            );
        }
        Event::Failed(fault) => {
            assert!(
                matches!(fault, Fault::NoServer | Fault::Refused),
                "{fault:?}"
            );
            assert_eq!(player.now().state, State::Failed(fault));
        }
    }
}
