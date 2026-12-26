//! A recording in an item: its card, with a button that has it fetched and plays it, in whose place the bar of a player stands
//! once it is here.
//!
//! The recording itself says how it stands, once for each frame, and what a person does with it goes to it by the state's one command. While
//! it plays the bar asks for the next frame, and while it doesn't nothing does.

use super::card::{Card, to_open};
use super::item::Far;
use super::names::asked;
use super::session::Piece;
use super::{Command, Id, Screen};
use crate::Feed;
use mikoshi_domain::content::kind::Kind;
use mikoshi_domain::content::recording::video::Frame;
use mikoshi_domain::content::recording::{Film, Helps, Now, Recording, State as Stands, Trouble};
use mikoshi_domain::error::{Error, sentence};
use mikoshi_domain::items::size_in_words;
use mikoshi_state::command::{Command as Asked, Playing};
use mikoshi_state::focus::InView;
use mikoshi_state::view::{ContentView, ItemView, Playback};
use native_components::glyph::octicons;
use native_components::layout::{Align, Part};
use native_components::{InPlayer, Player, PlayerAct, Theme};
use native_interface::aria::Role;
use native_interface::node_id;
use native_surface::{Colors, Picture, Point, Rect, Turn};
use native_view::{Page, Ui};
use std::sync::Arc;
use std::time::Duration;

const PLAY: Id = Id::View(InView::Play);
const BAR: Id = Id::Player(InPlayer::Bar);

/// How much of the window's height the place of a video's picture may take, so that its bar stands in the window with it, and
/// how many times as large as it is a picture is drawn at the most.
const STAGE: f32 = 0.5;
const ENLARGED: f32 = 4.0;

/// What the bar of a recording is tried again by.
const PRESS: &str = "Press Play";

/// What is said before anybody asks for it, by how large it is.
fn unasked(all: &str) -> String {
    format!("Play fetches all of it first: {all}.")
}

/// What speaks against one of these before anybody has it, and what may help.
fn doubted(why: &Trouble, what: &str) -> String {
    let said = format!("Most {what}s of this kind won\u{2019}t play here: {why}.");
    let named = match &why.helps {
        Helps::Installing(packages) => named(packages),
        _ => None,
    };
    match named {
        Some(it) => format!("{said} Install {it}, then press Play."),
        None => said,
    }
}

/// What is said once all of it was read.
fn opening(all: &str) -> String {
    format!("All {all} are here. Opening\u{2026}")
}

/// What to do about a trouble, after why, where a person tries again by this.
fn helped(why: &Trouble, by: &str, opens: bool) -> String {
    let said = sentence(&why.to_string());
    let then = match &why.helps {
        Helps::Play | Helps::Opening => format!("{by} to try again."),
        Helps::Installing(packages) => {
            let what = named(packages).unwrap_or_else(|| "it".to_owned());
            let open = if opens { "" } else { "download the file to " };
            format!("Install {what} and try again, or {open}open it in another program.")
        }
        Helps::Nothing => format!("{} in another program.", to_open(opens)),
    };
    format!("{said} {then}")
}

/// What half of a recording takes that doesn't play, after why.
fn takes(why: &Trouble) -> String {
    let named = match &why.helps {
        Helps::Installing(packages) => named(packages),
        _ => None,
    };
    named
        .map(|it| format!(" It takes {it}."))
        .unwrap_or_default()
}

/// These packages in words, where there are any.
fn named(packages: &[&str]) -> Option<String> {
    let (last, others) = packages.split_last()?;
    Some(if others.is_empty() {
        format!("the package {last}")
    } else {
        format!("the packages {} and {last}", others.join(", "))
    })
}

/// A picture of a video, as the toolkit takes it.
fn picture(frame: &Arc<Frame>) -> Option<Picture> {
    let (red, blue) = frame.colours.matrix.weights();
    Picture::of_film(native_surface::Film {
        size: frame.size,
        turn: Turn {
            quarters: frame.turn.quarters,
            is_mirrored: frame.turn.is_mirrored,
        },
        colors: Colors {
            red,
            blue,
            is_full: frame.colours.is_full,
        },
        pixels: Arc::<Frame>::clone(frame),
    })
}

