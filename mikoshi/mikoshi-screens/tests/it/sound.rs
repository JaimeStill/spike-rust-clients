//! A recording in an item, as a person plays it: the card with Play, and the bar that takes its place. The player is the one
//! that the client has, and plays to nobody.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{
    self, Answers, Shown, go_to, open_at, press, rest, says, start, state, tab_to,
};
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::made::envelope;
use mikoshi_domain::content::recording::{
    Envelope, Event, LONGEST, Progress, Recording, State as Stands, Trouble,
};
use mikoshi_domain::error::Error;
use mikoshi_domain::items::ItemDetail;
use mikoshi_fixture::answers::{SHARE, item};
use mikoshi_fixture::speaker::{Fault, Quiet, Then, Tone};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::focus::InView;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Heard, Request, Source};
use mikoshi_state::settings::TextSize;
use native_components::InPlayer;
use native_contract::Driver;
use native_core::error::Error as ServiceError;
use native_frame::App;
use native_interface::Key;
use native_interface::aria::{Live, Role};
use native_surface::Rect;
use std::time::{Duration, Instant};

const ITEM: &str = "01a28f30-0000-7000-8000-000000000001";
const NAME: &str = "harbor-master-on-the-storm-of-1901-as-told-to-his-daughter.ogg";
const SIZE: u64 = 3_228_201;
const LONG: Duration = Duration::from_secs(235);
const SOON: Duration = Duration::from_secs(10);
const PLAY: Id = Id::View(InView::Play);
const SAVE: Id = Id::View(InView::Save);
const CARD: Id = Id::Region(Region::Card);
const BAR: Id = Id::Player(InPlayer::Bar);
const OWN: Id = Id::Player(InPlayer::Play);
const PLACE: Id = Id::Player(InPlayer::Place);
/// Each with the text at its usual size and at its largest.
const SIZES: [(f32, f32); 4] = [
    (1280.0, 720.0),
    (390.0, 844.0),
    (390.0, 420.0),
    (320.0, 844.0),
];

fn answer(request: &Request) -> Option<Answer> {
    let Request::Item(_) = request else {
        return None;
    };
    let own = item(ITEM, NAME).replace("application/pdf", "audio/ogg");
    let mut detail: ItemDetail = serde_json::from_str(&own).unwrap();
    detail.item.size = SIZE;
    detail.item.duration = Some(LONG);
    Some(Answer::Item(Box::new(Ok(detail))))
}

fn hear(window: &mut Shown, heard: Heard) {
    let mut listens = state(window).listens().into_iter();
    let content = listens.find(|it| matches!(it.source, Source::Content(..)));
    let state = &mut window.app_mut().app.feed_mut().state;
    state.hear(&content.unwrap(), heard);
    window.frame();
}

/// Nobody asked to play it yet.
pub(crate) fn unasked(size: (f32, f32), text: TextSize) -> Shown {
    opened(size, text, Preview::Playable(Kind::Audio, None))
}

/// The item, of which this is known before anybody asks.
fn opened(size: (f32, f32), text: TextSize, preview: Preview) -> Shown {
    let place = Location::read(&format!("/contexts/{SHARE}/items/{ITEM}"));
    let mut begin = start(place, text);
    begin.downloads = Some("/downloads".into());
    let mut window = open_at(begin, answer as Answers, size);
    hear(&mut window, Heard::Preview(preview));
    rest(&mut window);
    window
}

fn give(window: &mut Shown, sound: &Recording) {
    hear(window, Heard::Preview(Preview::Recording(sound.clone())));
}

/// One whose shape is known, as a file's is within moments.
fn tone(speaker: Quiet) -> Recording {
    let sound = Recording::of_sound(Tone::new(LONG, Then::Ends), speaker).unwrap();
    sound.with_envelope(envelope(waving, LONG, LONG))
}

/// How loud it is in each hundredth of a second.
fn waving(at: u32) -> f32 {
    0.2 + 0.1 * (at / 50 % 8) as f32
}

