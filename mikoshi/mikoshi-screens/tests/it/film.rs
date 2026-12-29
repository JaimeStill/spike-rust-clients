//! A video in an item, as a person watches it: the place of its picture, which is there before the picture, and what is said in
//! it. Its player is made up, so nothing here runs by a clock.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{self, Answers, Shown, go_to, open_at, rest, says, start, state};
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
use native_interface::aria::{Action, Role};
use native_interface::{Key, Modifiers, node_id};
use native_surface::{Point, Rect, Wheel};
use std::time::Duration;

const ITEM: &str = "01a28f30-0000-7000-8000-000000000001";
const NAME: &str = "night-loading.mp4";
const SIZE: u64 = 48_228_201;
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
    detail.item.size = SIZE;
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

pub(crate) fn unasked(size: (f32, f32), text: TextSize) -> Shown {
    let mut window = opened(size, text);
    hear(
        &mut window,
        Heard::Preview(Preview::Playable(Kind::Video, None)),
    );
    rest(&mut window);
    window
}

/// It is open, and was asked to play.
pub(crate) fn played(size: (f32, f32), text: TextSize, made: Made) -> (Shown, Recording) {
    let mut window = unasked(size, text);
    go_to(&mut window, &PLAY);
    window.click(support::whole(&window, &PLAY).center());
    let film = Recording::made(made);
    let heard = Heard::Preview(Preview::Recording(film.clone()));
    hear(&mut window, heard);
    window.frame();
    (window, film)
}

pub(crate) fn film(shape: (u32, u32)) -> Made {
    Made::sound(LONG).watched(shape)
}

/// The picture of the video, as it was painted.
fn painted(window: &Shown) -> Option<Rect> {
    let within = support::extent(window, &PICTURE);
    let mut marks = window.app().marks().iter();
    marks.find_map(|it| match it {
        Mark::Picture(at, ..) if within.contains(at.center()) => Some(*at),
        _ => None,
    })
}

/// The place of the picture is known before it comes, whatever its shape turns out to be: nothing moves from Play to the
/// picture, in any window, and the picture is whole in it, in its own shape. Play, and Stop after it, stay where they are for as
/// long as they are there, whatever is said over them.
#[test]
fn from_play_to_the_picture_nothing_moves_whatever_its_shape() {
    for size in SIZES {
        for text in [TextSize::default(), *TextSize::ALL.last().unwrap()] {
            for (shape, doubt) in SHAPES
                .map(|it| (it, None))
                .into_iter()
                .chain([(SHAPES[0], Some(missing().into()))])
            {
                let case = format!("{size:?}, {text:?}, {shape:?}, {doubt:?}");
                let begun = |then: Made| {
                    let mut window = opened(size, text);
                    let playable = Preview::Playable(Kind::Video, doubt.clone());
                    hear(&mut window, Heard::Preview(playable));
                    rest(&mut window);
                    window.ask(Action::Click, node_id(&PLAY));
                    window.frame();
                    let own = Recording::made(then);
                    hear(&mut window, Heard::Preview(Preview::Recording(own)));
                    window.frame();
                    window
                };
                let mut window = opened(size, text);
                let playable = Preview::Playable(Kind::Video, doubt.clone());
                hear(&mut window, Heard::Preview(playable));
                rest(&mut window);
                // Where they are in the page, however little of it shows.
                let places = |window: &Shown| [&CARD, &SAVE].map(|id| support::extent(window, id));
                let before = places(&window);
                let play = support::extent(&window, &PLAY);
                window.ask(Action::Click, node_id(&PLAY));
                window.frame();
                let ours = places(&window);
                for read in [None, Some(9_000), Some(47_000_000), Some(SIZE)] {
                    if let Some(read) = read {
                        hear(&mut window, Heard::Read(read));
                    }
                    let now = support::extent(&window, &PLAY);
                    // It says Stop now, which is narrower.
                    assert_eq!(
                        (now.top, now.left),
                        (play.top, play.left),
                        "{case}, {read:?}"
                    );
                    assert_eq!(places(&window), ours, "{case}, {read:?}");
                    assert_eq!(ours, before, "{case}, {read:?}");
                }
                support::apart(&window, &case);
                let window = begun(film(shape).unseen());
                assert_eq!(places(&window), before, "{case}: before its first picture");
                assert_eq!(painted(&window), None, "{case}");
                let window = begun(film(shape));
                assert_eq!(places(&window), before, "{case}: once it plays");
            }
        }
    }
}