/// Where a picture of this shape goes in its place: in the middle, as large as there is room.
fn fitted((wide, high): (u32, u32), place: Rect) -> Rect {
    let (wide, high) = (wide.max(1) as f32, high.max(1) as f32);
    let part = (place.width() / wide).min(place.height() / high);
    let part = part.min(ENLARGED);
    let (wide, high) = ((wide * part).max(1.0), (high * part).max(1.0));
    let middle = place.center();
    let corner = Point::new(middle.x - wide / 2.0, middle.y - high / 2.0);
    Rect::sized(corner, wide, high)
}

/// Whether it plays a recording: the button, or the bar that takes its place.
pub(super) fn is_playing(id: &Id) -> bool {
    *id == PLAY || *id == BAR
}

/// What a person asks of a recording, as the state takes it.
fn playing(act: PlayerAct) -> Command {
    asked(Asked::Recording(match act {
        PlayerAct::Play => Playing::Play,
        PlayerAct::Pause => Playing::Pause,
        PlayerAct::Seek(to) => Playing::Seek(Duration::try_from_secs_f64(to).unwrap_or_default()),
        PlayerAct::Mute(is_muted) => Playing::Mute(is_muted),
        PlayerAct::Volume(volume) => Playing::Volume(volume as f32),
    }))
}

/// What a slider that was moved asks for.
pub(super) fn slid(id: &Id, value: f64) -> Option<Command> {
    match id {
        Id::Player(part) => part.slid(value).map(playing),
        _ => None,
    }
}

impl<F: Feed> Screen<F> {
    /// Asks the recording that shows how it stands, once for a frame and after each command: so that all of a frame shows it
    /// one way, whatever happens to it meanwhile.
    pub(super) fn look_at_recording(&mut self) {
        self.stands = self.feed.state().recording().map(Recording::now);
    }

    fn own_content(&self) -> Option<&ContentView> {
        self.item().and_then(ItemView::content)
    }

    /// How a person stands with the recording in the item, where it is one that plays here, or may.
    pub(super) fn playback(&self) -> Option<Playback> {
        self.own_content()?.playback()
    }

    /// Whether the item is a recording that plays here, or may.
    pub(super) fn is_recording(&self) -> bool {
        self.playback().is_some()
    }

    /// Whether it is one to watch.
    fn is_video(&self) -> bool {
        let detail = self.detail();
        detail.is_some_and(|it| Kind::of(&it.item.media_type) == Kind::Video)
    }

    /// What it is called.
    fn called(&self) -> (&'static str, &'static str) {
        if self.is_video() {
            ("Video", "video")
        } else {
            ("Recording", "recording")
        }
    }

    /// The pictures of the video that is open.
    fn film(&self) -> Option<&Film> {
        self.stands.as_ref()?.film.as_ref()
    }

    /// Whether the place of a picture has one, or is about to: then the words that stood there go, unless there is something to
    /// say.
    pub(super) fn is_watched(&self) -> bool {
        self.film().is_some()
    }

    /// The card of a recording, by how it stands. How much of it is here is said as `far` says it.
    pub(super) fn recording_card(&self, far: Far) -> Option<Card> {
        let content = self.own_content()?;
        let item = &self.detail()?.item;
        let (size, opens) = (item.size, self.feed.state().may_be_opened(item));
        let all = size_in_words(size);
        let (name, what) = self.called();
        let (heading, more) = if let Some(error) = content.shown().error() {
            let heading = format!("This {what} couldn\u{2019}t be played");
            let more = match error {
                Error::Unplayed(why) => helped(why, "Press the button", opens),
                error => error.to_string(),
            };
            (heading, more)
        } else if let Some(Playback::Coming(read)) = content.playback() {
            let more = if read >= size {
                opening(&all)
            } else {
                far.said(read, size)
            };
            (format!("Fetching the {what}"), more)
        } else if let Some(now) = &self.stands {
            match &now.state {
                _ if now.is_waiting => (name.to_owned(), "Waiting\u{2026}".to_owned()),
                Stands::Failed(why) if why.helps == Helps::Play => (
                    "No sound can be heard".to_owned(),
                    helped(why, PRESS, opens),
                ),
                Stands::Failed(why) => (format!("The {what} stopped"), helped(why, PRESS, opens)),
                _ if let Some(why) = self.unseen() => {
                    let more = sentence(&why.to_string()) + &takes(why);
                    ("It plays without its picture".to_owned(), more)
                }
                _ => (name.to_owned(), String::new()),
            }
        } else {
            (name.to_owned(), self.untouched(&all))
        };
        Some(Card {
            icon: if self.is_video() {
                octicons::VIDEO
            } else {
                octicons::SOUND
            },
            heading,
            more,
        })
    }

