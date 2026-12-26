//! A video in an item, as a person watches it: the place of its picture, which is there before the picture, and what is said in
//! it. Its player is made up, so nothing here runs by a clock.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{self, Answers, Shown, open_at, rest, says, start, state};
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::made::Made;
use mikoshi_domain::content::recording::video::{Missing, Trouble as Unwatched};
use mikoshi_domain::content::recording::{Recording, State as Stands, Trouble};
use mikoshi_domain::content::{Asked, Preview};
use mikoshi_domain::error::Error;
use mikoshi_domain::items::ItemDetail;
use mikoshi_fixture::answers::{SHARE, item};
use mikoshi_fixture::speaker::Fault;
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::focus::InView;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Request, Source};
use mikoshi_state::settings::TextSize;
use native_components::InPlayer;
use native_contract::{Driver, Mark};
use native_interface::aria::Role;
use native_surface::Rect;
use std::time::Duration;

const ITEM: &str = "01a28f30-0000-7000-8000-000000000001";
const NAME: &str = "night-loading.mp4";
const LONG: Duration = Duration::from_secs(235);
const PLAY: Id = Id::View(InView::Play);
const SAVE: Id = Id::View(InView::Save);
const CARD: Id = Id::Region(Region::Card);
const PICTURE: Id = Id::Region(Region::Picture);
const MORE: Id = Id::Region(Region::CardMore);
const NOTE: Id = Id::Region(Region::CardNote);
const BAR: Id = Id::Player(InPlayer::Bar);
const OWN: Id = Id::Player(InPlayer::Play);
const SIZES: [(f32, f32); 4] = [
    (1280.0, 720.0),
    (390.0, 844.0),
    (390.0, 420.0),
    (320.0, 844.0),
];
/// The shape that most have, a tall one, a tiny one, and one that is a line.
const SHAPES: [(u32, u32); 4] = [(320, 180), (90, 160), (16, 12), (400, 2)];

fn answer(request: &Request) -> Option<Answer> {
    let Request::Item(_) = request else {
        return None;
    };
    let own = item(ITEM, NAME).replace("application/pdf", "video/mp4");
    let mut detail: ItemDetail = serde_json::from_str(&own).unwrap();
    detail.item.size = 48_228_201;
    detail.item.duration = Some(LONG);
    Some(Answer::Item(Box::new(Ok(detail))))
}

/// What reads the item's content now, and for whom.
fn reads(window: &mut Shown) -> Option<(mikoshi_state::request::Listen, Asked)> {
    let mut listens = state(window).listens().into_iter();
    listens.find_map(|it| match it.source {
        Source::Content(_, asked) => Some((it.clone(), asked)),
        _ => None,
    })
}

fn hear(window: &mut Shown, heard: Heard) {
    let (listen, _) = reads(window).unwrap();
    let state = &mut window.app_mut().app.feed_mut().state;
    state.hear(&listen, heard);
    window.frame();
}

fn opened(size: (f32, f32), text: TextSize) -> Shown {
    let place = Location::read(&format!("/contexts/{SHARE}/items/{ITEM}"));
    let mut begin = start(place, text);
    begin.downloads = Some("/downloads".into());
    open_at(begin, answer as Answers, size)
}

fn unasked(size: (f32, f32), text: TextSize) -> Shown {
    let mut window = opened(size, text);
    hear(&mut window, Heard::Preview(Preview::Playable(Kind::Video)));
    rest(&mut window);
    window
}

/// It is open, and was asked to play.
fn played(size: (f32, f32), text: TextSize, made: Made) -> (Shown, Recording) {
    let mut window = unasked(size, text);
    window.click(support::whole(&window, &PLAY).center());
    let film = Recording::made(made);
    let heard = Heard::Preview(Preview::Recording(film.clone()));
    hear(&mut window, heard);
    window.frame();
    (window, film)
}

fn film(shape: (u32, u32)) -> Made {
    Made::sound(LONG).watched(shape)
}