/// The picture takes no more than the content's room, and its bar is in view with it, so that a person who watches can stop it.
#[test]
fn a_picture_leaves_room_for_its_bar_in_every_window() {
    for size in SIZES
        .into_iter()
        .chain([(1_920.0, 1_080.0), (2_560.0, 600.0)])
    {
        for text in [TextSize::default(), *TextSize::ALL.last().unwrap()] {
            if text == TextSize::Largest && size.1 < 500.0 {
                // The bar alone has most of a view this low, and the picture scrolls over it.
                continue;
            }
            for shape in SHAPES {
                let case = format!("{size:?}, {text:?}, {shape:?}");
                let (mut window, _) = played(size, text, film(shape));
                let place = support::extent(&window, &PICTURE);
                let listed = support::extent(&window, &Id::Region(Region::Listed));
                assert!(
                    place.height() <= listed.height(),
                    "{case}: {place:?} in {listed:?}"
                );
                // It asks for frames as it plays, so nobody waits for it to rest.
                let settle = |window: &mut Shown| (0..90).for_each(|_| window.frame());
                window.ask(Action::Focus, node_id(&OWN));
                settle(&mut window);
                // As a person scrolls the item's head away, and then what is said over the picture.
                let head = support::extent(&window, &Id::Region(Region::View)).top + 20.0;
                window.point(Point::new(place.center().x, head));
                window.wheel(Wheel {
                    points: -5_000.0,
                    ..Wheel::default()
                });
                settle(&mut window);
                let view = support::shows(&window, &Id::Region(Region::Listed));
                let top = support::extent(&window, &PICTURE).top;
                window.point(view.center());
                window.wheel(Wheel {
                    points: view.top - top,
                    ..Wheel::default()
                });
                settle(&mut window);
                for id in [&BAR, &PICTURE] {
                    let whole = native_contract::shows_whole(&window, id);
                    assert_eq!(whole, Ok(()), "{case}: {id:?}");
                }
                let (place, bar) = (
                    support::extent(&window, &PICTURE),
                    support::extent(&window, &BAR),
                );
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

/// Where the picture was made as high as there is room for, there is nothing out of view and so no scroll bar beside it.
#[test]
fn a_picture_that_fills_the_room_leaves_nothing_to_scroll() {
    for size in [(1_280.0, 720.0), (900.0, 600.0)] {
        let (mut window, _) = played(size, TextSize::default(), film(SHAPES[0]));
        let before = support::extent(&window, &PICTURE);
        window.point(before.center());
        window.wheel(Wheel {
            points: -100.0,
            ..Wheel::default()
        });
        (0..30).for_each(|_| window.frame());
        assert_eq!(support::extent(&window, &PICTURE), before, "{size:?}");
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
        support::let_click_pass(&mut window);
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
                "The file is damaged. Open it in another program.",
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

/// Without its sound it says so over its bar, and the picture and the bar stand as they do with it.
#[test]
fn a_video_without_its_sound_plays_and_says_why() {
    for size in SIZES {
        let made = film(SHAPES[0]).lacking(missing());
        let (mut window, own) = played((size.0, 2_400.0), TextSize::default(), made);
        assert_eq!(own.now().state, Stands::Playing);
        // The note came with the bar, and what is beneath it stands from then on.
        let save = support::whole(&window, &SAVE);
        support::let_click_pass(&mut window);
        assert_eq!(support::whole(&window, &SAVE), save, "{size:?}");
        let (whole, _) = played((size.0, 2_400.0), TextSize::default(), film(SHAPES[0]));
        let stand = |window: &Shown| [&PICTURE, &BAR].map(|it| support::whole(window, it));
        assert_eq!(stand(&window), stand(&whole), "{size:?}");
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
            note.bottom <= bar.top && painted(&window).is_some(),
            "{size:?}"
        );
        support::apart(&window, "a note");
    }
}

/// One without its picture says so in the picture's place, over the bar that its sound is heard by.
#[test]
fn a_video_without_its_picture_says_why_where_that_would_be() {
    for size in [(1280.0, 900.0), SIZES[1]] {
        let why = Missing {
            kind: "video/x-vp9".to_owned(),
            name: "VP9 decoder".to_owned(),
            packages: vec!["gst-plugins-good"],
        };
        let (window, own) = played(size, TextSize::default(), Made::sound(LONG).lacking(why));
        assert_eq!(own.now().state, Stands::Playing);
        assert!(says(&window, "It plays without its picture"), "{size:?}");
        let told = support::heard(&window, &MORE).unwrap();
        assert_eq!(
            told.label.as_deref(),
            Some("This system has no VP9 decoder. It takes the package gst-plugins-good.")
        );
        let (words, bar) = (
            support::whole(&window, &MORE),
            support::whole(&window, &BAR),
        );
        assert!(words.bottom <= bar.top, "{size:?}");
        assert!(support::is_gone(&window, &NOTE), "it is said once");
        support::apart(&window, "no picture");
    }
}

/// Its bar is where it is with a picture. Only where the words don't fit in the picture's place, as on a narrow phone or with the
/// largest letters, does the card end lower, by what the words take.
#[test]
fn a_video_without_its_picture_has_its_bar_where_one_with_it_does() {
    for size in SIZES.map(|it| (it.0, 2_400.0)) {
        for text in [TextSize::default(), *TextSize::ALL.last().unwrap()] {
            let stands = |made: Made| {
                let (window, _) = played(size, text, made);
                support::apart(&window, "its bar");
                if support::heard(&window, &MORE).is_some() {
                    let words = support::whole(&window, &MORE);
                    assert!(words.bottom <= support::whole(&window, &BAR).top);
                }
                [&BAR, &CARD].map(|it| support::whole(&window, it))
            };
            let bare = stands(Made::sound(LONG).lacking(missing()));
            let whole = stands(film(SHAPES[0]));
            if size.0 > 1_000.0 || (size.0 > 350.0 && text == TextSize::default()) {
                assert_eq!(bare, whole, "{size:?}, {text:?}");
                continue;
            }
            assert_eq!(bare[0], whole[0], "{size:?}, {text:?}");
            let lower = bare[1].bottom - whole[1].bottom;
            assert!((0.0..200.0).contains(&lower), "{size:?}: {lower}");
        }
    }
}

/// The keys move the bar of a video that stopped, as those of one that plays.
#[test]
fn the_keys_move_the_bar_of_a_video_that_stopped() {
    let made = film(SHAPES[0]).fails(Unwatched::Lost);
    let (mut window, own) = played(SIZES[0], TextSize::default(), made);
    go_to(&mut window, &Id::Player(InPlayer::Place));
    let before = own.now().place;
    window.press(Key::Right, Modifiers::NONE);
    let after = own.now().place;
    assert!(after > before, "{after:?}");
    window.press(Key::End, Modifiers::NONE);
    assert_eq!(own.now().place, LONG);
    window.press(Key::Home, Modifiers::NONE);
    assert_eq!(own.now().place, Duration::ZERO);
}

/// The words over a picture stand on a ground of their own, which leaves the card's edge whole.
#[test]
fn the_words_over_a_picture_leave_the_cards_edge() {
    for size in SIZES.map(|it| (it.0, 2_400.0)) {
        for text in [TextSize::default(), *TextSize::ALL.last().unwrap()] {
            let (window, _) = played(size, text, film(SHAPES[0]).fails(Unwatched::Lost));
            let (card, words) = (
                support::whole(&window, &CARD),
                support::whole(&window, &MORE),
            );
            let mut grounds = window.app().marks().iter().filter_map(|it| match it {
                Mark::Fill(at, ..)
                    if at.contains(words.center()) && !at.contains(card.corner()) =>
                {
                    Some(*at)
                }
                _ => None,
            });
            let ground = grounds.next_back().expect("a ground of their own");
            let inside = card.inset(1.0, 1.0);
            assert!(
                ground.left > inside.left && ground.top > inside.top && ground.right < inside.right,
                "{size:?}, {text:?}: {ground:?} in {card:?}"
            );
        }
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
             gst-plugins-good and gst-libav and try again, or open it in another program.",
        ),
        (
            library(&[]),
            "It takes GStreamer, which this system lacks. Install it and try again, or open it in another \
             program.",
        ),
    ] {
        for size in SIZES {
            let mut window = opened((size.0, 2_400.0), TextSize::default());
            assert_eq!(reads(&mut window).map(|it| it.1), Some(Asked::ByNobody));
            hear(&mut window, Heard::Failed(Error::Unplayed(why.clone())));
            rest(&mut window);
            assert!(says(&window, more), "{size:?}: {more}");
            assert!(says(&window, "Try again") && !support::is_gone(&window, &SAVE));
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
    support::let_click_pass(&mut window);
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

/// What most videos of its kind need and the system lacks is said before the fetch, and Play stands. It is said again where a
/// person stops that.
#[test]
fn a_video_that_probably_wont_play_says_so_beside_play() {
    let more = "Most videos of this kind won't play here: this system has no MPEG-4 AAC decoder. Install the package \
                gst-libav, then press Play. Play fetches all of it first: 48.2\u{a0}MB.";
    for size in SIZES {
        let mut window = opened((size.0, 2_400.0), TextSize::default());
        let playable = Preview::Playable(Kind::Video, Some(missing().into()));
        hear(&mut window, Heard::Preview(playable));
        rest(&mut window);
        for turn in ["before", "stopped"] {
            assert!(says(&window, more), "{size:?}, {turn}");
            assert!(says(&window, "Play") && !support::is_gone(&window, &SAVE));
            support::let_click_pass(&mut window);
            window.click(support::whole(&window, &PLAY).center());
            assert_eq!(reads(&mut window).map(|it| it.1), Some(Asked::ByPerson));
            support::let_click_pass(&mut window);
            assert!(says(&window, "Stop"), "{size:?}, {turn}");
            window.click(support::whole(&window, &PLAY).center());
            rest(&mut window);
        }
    }
}

/// Where another try may help the words say so too.
#[test]
fn what_couldnt_be_opened_now_says_that_another_try_may_help() {
    let mut window = opened((390.0, 2_400.0), TextSize::default());
    let why = Trouble::from(Unwatched::Lost);
    hear(&mut window, Heard::Failed(Error::Unplayed(why)));
    rest(&mut window);
    let more = "The program that reads the file ended. Press the button to try again.";
    assert!(says(&window, more) && says(&window, "Try again"));
}