    /// Why a video that is open has no picture, which is said where that would be.
    fn unseen(&self) -> Option<&Trouble> {
        let now = self.stands.as_ref()?;
        now.lacks
            .as_ref()
            .filter(|_| self.is_video() && now.film.is_none())
    }

    /// What is said of one that nobody asked for.
    fn untouched(&self, all: &str) -> String {
        let fetches = unasked(all);
        let doubt = self.own_content().and_then(ContentView::doubt);
        match doubt.map(|why| doubted(why, self.called().1)) {
            Some(doubt) => format!("{doubt} {fetches}"),
            None => fetches,
        }
    }

    /// What is to be known of it beside its bar as it plays: that it has no sound and why, or that its colors are for another
    /// screen.
    pub(super) fn recording_note(&self) -> Option<String> {
        let now = self.stands.as_ref()?;
        if self.unseen().is_some() {
            return None;
        }
        if let Some(why) = &now.lacks {
            let what = if now.film.is_some() {
                "It plays without sound"
            } else {
                "It plays without its picture"
            };
            return Some(format!("{what}: {why}.{}", takes(why)));
        }
        let is_hdr = |it: &Arc<Frame>| it.colours.is_hdr;
        let is_hdr = now.film.as_ref()?.frame.as_ref().is_some_and(is_hdr);
        is_hdr.then(|| "It was made for a brighter screen, so its colors are off here.".to_owned())
    }

    /// How high a video's picture may be in a card as wide as this, of which so much shows at once: a part of the window, and no
    /// more than leaves its bar in view. It is known before the first picture comes, and stays whatever that turns out to be.
    pub(super) fn most_watched(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        (width, room): (f32, f32),
    ) -> Option<f32> {
        let has = self.is_recording() && self.is_video();
        has.then(|| {
            let beneath = self.bar_height(ui, width) + theme.space.s + 2.0 * theme.focus_reach;
            (room - beneath).min(self.high * STAGE).max(1.0)
        })
    }

    /// Shows the picture for this moment, and asks for the frame that shows the next.
    pub(super) fn show_film(&self, ui: &mut Ui<'_, Id>, place: Rect) {
        let Some(film) = self.film() else {
            return;
        };
        if !ui.shows(place) {
            return;
        }
        if let Some(frame) = &film.frame
            && let Some(picture) = picture(frame)
        {
            ui.backend.picture(fitted(frame.shown(), place), &picture);
        }
        if let Some(next) = film.next {
            ui.backend.wake_after(next);
        }
    }

    /// What a card may say from Play to the end, unless something fails: it has room for each of them all along, so that
    /// nothing moves beneath a person's hand as one takes the place of another.
    pub(super) fn recording_sayings(&self) -> Vec<(String, String)> {
        let size = self
            .detail()
            .filter(|_| self.is_recording())
            .map(|it| it.item.size);
        let of = |size: u64| {
            let all = size_in_words(size);
            let far = Far::Exact.said(size.saturating_sub(1), size);
            let (name, what) = self.called();
            let fetching = format!("Fetching the {what}");
            vec![
                (name.to_owned(), self.untouched(&all)),
                (fetching.clone(), far),
                (fetching, opening(&all)),
            ]
        };
        size.map(of).unwrap_or_default()
    }