/// The picture of the video, as it was painted.
fn painted(window: &Shown) -> Option<Rect> {
    let within = support::whole(window, &PICTURE);
    let mut marks = window.app().marks().iter();
    marks.find_map(|it| match it {
        Mark::Picture(at, ..) if within.contains(at.center()) => Some(*at),
        _ => None,
    })
}

/// The place of the picture is known before it comes, whatever its shape turns out to be: nothing moves from Play to its end,
/// and the picture is whole in it, in its own shape.
#[test]
fn from_play_to_the_picture_nothing_moves_whatever_its_shape() {
    for size in SIZES {
        for text in [TextSize::default(), *TextSize::ALL.last().unwrap()] {
            for shape in SHAPES {
                let case = format!("{size:?}, {text:?}, {shape:?}");
                let mut window = unasked((size.0, 2_400.0), text);
                let places = |window: &Shown| [&CARD, &SAVE].map(|id| support::whole(window, id));
                let before = places(&window);
                window.click(support::whole(&window, &PLAY).center());
                assert_eq!(places(&window), before, "{case}: as it comes");
                support::apart(&window, &case);
                let own = Recording::made(film(shape).unseen());
                hear(&mut window, Heard::Preview(Preview::Recording(own)));
                window.frame();
                assert_eq!(places(&window), before, "{case}: before its first picture");
                assert_eq!(painted(&window), None, "{case}");

                let (window, _) = played((size.0, 2_400.0), text, film(shape));
                assert_eq!(places(&window), before, "{case}: once it plays");
                support::apart(&window, &case);
                let place = support::whole(&window, &PICTURE);
                let bar = support::whole(&window, &BAR);
                assert!(place.width() > before[0].width() * 0.8, "{case}: {place:?}");
                assert!(place.bottom <= bar.top, "{case}");
                let at = painted(&window).unwrap();
                let is_in = at.left >= place.left - 0.5
                    && at.right <= place.right + 0.5
                    && at.top >= place.top - 0.5
                    && at.bottom <= place.bottom + 0.5;
                assert!(is_in, "{case}: {at:?} in {place:?}");
                let (wide, high) = (shape.0 as f32, shape.1 as f32);
                assert!(at.width() <= wide * 4.0 + 0.5, "{case}: {at:?}");
                assert!(
                    (at.width() / at.height() / (wide / high) - 1.0).abs() < 0.02,
                    "{case}: {at:?}"
                );
            }
        }
    }
}

/// The picture is an image with the file's name, in place of the words that stood there, and stays through a pause and at the
/// end. The words come back where there is something to say, over the picture.
#[test]
fn the_picture_stays_and_words_stand_over_it_where_there_are_any() {
    for size in [SIZES[0], SIZES[1]] {
        let (mut window, own) = played(size, TextSize::default(), film(SHAPES[0]));
        let heard = support::heard(&window, &PICTURE).unwrap();
        assert_eq!(
            (heard.role, heard.label.as_deref()),
            (Role::Image, Some(NAME))
        );
        assert!(support::is_gone(&window, &Id::Region(Region::CardHead)));
        for _ in 0..60 {
            window.frame();
        }
        window.click(support::whole(&window, &OWN).center());
        assert_eq!(own.now().state, Stands::Paused);
        rest(&mut window);
        assert!(painted(&window).is_some() && window.is_resting(), "paused");

        let (mut window, own) = played(size, TextSize::default(), film(SHAPES[0]).ends());
        assert_eq!(own.now().state, Stands::Ended);
        rest(&mut window);
        assert!(painted(&window).is_some() && window.is_resting(), "ended");

        for (made, more) in [
            (film(SHAPES[0]).waits(), "Waiting\u{2026}"),
            (
                film(SHAPES[0]).fails(Fault::Damaged),
                "The file is damaged. Download it to open it in another program.",
            ),
            (
                film(SHAPES[0]).fails(Unwatched::Lost),
                "The program that reads the file ended. Press Play to try again.",
            ),
        ] {
            let (window, _) = played(size, TextSize::default(), made);
            assert!(says(&window, more), "{size:?}: {more}");
            assert!(painted(&window).is_some(), "{more}");
            let (at, all) = (
                support::whole(&window, &MORE),
                support::whole(&window, &PICTURE),
            );
            assert!(all.contains(at.center()), "{more}");
        }
    }
}