fn largest() -> TextSize {
    *TextSize::ALL.last().unwrap()
}

/// Lets all come to rest but what plays, which never does.
fn rest_playing(window: &mut Shown) {
    for _ in 0..60 {
        window.frame();
    }
}

fn until(what: &str, is_so: impl Fn() -> bool) {
    let begun = Instant::now();
    while !is_so() {
        assert!(begun.elapsed() < SOON, "{what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn card(window: &Shown) -> (String, Option<String>) {
    let declared = |region| support::declared(window, region);
    (
        declared(Region::CardHead).unwrap(),
        declared(Region::CardMore),
    )
}

/// From Play to the bar nothing moves that a person may be about to press, whatever the room, and all of it is in the card.
#[test]
fn from_play_to_the_bar_the_card_stands_still_and_holds_it_all() {
    for size in SIZES {
        for text in [TextSize::default(), largest()] {
            let case = format!("{size:?}, {text:?}");
            let mut window = unasked((size.0, 2_400.0), text);
            let places = |window: &Shown| {
                let whole = |id| support::whole(window, id);
                [whole(&CARD), whole(&SAVE)]
            };
            let before = places(&window);
            let play = support::whole(&window, &PLAY);
            assert_eq!(card(&window).0, "Recording", "{case}");
            assert_eq!(
                card(&window).1.as_deref(),
                Some("Play fetches all of it first: 3.2\u{a0}MB."),
                "{case}"
            );
            assert!(says(&window, "Play"), "{case}");
            let name = window.app().page().find(&PLAY).unwrap().name;
            assert_eq!(name, format!("Play {NAME}"));
            let theme = window.app().app.theme().clone();
            let filled = theme.primary.solid;
            let is_filled = |window: &Shown, place: Rect| {
                let mut marks = window.app().marks().iter();
                marks.any(|it| {
                    matches!(it, native_contract::Mark::Fill(at, ink) if *at == place && *ink == filled)
                })
            };
            assert!(is_filled(&window, play), "{case}: Play is the first");
            let save = support::whole(&window, &SAVE);
            assert!(is_filled(&window, save), "{case}: Download is the file's");

            window.click(play.center());
            assert_eq!(card(&window).0, "Fetching the recording", "{case}");
            hear(&mut window, Heard::Read(1_210_000));
            assert!(says(&window, "1.2\u{a0}MB of 3.2\u{a0}MB."), "{case}");
            assert!(says(&window, "Stop"), "{case}");
            assert_eq!(places(&window), before, "{case}: as it comes");
            hear(&mut window, Heard::Read(SIZE));
            assert_eq!(places(&window), before, "{case}: as it is opened");
            support::apart(&window, &case);

            give(&mut window, &tone(Quiet::still()));
            window.frame();
            assert_eq!(places(&window), before, "{case}: once it plays");
            assert!(support::is_gone(&window, &PLAY), "{case}");
            let bar = support::whole(&window, &BAR);
            let [card, _] = places(&window);
            assert!(bar.top >= card.bottom, "{case}: {bar:?} under {card:?}");
            let own = support::whole(&window, &OWN);
            // The bar stands on a whole point, to be sharp, and the margin on a phone may end on part of one.
            let off = (own.left - play.left).abs().max((own.top - play.top).abs());
            assert!(
                off < 0.1,
                "{case}: the bar's own button comes where Play was: {own:?}, {play:?}"
            );
            support::apart(&window, &case);
        }
    }
}

/// The second press of a double click on Play lands where the bar comes, and is for nothing on it, where the sound comes at
/// once, as one that was kept does. So is a press on Stop as the bar takes its place. A press after that is for the bar.
#[test]
fn a_press_as_the_bar_comes_is_for_nothing_on_it() {
    for (size, is_kept) in [
        (SIZES[0], true),
        (SIZES[1], true),
        (SIZES[0], false),
        (SIZES[1], false),
    ] {
        let case = format!("{size:?}, kept: {is_kept}");
        let mut window = unasked(size, TextSize::default());
        window.click(support::whole(&window, &PLAY).center());
        if !is_kept {
            support::let_click_pass(&mut window);
            assert!(says(&window, "Stop"), "{case}");
        }
        let at = support::whole(&window, &PLAY).center();
        let sound = tone(Quiet::still());
        give(&mut window, &sound);
        window.click(at);
        // Whatever of the bar is there.
        for part in [OWN, PLACE] {
            let on = support::whole(&window, &part);
            let on = native_surface::Point::new(on.left + on.width() * 0.6, on.center().y);
            window.click(on);
            let now = sound.now();
            let is_begun = now.state == Stands::Playing && now.place < SOON;
            assert!(is_begun, "{case}, {part:?}: {now:?}");
        }
        support::let_click_pass(&mut window);
        window.click(support::whole(&window, &OWN).center());
        assert_eq!(sound.now().state, Stands::Paused, "{case}");
    }
}

/// Who clicks Play and presses Space means Pause, though nothing marks the bar that took its place.
#[test]
fn space_after_a_click_on_play_pauses_it() {
    let mut window = unasked(SIZES[0], TextSize::default());
    window.click(support::whole(&window, &PLAY).center());
    let sound = tone(Quiet::still());
    give(&mut window, &sound);
    support::let_click_pass(&mut window);
    assert_eq!(window.app().focus(), Some(&OWN));
    press_still(&mut window, Key::Space);
    assert_eq!(sound.now().state, Stands::Paused);
}

/// By the keyboard alone, in a low window at the largest text too: the focus goes from Play to the bar's own as that comes, and
/// what stops, seeks, silences and goes on is by the keys of buttons and sliders.
#[test]
fn it_is_played_by_the_keyboard_alone() {
    for size in SIZES {
        for text in [TextSize::default(), largest()] {
            let case = format!("{size:?}, {text:?}");
            let mut window = unasked(size, text);
            tab_to(&mut window, &PLAY);
            support::in_view(&window, &PLAY);
            press(&mut window, Key::Enter);
            assert_eq!(window.app().focus(), Some(&PLAY), "{case}: it is Stop now");
            let sound = tone(Quiet::still());
            give(&mut window, &sound);
            window.frame();
            assert_eq!(window.app().focus(), Some(&OWN), "{case}");
            // A key as quick as the second press of a double click would be for nothing.
            support::let_click_pass(&mut window);
            window.key(Key::Space, native_interface::Modifiers::NONE, true);
            window.key(Key::Space, native_interface::Modifiers::NONE, false);
            window.frame();
            assert_eq!(sound.now().state, Stands::Paused, "{case}");
            rest(&mut window);
            support::in_view(&window, &OWN);
            tab_to(&mut window, &PLACE);
            support::in_view(&window, &PLACE);
            press(&mut window, Key::Right);
            press(&mut window, Key::PageUp);
            until(&case, || sound.now().place.as_secs() == 35);
            tab_to(&mut window, &Id::Player(InPlayer::Mute));
            press(&mut window, Key::Enter);
            until(&case, || sound.now().volume == 0.0);
            go_to(&mut window, &OWN);
            press_still(&mut window, Key::Enter);
            assert_eq!(sound.now().state, Stands::Playing, "{case}");
        }
    }
}

/// While it plays there is always a next frame, so the window doesn't rest.
fn press_still(window: &mut Shown, key: Key) {
    window.press(key, native_interface::Modifiers::NONE);
}

/// What stands still costs nothing: no frame is asked for before it plays, paused, at its end, nor once it has stopped.
#[test]
fn what_doesn_t_play_asks_for_no_frames() {
    let mut window = unasked(SIZES[0], TextSize::default());
    assert!(window.is_resting());
    window.click(support::whole(&window, &PLAY).center());
    let sound = tone(Quiet::still());
    give(&mut window, &sound);
    for _ in 0..30 {
        window.frame();
    }
    assert!(!window.is_resting(), "it plays");
    window.click(support::whole(&window, &OWN).center());
    assert_eq!(sound.now().state, Stands::Paused);
    rest(&mut window);
    assert!(window.is_resting());

    for (then, speaker) in [
        (Then::Ends, Quiet::instant()),
        (Then::Fails, Quiet::instant()),
        (Then::Ends, Quiet::refusing(Fault::NoServer)),
    ] {
        let mut window = unasked(SIZES[1], TextSize::default());
        window.click(support::whole(&window, &PLAY).center());
        let sound = Recording::of_sound(Tone::new(LONG, then), speaker).unwrap();
        give(&mut window, &sound);
        until("it goes on", || sound.now().state != Stands::Playing);
        rest(&mut window);
        assert!(window.is_resting(), "{:?}", sound.now());
    }
}

/// The wave stands where the words stood, in the card, and is no more to a tool than those were: that hears the bar.
#[test]
fn a_sound_that_plays_shows_its_wave_in_the_card() {
    for size in SIZES {
        let case = format!("{size:?}");
        let mut window = unasked((size.0, 2_400.0), TextSize::default());
        window.click(support::whole(&window, &PLAY).center());
        let sound = tone(Quiet::still());
        give(&mut window, &sound);
        let place = support::whole(&window, &CARD);
        let bars = |window: &Shown| -> Vec<Rect> {
            let marks = window.app().marks().iter().filter_map(|it| match it {
                native_contract::Mark::Fill(at, _) => Some(*at),
                _ => None,
            });
            let is_bar = |it: &Rect| {
                it.width() < 5.0 && place.contains(it.corner()) && it.height() < place.height()
            };
            marks.filter(is_bar).collect()
        };
        let first = bars(&window);
        // At the beginning there is a wave on one side of the line alone.
        assert!(first.len() > 15, "{case}: {}", first.len());
        assert!(!says(&window, "Recording"), "{case}");
        let own = support::heard(&window, &CARD).unwrap();
        assert_eq!(own.label.as_deref(), Some("Recording"), "{case}");
        sound.seek(LONG / 2);
        window.frame();
        assert_ne!(bars(&window), first, "{case}: it follows what is heard");
    }
}

/// What a sound's view shows first is the sound: all of its card is in view beside the bar, at the largest letters on a phone too.
/// Where the item's head is too high for that it scrolls away with the content (D33), and the card has the room after that.
#[test]
fn all_of_the_wave_is_in_view() {
    for size in [(1280.0, 800.0), (390.0, 844.0)] {
        for text in [TextSize::default(), largest()] {
            let case = format!("{size:?}, {text:?}");
            let mut window = unasked(size, text);
            go_to(&mut window, &PLAY);
            press(&mut window, Key::Enter);
            give(&mut window, &tone(Quiet::still()));
            rest_playing(&mut window);
            let card = window.app().whole(&CARD);
            let card = card.unwrap_or_else(|| panic!("{case}: {:?}", window.app().extent(&CARD)));
            let em = window.app().app.theme().em(1.0);
            assert!(card.height() > 5.0 * em, "{case}: {card:?}");
            assert!(card.bottom <= support::whole(&window, &BAR).top, "{case}");
        }
    }
}

/// How high the bars are that stand in this place, each narrower than this.
fn bars(window: &Shown, place: Rect, wide: f32) -> Vec<f32> {
    let marks = window.app().marks().iter().filter_map(|it| match it {
        native_contract::Mark::Fill(at, _) => Some(*at),
        _ => None,
    });
    let is_bar = |it: &Rect| it.width() < wide && place.contains(it.center());
    marks.filter(is_bar).map(|it| it.height()).collect()
}

/// While a quiet sound is read nobody knows yet how far to lift it, and its bars would leap to their height.
#[test]
fn no_bar_shows_before_its_height_is_known() {
    let half = LONG / 2;
    let quiet = |until| envelope(|_| 0.0625, LONG, until);
    for (until, shows) in [(half, false), (LONG, true)] {
        let mut window = unasked(SIZES[0], TextSize::default());
        window.click(support::whole(&window, &PLAY).center());
        let sound = Recording::of_sound(Tone::new(LONG, Then::Ends), Quiet::still()).unwrap();
        give(&mut window, &sound.with_envelope(quiet(until)));
        rest_playing(&mut window);
        let wide = window.app().app.theme().em(0.29);
        let count = bars(&window, support::whole(&window, &CARD), wide).len();
        assert_eq!(count > 40, shows, "read until {until:?}: {count}");
    }
}

/// A quiet recording is lifted by its own loudness, alike in the wave and on the bar.
#[test]
fn a_quiet_sound_is_as_high_in_the_wave_as_on_the_bar() {
    let mut window = unasked(SIZES[0], TextSize::default());
    window.click(support::whole(&window, &PLAY).center());
    let sound = Recording::of_sound(Tone::new(LONG, Then::Ends), Quiet::still()).unwrap();
    // Eight times as loud is a half.
    let sound = sound.with_envelope(envelope(|_| 0.0625, LONG, LONG));
    give(&mut window, &sound);
    rest_playing(&mut window);
    let theme = window.app().app.theme().clone();
    let (card, place) = (
        support::whole(&window, &CARD),
        support::whole(&window, &PLACE),
    );
    // The most that a bar has is 20 em in the wave, or 0.72 of its place, and 0.9 of the slider.
    let most = (0.72 * (card.height() - 2.0 * theme.space.s)).min(theme.em(20.0));
    for (place, most) in [(card, most), (place, 0.9 * place.height())] {
        let all = bars(&window, place, theme.em(0.29));
        let half = |it: &&f32| (**it / most - 0.5).abs() < 0.02;
        let count = all.iter().filter(half).count();
        assert!(count > 40, "{count} of {all:?}, {most}");
    }
}

/// What can't be drawn is no fault to a person: the words stay in the card, and the bar has its plain track.
#[test]
fn a_sound_whose_shape_isn_t_known_plays_all_the_same() {
    let half = || Envelope::read(|| Ok(Tone::new(LONG, Then::Fails)));
    let none = || Envelope::read(|| Err::<Tone, _>(Fault::TooLong));
    for (case, envelope) in [("none", none()), ("damaged half way", half())] {
        let mut window = unasked(SIZES[0], TextSize::default());
        window.click(support::whole(&window, &PLAY).center());
        let sound = Recording::of_sound(Tone::new(LONG, Then::Ends), Quiet::still()).unwrap();
        let sound = sound.with_envelope(envelope);
        let envelope = sound.envelope().unwrap();
        until("it isn't read", || {
            envelope.known().progress != Progress::Reading
        });
        assert_eq!(envelope.known().until.is_zero(), case == "none");
        give(&mut window, &sound);
        rest_playing(&mut window);
        assert_eq!(sound.now().state, Stands::Playing, "{case}");
        has_words_alone(&window, case);
    }
}

/// The words are in the card, and the bar has its plain track.
#[track_caller]
fn has_words_alone(window: &Shown, case: &str) {
    assert_eq!(card(window), ("Recording".to_owned(), None), "{case}");
    assert!(says(window, "Recording"), "{case}");
    let place = support::whole(window, &PLACE);
    let marks = window.app().marks().iter().filter(
        |it| matches!(it, native_contract::Mark::Fill(at, _) if place.contains(at.center())),
    );
    // The track, as much of it as is heard, and the thumb.
    assert!((1..=3).contains(&marks.count()), "{case}");
}

/// The wave has the card while its file is read. Where that fails the words come back, in a pause too, when nothing else asks for a
/// frame.
#[test]
fn a_paused_sound_whose_reading_fails_has_its_words_again() {
    let mut window = unasked(SIZES[0], TextSize::default());
    window.click(support::whole(&window, &PLAY).center());
    let (lets_go, goes_on) = std::sync::mpsc::channel::<()>();
    let sound = Recording::of_sound(Tone::new(LONG, Then::Ends), Quiet::still()).unwrap();
    let sound = sound.with_envelope(Envelope::read(move || {
        let _ = goes_on.recv_timeout(SOON);
        Err::<Tone, _>(Fault::Damaged)
    }));
    give(&mut window, &sound);
    support::let_click_pass(&mut window);
    window.click(support::whole(&window, &OWN).center());
    rest_playing(&mut window);
    assert_eq!(sound.now().state, Stands::Paused);
    assert!(!says(&window, "Recording"), "the wave has the card");
    drop(lets_go);
    let envelope = sound.envelope().unwrap();
    until("it isn't read", || {
        envelope.known().progress != Progress::Reading
    });
    rest(&mut window);
    has_words_alone(&window, "in a pause");
    assert_eq!(window.wakes(), None);
}

/// On a phone the details take all of the window, and nobody sees the wave under them.
#[test]
fn a_sound_under_the_details_asks_for_no_frames() {
    let mut window = unasked(SIZES[1], TextSize::default());
    window.click(support::whole(&window, &PLAY).center());
    let sound = tone(Quiet::still());
    give(&mut window, &sound);
    rest_playing(&mut window);
    assert_eq!(window.wakes(), Some(Duration::ZERO));
    let details = Id::View(InView::Details);
    window.click(support::whole(&window, &details).center());
    rest_playing(&mut window);
    assert_eq!(sound.now().state, Stands::Playing);
    assert_eq!(window.wakes(), None);
}

/// While a paused sound is read its shape fills in, ten times a second at the most. Then there is nothing more to draw.
#[test]
fn a_paused_sound_asks_for_frames_until_it_is_read() {
    let mut window = unasked(SIZES[0], TextSize::default());
    window.click(support::whole(&window, &PLAY).center());
    let (lets_go, goes_on) = std::sync::mpsc::channel::<()>();
    let sound = Recording::of_sound(Tone::new(LONG, Then::Ends), Quiet::still()).unwrap();
    let file = Tone::new(LONG, Then::Ends);
    let sound = sound.with_envelope(Envelope::read(move || {
        let _ = goes_on.recv_timeout(SOON);
        Ok(file)
    }));
    give(&mut window, &sound);
    support::let_click_pass(&mut window);
    window.click(support::whole(&window, &OWN).center());
    assert_eq!(sound.now().state, Stands::Paused);
    rest_playing(&mut window);
    let least = Duration::from_millis(90);
    let wakes = window.wakes().unwrap();
    assert!((least..=SOON).contains(&wakes), "{wakes:?}");
    drop(lets_go);
    let envelope = sound.envelope().unwrap();
    until("it is read", || {
        envelope.known().progress == Progress::Whole
    });
    rest(&mut window);
    assert_eq!(window.wakes(), None);
}

/// What a tool hears, and what a person sees: how much is here, in quarters; that it plays by its button and its place; where
/// it ended or stopped, once; and nothing as the place moves.
#[test]
fn a_tool_hears_how_it_stands_and_not_each_moment() {
    let mut window = unasked(SIZES[1], TextSize::default());
    let more = Id::Region(Region::CardMore);
    let told = |window: &Shown, id: &Id| {
        let own = support::heard(window, id).unwrap();
        let name = own.label.as_deref().unwrap_or_default().to_owned();
        (own.role, name, own.live)
    };
    assert_eq!(told(&window, &more).2, None);
    window.click(support::whole(&window, &PLAY).center());
    for (read, said) in [
        (10_000, "The file has 3.2\u{a0}MB."),
        (900_000, "A quarter of 3.2\u{a0}MB is here."),
        (1_100_000, "A quarter of 3.2\u{a0}MB is here."),
        (SIZE, "All 3.2\u{a0}MB are here. Opening\u{2026}"),
    ] {
        hear(&mut window, Heard::Read(read));
        let own = told(&window, &more);
        assert_eq!((own.0, &*own.1), (Role::Status, said));
    }
    let sound = tone(Quiet::still());
    give(&mut window, &sound);
    assert!(support::is_gone(&window, &more), "the bar says the rest");
    assert_eq!(told(&window, &OWN).1, "Pause");
    let place = support::heard(&window, &PLACE).unwrap();
    assert_eq!((place.role, place.live), (Role::Slider, None));
    let said = place.value.as_deref().unwrap_or_default().to_owned();
    assert!(said.ends_with("of 3 minutes 55 seconds"), "{said}");
    let before = window.app().app.said().map(str::to_owned);
    for _ in 0..30 {
        window.frame();
    }
    assert_eq!(window.app().app.said().map(str::to_owned), before);

    for event in [Event::Ended, Event::Failed(Fault::ServerGone.into())] {
        let mut listens = state(&window).listens().into_iter();
        let own = listens.find(|it| matches!(it.source, Source::Recording(_)));
        let state = &mut window.app_mut().app.feed_mut().state;
        state.hear(&own.unwrap(), Heard::Recording(event.clone()));
        window.frame();
        let said = window.app().app.said().unwrap_or_default().to_owned();
        assert!(said.contains(NAME), "{event:?}: {said}");
    }
}

/// Each reason in words of the client's own, with what helps: Play once more, or Download. A file that can't play has no Play.
#[test]
fn what_went_wrong_says_why_and_what_helps() {
    for size in [SIZES[0], SIZES[1]] {
        // It didn't come.
        let mut window = unasked(size, TextSize::default());
        window.click(support::whole(&window, &PLAY).center());
        let lost = Error::Service(ServiceError::Network("connection reset".to_owned()));
        hear(&mut window, Heard::Failed(lost.clone()));
        rest(&mut window);
        let (head, more) = card(&window);
        assert_eq!(head, "This recording couldn't be played");
        assert_eq!(more, Some(lost.to_string()));
        let own = support::heard(&window, &Id::Region(Region::CardMore)).unwrap();
        assert_eq!((own.role, own.live), (Role::Alert, Some(Live::Assertive)));
        assert!(says(&window, "Try again"));

        for (then, speaker, head, more, again) in [
            (
                Then::Ends,
                Quiet::refusing(Fault::NoServer),
                "No sound can be heard",
                "There is no sound server. Press Play to try again.",
                true,
            ),
            (
                Then::Fails,
                Quiet::instant(),
                "The recording stopped",
                "The file is damaged. Open it in another program.",
                false,
            ),
        ] {
            let mut window = unasked(size, TextSize::default());
            window.click(support::whole(&window, &PLAY).center());
            let sound = Recording::of_sound(Tone::new(LONG, then), speaker).unwrap();
            give(&mut window, &sound);
            until("no fault", || {
                matches!(sound.now().state, Stands::Failed(_))
            });
            rest(&mut window);
            assert_eq!(card(&window), (head.to_owned(), Some(more.to_owned())));
            assert!(says(&window, more), "{size:?}: {more}");
            let own = window.app().page().find(&OWN).unwrap();
            assert_eq!(own.refused.is_none(), again, "{size:?}: {own:?}");
            support::apart(&window, head);
        }

        for (why, more) in [
            (Fault::AAC, "AAC isn't played."),
            (
                Fault::TooLong,
                "It is larger than the 1\u{a0}GB that are played.",
            ),
        ] {
            let refused = Preview::Unshown(Some(Trouble::from(why).to_string()));
            let window = opened(size, TextSize::default(), refused);
            let (head, said) = card(&window);
            assert_eq!(head, "This recording can't be played");
            let said = said.unwrap();
            assert!(said.starts_with(more), "{said}");
            assert!(support::is_gone(&window, &PLAY) && support::is_gone(&window, &BAR));
            support::whole(&window, &SAVE);
        }
    }
    const { assert!(SIZE < LONGEST) };
}