    /// What that is to a tool: news as it is fetched, and a trouble where that failed. That a recording stopped was told already.
    pub(super) fn recording_role(&self) -> Role {
        match self.playback() {
            Some(Playback::Lost) => Role::Alert,
            Some(Playback::Coming(_)) => Role::Status,
            Some(Playback::Open) if self.unseen().is_some() => Role::Status,
            _ => Role::Text,
        }
    }

    /// How long it is: as what decodes it knows, at its end where it ended, and until either is known as the service says.
    fn length(&self, now: &Now) -> Option<Duration> {
        let ended = (now.state == Stands::Ended).then_some(now.place);
        let told = || self.detail()?.item.duration;
        now.length.or(ended).or_else(told)
    }

    /// The recording as its bar shows it.
    fn player(&self) -> Option<Player> {
        let (now, loudness) = (self.stands.as_ref()?, self.feed.state().loudness());
        let refused = match &now.state {
            Stands::Failed(why) if matches!(why.helps, Helps::Nothing | Helps::Installing(_)) => {
                Some(sentence(&why.to_string()))
            }
            _ => None,
        };
        Some(Player {
            plays: now.state == Stands::Playing,
            at: now.place.as_secs_f64(),
            length: self.length(now).map(|it| it.as_secs_f64()),
            volume: loudness.volume.into(),
            is_muted: loudness.is_muted,
            refused,
            // The bar doubles it.
            which: node_id(&self.detail()?.item.id).0 >> 1,
        })
    }

    /// Declares the bar, where a recording is open.
    pub(super) fn declare_bar(&self, page: &mut Page<'_, Id, Command>) {
        if let Some(player) = self.player() {
            // The second press of a double click on Play lands on the bar, and is for nothing there.
            self.here
                .bar
                .declare(page, &player, Id::Player, playing, Some(PLAY));
        }
    }

    /// How high the bar is in a place this wide: also before one is open, by what the service says of its length.
    pub(super) fn bar_height(&self, ui: &mut Ui<'_, Id>, width: f32) -> f32 {
        let told = self.detail().and_then(|it| it.item.duration);
        let player = self.player().unwrap_or(Player {
            plays: false,
            at: 0.0,
            length: Some(told.unwrap_or_default().as_secs_f64()),
            volume: 1.0,
            is_muted: false,
            refused: None,
            which: 0,
        });
        self.here.bar.height(ui, &self.theme, &player, width)
    }

    /// The button that plays it, or the bar, in a place as high as the bar, so that nothing beneath moves as that comes. The
    /// button of a video stands [over it](Self::lay_button), where the picture will.
    pub(super) fn lay_playing(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        ids: &[Id],
        width: f32,
    ) -> Option<Piece> {
        let own = ids.iter().find(|id| is_playing(id))?.clone();
        let high = self.bar_height(ui, width);
        let is_bar = own == BAR;
        let own = (is_bar || !self.is_video()).then(|| Part::named(own));
        let own = own.map(|it| if is_bar { it.width(width) } else { it });
        let place = Part::column().align_items(Align::Center).width(width);
        Some(place.height(high).margin_top(theme.space.s).with(own))
    }

    /// The button that plays a video, in a place that is there all along: beneath what is said where its picture will be.
    pub(super) fn lay_button(
        &self,
        ui: &mut Ui<'_, Id>,
        theme: &Theme,
        ids: &[Id],
    ) -> Option<Piece> {
        let high = native_components::label_size(ui, theme, "Play").1;
        let place = Part::column().height(high).margin_top(theme.space.s);
        let own = ids.contains(&PLAY).then(|| Part::named(PLAY));
        self.is_video().then(|| place.with(own))
    }

    /// Shows the bar.
    pub(super) fn show_bar(&mut self, ui: &mut Ui<'_, Id>, theme: &Theme, place: Rect) {
        if let Some(player) = self.player() {
            self.here.bar.show(ui, theme, &player, Id::Player, place);
        }
    }
}