/// What doesn't play of it is said at the card's end while the rest goes on, and moves nothing.
#[test]
fn a_video_without_its_sound_plays_and_says_why() {
    for size in SIZES {
        let made = film(SHAPES[0]).lacking(missing());
        let (window, own) = played((size.0, 2_400.0), TextSize::default(), made);
        assert_eq!(own.now().state, Stands::Playing);
        let (whole, _) = played((size.0, 2_400.0), TextSize::default(), film(SHAPES[0]));
        let save = |window: &Shown| support::whole(window, &SAVE);
        assert_eq!(save(&window), save(&whole), "{size:?}");
        let said = support::heard(&window, &NOTE).unwrap().label.unwrap();
        assert_eq!(
            said,
            "It plays without sound: this system has no MPEG-4 AAC decoder. It takes the package gst-libav."
        );
        let (note, bar) = (
            support::whole(&window, &NOTE),
            support::whole(&window, &BAR),
        );
        assert!(
            note.top >= bar.bottom && painted(&window).is_some(),
            "{size:?}"
        );
        support::apart(&window, "a note");
    }
}

fn missing() -> Missing {
    Missing {
        kind: "audio/mpeg".to_owned(),
        name: "MPEG-4 AAC decoder".to_owned(),
        packages: vec!["gst-libav"],
    }
}

/// Where the system lacks what plays it the card names the package, before anything is fetched, and Try again asks anew for the
/// person who has installed it.
#[test]
fn a_missing_package_is_named_and_a_person_may_try_again() {
    let library = |packages: &[&'static str]| {
        Trouble::from(Unwatched::NoLibrary { package: None }).taking(packages.to_vec())
    };
    for (why, more) in [
        (
            library(&["gst-plugins-base", "gst-plugins-good", "gst-libav"]),
            "It takes GStreamer, which this system lacks. Install the packages gst-plugins-base, \
             gst-plugins-good and gst-libav and try again, or download the file to open it in another program.",
        ),
        (
            library(&[]),
            "It takes GStreamer, which this system lacks. Install it and try again, or download the file to open it in another \
             program.",
        ),
    ] {
        for size in SIZES {
            let mut window = opened((size.0, 2_400.0), TextSize::default());
            assert_eq!(reads(&mut window).map(|it| it.1), Some(Asked::ByNobody));
            hear(&mut window, Heard::Failed(Error::Unplayed(why.clone())));
            rest(&mut window);
            assert!(says(&window, more), "{size:?}: {more}");
            assert!(says(&window, "Try again") && says(&window, "Download"));
            support::apart(&window, "a package");
            window.click(support::whole(&window, &PLAY).center());
            assert_eq!(reads(&mut window).map(|it| it.1), Some(Asked::ByPerson));
        }
    }
}

/// What stopped for good and may do better anew is opened once more by the bar's own Play.
#[test]
fn a_video_whose_program_ended_is_opened_again_by_play() {
    let (mut window, _) = played(
        SIZES[0],
        TextSize::default(),
        film(SHAPES[0]).fails(Unwatched::Lost),
    );
    for _ in 0..60 {
        window.frame();
    }
    window.click(support::whole(&window, &OWN).center());
    assert_eq!(reads(&mut window).map(|it| it.1), Some(Asked::ByPerson));
    let own = Recording::made(film(SHAPES[0]));
    hear(&mut window, Heard::Preview(Preview::Recording(own.clone())));
    assert_eq!(own.now().state, Stands::Playing);
}

/// The length is the service's until what decodes it knows.
#[test]
fn a_length_that_nobody_decoded_yet_is_the_services() {
    for (made, told) in [
        (Made::sound(LONG).unmeasured(), "of 3 minutes 55 seconds"),
        (Made::sound(Duration::from_secs(9)), "of 9 seconds"),
    ] {
        let (window, _) = played(SIZES[0], TextSize::default(), made);
        let place = support::heard(&window, &Id::Player(InPlayer::Place)).unwrap();
        let said = place.value.unwrap_or_default();
        assert!(said.ends_with(told), "{said}");
    }
}
