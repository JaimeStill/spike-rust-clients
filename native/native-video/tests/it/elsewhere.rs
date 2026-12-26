//! Where nothing plays video yet, the same calls say so.

use native_sound::System;
use native_video::{Answer, Helper, Trouble, Video};

#[test]
fn a_video_isnt_here() {
    let file = std::fs::File::open(std::env::current_exe().unwrap()).unwrap();
    let opened = Video::open(&Helper::beside(), file, System::new("test"), || ());
    assert_eq!(opened.err(), Some(Trouble::NotHere));
    assert_eq!(Helper::beside().asks(), Answer::Never(Trouble::NotHere));
}
