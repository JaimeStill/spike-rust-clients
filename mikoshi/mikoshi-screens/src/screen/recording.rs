//! A recording in an item: its card, with a button that has it fetched and plays it, in whose place the bar of a player stands
//! once it is here.
//!
//! The recording itself says how it stands, once for each frame, and what a person does with it goes to it by the state's one command. While
//! it plays the bar asks for the next frame, and while it doesn't nothing does.

use super::card::Card;
use super::item::Far;
use super::names::asked;
use super::session::Piece;
use super::{Command, Id, Screen};
use crate::Feed;
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::recording::{Helps, Recording, State as Stands};
use mikoshi_domain::error::sentence;
use mikoshi_domain::items::size_in_words;
use mikoshi_state::command::{Command as Asked, Playing};
use mikoshi_state::focus::InView;
use mikoshi_state::view::{ContentView, ItemView};
use native_components::glyph::octicons;
use native_components::layout::{Align, Part};
use native_components::{InPlayer, Player, PlayerAct, Theme};
use native_interface::aria::Role;
use native_interface::node_id;
use native_surface::Rect;
use native_view::{Page, Ui};
use std::time::Duration;

const PLAY: Id = Id::View(InView::Play);
const BAR: Id = Id::Player(InPlayer::Bar);

const RECORDING: &str = "Recording";
const FETCHING: &str = "Fetching the recording";

/// What is said before anybody asks for it, by how large it is.
fn unasked(all: &str) -> String {
    format!("Play fetches all of it first: {all}.")
}

/// What is said once all of it was read.
fn opening(all: &str) -> String {
    format!("All {all} are here. Opening\u{2026}")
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

    /// Whether the item is a recording that plays here, or was to.
    pub(super) fn is_recording(&self) -> bool {
        self.own_content()
            .is_some_and(|it| match it.shown().shown() {
                Some(shown) => matches!(shown, Preview::Playable(_) | Preview::Recording(_)),
                None => it.plays(),
            })
    }

    /// Whether it is being fetched for a person who asked to play it.
    pub(super) fn is_coming(&self) -> bool {
        self.own_content().is_some_and(|it| it.coming().is_some())
    }

    /// Whether that came to nothing, and may be tried again.
    pub(super) fn is_stopped(&self) -> bool {
        self.own_content()
            .is_some_and(|it| it.plays() && it.shown().error().is_some())
    }

    /// The card of a recording, by how it stands. How much of it is here is said as `far` says it.
    pub(super) fn recording_card(&self, far: Far) -> Option<Card> {
        let content = self.own_content()?;
        let size = self.detail()?.item.size;
        let all = size_in_words(size);
        let (heading, more) = if let Some(error) = content.shown().error() {
            (
                "This recording couldn\u{2019}t be played",
                error.to_string(),
            )
        } else if let Some(read) = content.coming() {
            let more = if read >= size {
                opening(&all)
            } else {
                far.said(read, size)
            };
            (FETCHING, more)
        } else if let Some(now) = &self.stands {
            match now {
                now if now.is_waiting => (RECORDING, "Waiting for the file\u{2026}".to_owned()),
                now => match &now.state {
                    Stands::Failed(why) if why.helps == Helps::Play => {
                        let why = sentence(&why.to_string());
                        (
                            "No sound can be heard",
                            format!("{why} Press Play to try again."),
                        )
                    }
                    Stands::Failed(why) => {
                        let why = sentence(&why.to_string());
                        let then = "Download it to open it in another program.";
                        ("The recording stopped", format!("{why} {then}"))
                    }
                    _ => (RECORDING, String::new()),
                },
            }
        } else {
            (RECORDING, unasked(&all))
        };
        Some(Card {
            icon: octicons::SOUND,
            heading: heading.to_owned(),
            more,
        })
    }

    /// What a card may say from Play to the end, unless something fails: it has room for each of them all along, so that
    /// nothing moves beneath a person's hand as one takes the place of another.
    pub(super) fn recording_sayings(&self) -> Vec<(&'static str, String)> {
        let size = self
            .detail()
            .filter(|_| self.is_recording())
            .map(|it| it.item.size);
        let of = |size: u64| {
            let all = size_in_words(size);
            let far = Far::Exact.said(size.saturating_sub(1), size);
            vec![
                (RECORDING, unasked(&all)),
                (FETCHING, far),
                (FETCHING, opening(&all)),
            ]
        };
        size.map(of).unwrap_or_default()
    }

    /// What that is to a tool: news as it is fetched, and a trouble where that failed. That a sound stopped was told already.
    pub(super) fn recording_role(&self) -> Role {
        if self.is_stopped() {
            Role::Alert
        } else if self.is_coming() {
            Role::Status
        } else {
            Role::Text
        }
    }

    /// The recording as its bar shows it.
    fn player(&self) -> Option<Player> {
        let (now, loudness) = (self.stands.as_ref()?, self.feed.state().loudness());
        let refused = match &now.state {
            Stands::Failed(why) if why.helps != Helps::Play => Some(sentence(&why.to_string())),
            _ => None,
        };
        Some(Player {
            plays: now.state == Stands::Playing,
            at: now.place.as_secs_f64(),
            length: now.length.map(|it| it.as_secs_f64()),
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

    /// The button that plays it, or the bar, in a place as high as the bar, so that nothing beneath moves as that comes.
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
        let own = Part::named(own);
        let own = if is_bar { own.width(width) } else { own };
        let place = Part::column().align_items(Align::Center).width(width);
        Some(place.height(high).margin_top(theme.space.s).with([own]))
    }

    /// Shows the bar.
    pub(super) fn show_bar(&mut self, ui: &mut Ui<'_, Id>, theme: &Theme, place: Rect) {
        if let Some(player) = self.player() {
            self.here.bar.show(ui, theme, &player, Id::Player, place);
        }
    }
}
