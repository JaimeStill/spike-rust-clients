//! The bar of controls of whatever plays, a sound or a video: Play or Pause, the place in it, the time, and how loud it is.
//! It knows no sound: it shows a [`Player`], which the program says anew for each frame, and asks for a [`PlayerAct`].
//!
//! To use it, a program
//!
//! - keeps a [`PlayerBar`], and has a name of its own for each [`InPlayer`];
//! - declares it by [`PlayerBar::declare`] on its page, and has [`Page::slide`] answer by [`InPlayer::slid`]. Without the latter
//!   a debug build ends, by [`Page::used`];
//! - shows it by [`PlayerBar::show`], in a place of [`PlayerBar::height`];
//! - does each act: [`Player::asked`] says how it stands then, and the sound follows that. While that is still on its way to a
//!   place, [`Player::at`] stays the place that was asked for.

use crate::glyph::octicons;
use crate::wave::Loudness;
use crate::{Theme, glyph_button, glyph_button_size, shaped_slider, slider, slider_height};
use native_interface::aria::Role;
use native_interface::{Control, Kind, Slider, Tells};
use native_surface::{Color, Laid, Point, Rect};
use native_view::{Page, Ui};
use std::hash::Hash;
use std::rc::Rc;
use std::time::Duration;

/// How wide the place in it is at the least where all stands on one line, in em.
const PLACE: f32 = 12.0;
/// How wide the slider of how loud it is, in em.
const VOLUME: f32 = 6.0;
/// How far an arrow goes, and Page Up and Page Down, in seconds; and the most of a short one that each goes, as a share.
const STEPS: [(f64, f64); 2] = [(5.0, 0.1), (30.0, 0.25)];
/// How often it shows the place anew at the most, in seconds.
pub(crate) const FRAME: f64 = 1.0 / 30.0;

/// How something that plays stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    /// Whether it plays now.
    pub plays: bool,
    /// Where it is, in seconds: where a person last asked it to be, until it has come there.
    pub at: f64,
    /// How long it is, in seconds, where that is known.
    pub length: Option<f64>,
    /// How loud it is, from 0 to 1. While it is muted, how loud it will be.
    pub volume: f64,
    /// Whether it makes no sound.
    pub is_muted: bool,
    /// Why nothing can be done with it, as while it isn't ready.
    pub refused: Option<String>,
    /// Which file it is of all that this bar shows, as a number: what a person began on one isn't for the next.
    pub which: u64,
}

/// A part of the bar, to name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InPlayer {
    /// All of it.
    Bar,
    /// Play, or Pause.
    Play,
    /// The place in it.
    Place,
    /// The time, as text.
    Time,
    /// Mute, or Unmute.
    Mute,
    /// How loud it is.
    Volume,
}

/// What a person asks of whatever plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlayerAct {
    /// To play on, or from the start where it has ended.
    Play,
    /// To stop where it is.
    Pause,
    /// To go to this place, in seconds.
    Seek(f64),
    /// To make no sound, or to make it again.
    Mute(bool),
    /// To be this loud, from 0 to 1, and no longer muted.
    Volume(f64),
}

impl Player {
    /// Takes in what a person asked of it: how it stands once that is done. Gives the place that whatever plays has to go to,
    /// where it isn't to go on from where it is: the one that was asked for, or the start for Play at the end.
    #[must_use = "whatever plays has to go there"]
    pub fn asked(&mut self, act: PlayerAct) -> Option<f64> {
        let mut to = None;
        match act {
            PlayerAct::Play => {
                self.plays = true;
                to = (self.length.is_some_and(|end| self.at >= end)).then_some(0.0);
            }
            PlayerAct::Pause => self.plays = false,
            PlayerAct::Seek(at) => to = Some(at),
            PlayerAct::Mute(is_muted) => self.is_muted = is_muted,
            PlayerAct::Volume(volume) => (self.volume, self.is_muted) = (volume, false),
        }
        self.at = to.unwrap_or(self.at);
        to
    }
}

impl InPlayer {
    /// What a value asks for that a person moved this part to: what [`Page::slide`] answers with.
    pub fn slid(self, value: f64) -> Option<PlayerAct> {
        match self {
            Self::Place => Some(PlayerAct::Seek(value)),
            Self::Volume => Some(PlayerAct::Volume(value)),
            _ => None,
        }
    }
}

/// The bar. It keeps whether there is room for how loud it is, which is on the page only where it is drawn. So a program keeps
/// one for as long as it shows the bar: one that is made anew for each frame finds in each that there is room after all, and
/// wakes the window for the next, for ever.
#[derive(Debug, Default)]
pub struct PlayerBar {
    has_volume: bool,
}

/// Where its parts stand, from its corner.
struct Laying {
    play: Rect,
    place: Rect,
    time: Rect,
    mute: Rect,
    volume: Option<Rect>,
    /// How wide and high all of it is.
    size: (f32, f32),
}

impl PlayerBar {
    /// Declares it. `makes_way` is the control of the program's own that the bar comes in the place of, such as a Play over a
    /// picture, or `None` where there is none. The second press of a double click on that is then for nothing on the bar, nor is
    /// any press in the first moment. Its name is given in every frame that has the bar, though that Play is gone from the page by
    /// then: the page of the second press is the one that is asked.
    pub fn declare<'a, I: Clone + PartialEq + Hash + 'a, C: Clone + 'a>(
        &self,
        page: &mut Page<'a, I, C>,
        player: &Player,
        name: fn(InPlayer) -> I,
        act: impl Fn(PlayerAct) -> C,
        makes_way: Option<I>,
    ) {
        let usable = |control: Control<C>| Control {
            refused: player.refused.clone(),
            ..control
        };
        let bar = Control::inert("Player", Role::Group);
        page.open(name(InPlayer::Bar), bar, Vec::new());
        let (label, press) = if player.plays {
            ("Pause", PlayerAct::Pause)
        } else {
            ("Play", PlayerAct::Play)
        };
        let play = Control {
            starts: !player.plays,
            is_stop: player.plays,
            meaning: Some(player.which.wrapping_mul(2) | u64::from(player.plays)),
            ..Control::button(label, act(press))
        };
        page.add(name(InPlayer::Play), usable(play));

        let length = player.length.unwrap_or(0.0);
        let mut said = spoken(player.at);
        if player.length.is_some() {
            said = format!("{said} of {}", spoken(length));
        }
        let [step, leap] = STEPS.map(|(far, share)| (length * share).min(far));
        let place = Slider {
            now: player.at,
            ends: (0.0, length),
            step,
            leap,
            said,
            runs: player.plays,
            // Each costs what it takes to find the place, and scraps of sound tell nobody where they are.
            tells: Tells::LetGo,
        };
        let mut place = usable(Control {
            meaning: Some(player.which),
            ..Control::new("Place", Kind::Slider(place))
        });
        if player.length.is_none() && place.refused.is_none() {
            place.refused = Some("It isn't known how long it is".to_owned());
        }
        page.add(name(InPlayer::Place), place);
        let time = Control::inert(written(player, player.at).concat(), Role::Text);
        page.add(name(InPlayer::Time), time);

        let label = if player.is_muted { "Unmute" } else { "Mute" };
        let mute = Control::button(label, act(PlayerAct::Mute(!player.is_muted)));
        page.add(name(InPlayer::Mute), usable(mute));
        let mut alternates = vec![InPlayer::Play, InPlayer::Place, InPlayer::Mute];
        if self.has_volume {
            let muted = if player.is_muted { ", muted" } else { "" };
            let volume = Slider {
                now: player.volume,
                ends: (0.0, 1.0),
                step: 0.05,
                leap: 0.2,
                said: format!("{} percent{muted}", (player.volume * 100.0).round()),
                runs: false,
                tells: Tells::AsItMoves,
            };
            let volume = Control::new("Volume", Kind::Slider(volume));
            page.add(name(InPlayer::Volume), usable(volume));
            alternates.push(InPlayer::Volume);
        }
        page.close();
        let alternates = alternates.into_iter().map(name);
        page.alternate(alternates.chain(makes_way));
    }

    /// How high it is in a place as wide as this.
    pub fn height<I: Clone + PartialEq + Hash>(
        &self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        player: &Player,
        width: f32,
    ) -> f32 {
        lay(ui, theme, player, width).size.1
    }

    /// Shows it in a place of [`Self::height`], from side to side of it, the place in it with the shape of the sound where that is
    /// told, by what it stands on. While it plays and can be seen, it asks for the frame that will show it further on, and for none otherwise.
    pub fn show<I: Clone + PartialEq + Hash>(
        &mut self,
        ui: &mut Ui<'_, I>,
        theme: &Theme,
        player: &Player,
        name: fn(InPlayer) -> I,
        (rect, shape): (Rect, Option<(Loudness<'_>, Color)>),
    ) {
        let laid = lay(ui, theme, player, rect.width());
        let own = |it: Rect| it.moved(rect.left.round(), rect.top);
        ui.place(
            &name(InPlayer::Bar),
            own(Rect::new(0.0, 0.0, laid.size.0, laid.size.1)),
        );
        let icon = if player.plays {
            octicons::PAUSE
        } else {
            octicons::PLAY
        };
        let place = own(laid.place);
        match shape.filter(|_| player.length.is_some()) {
            Some(it) => shaped_slider(ui, theme, &name(InPlayer::Place), place, it),
            None => slider(ui, theme, &name(InPlayer::Place), (place, false)),
        }
        let held = ui.slid(&name(InPlayer::Place));
        time(ui, theme, player, (held, own(laid.time)));
        ui.place(&name(InPlayer::Time), own(laid.time));
        if let Some(volume) = laid.volume.filter(|_| self.has_volume) {
            let volume = own(volume);
            slider(
                ui,
                theme,
                &name(InPlayer::Volume),
                (volume, player.is_muted),
            );
        }
        // The buttons come last, for their hints to be over the rest.
        let sound = if player.is_muted {
            octicons::MUTED
        } else {
            octicons::SOUND
        };
        glyph_button(
            ui,
            theme,
            &name(InPlayer::Mute),
            (sound, None),
            own(laid.mute),
        );
        glyph_button(
            ui,
            theme,
            &name(InPlayer::Play),
            (icon, None),
            own(laid.play),
        );
        if self.has_volume != laid.volume.is_some() {
            self.has_volume = laid.volume.is_some();
            // The next page has it, or hasn't.
            ui.backend.wake_after(Duration::ZERO);
        }
        if player.plays && ui.shows(own(Rect::new(0.0, 0.0, laid.size.0, laid.size.1))) {
            let way = f64::from((place.width() - theme.size.m).max(1.0) * ui.scale());
            let pixel = player.length.map_or(1.0, |length| length / way);
            // The words say another second before the thumb is a pixel further, where it is long.
            let second = 1.0 - player.at.max(0.0).fract();
            let next = second.min(pixel).max(FRAME);
            ui.backend.wake_after(Duration::from_secs_f64(next));
        }
    }
}

/// Lays it out on one line where the place in it has room enough there, and else on two: Play and the place, and what is
/// said of them. How loud it is goes where that doesn't fit beside the time, since the system has that too. Mute never goes,
/// and has a line of its own before it would.
fn lay<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    player: &Player,
    width: f32,
) -> Laying {
    let width = width.max(1.0).floor();
    let (wide, high) = glyph_button_size(ui, theme, None);
    let line = slider_height(ui, theme).max(high);
    let (gap, near) = (theme.space.xs, theme.space.xs2);
    let time = widest(ui, theme, player);
    let volume = theme.em(VOLUME).round();
    let tail = time + gap + wide + near + volume;
    let on = |left: f32, top: f32, wide: f32| Rect::new(left, top, left + wide, top + line);
    // A button is as high as it is, in the middle of its line.
    let button = |left: f32, top: f32| {
        Rect::sized(
            Point::new(left, top + ((line - high) / 2.0).round()),
            wide,
            high,
        )
    };
    let from = wide + gap;
    if from + theme.em(PLACE) + gap + tail <= width {
        let first = width - tail;
        let mute = first + time + gap;
        return Laying {
            play: button(0.0, 0.0),
            place: on(from, 0.0, first - gap - from),
            time: on(first, 0.0, time),
            mute: button(mute, 0.0),
            volume: Some(on(mute + wide + near, 0.0, volume)),
            size: (width, line),
        };
    }
    let below = line + near;
    let place = on(from, 0.0, (width - from).max(1.0));
    let play = button(0.0, 0.0);
    let has_volume = tail <= width;
    let is_apart = time + gap + wide > width;
    let right = if has_volume {
        width - volume - near
    } else {
        width
    };
    let (ends, last) = if is_apart {
        (width, below + line + near)
    } else {
        (right - wide - gap, below)
    };
    Laying {
        play,
        place,
        time: on((ends - time).max(0.0), below, time.min(ends)),
        mute: button(right - wide, last),
        volume: has_volume.then(|| on(width - volume, below, volume)),
        size: (width, last + line),
    }
}

/// Shows the time at the right of its place. Where a person would go to is in the color of what they can act on.
fn time<I: Clone + PartialEq + Hash>(
    ui: &mut Ui<'_, I>,
    theme: &Theme,
    player: &Player,
    (held, rect): (Option<f64>, Rect),
) {
    // It is no control: how long the sound is can be read before it plays.
    let ink = if player.refused.is_some() {
        theme.muted
    } else {
        theme.ink
    };
    let first = held.map_or(ink, |_| theme.primary.ink);
    let mut right = rect.right;
    let [now, whole] = written(player, held.unwrap_or(player.at));
    for (text, ink) in [(whole, ink), (now, first)] {
        let words: Rc<Laid> = ui.words(&text, theme.control(ink));
        right -= words.width;
        let top = rect.top + (rect.height() - words.height) / 2.0;
        ui.backend.text(Point::new(right, top), &words, None);
    }
}

/// How wide the time can be: as its length twice, each digit as wide as the widest.
fn widest<I: Clone + PartialEq + Hash>(ui: &mut Ui<'_, I>, theme: &Theme, player: &Player) -> f32 {
    let style = theme.control(theme.ink);
    let digits = ('0'..='9').map(|it| (it, ui.words(&it.to_string(), style.clone()).width));
    let (digit, _) = digits.fold(('0', 0.0), |most, it| if it.1 > most.1 { it } else { most });
    let longest = player.length.unwrap_or(player.at);
    let [now, whole] = written(player, longest);
    let wide = |it: char| if it.is_ascii_digit() { digit } else { it };
    let both = [now, whole].map(|text| {
        let text: String = text.chars().map(wide).collect();
        ui.words(&text, style.clone()).width
    });
    both.iter().sum::<f32>().ceil()
}

/// The time as it is read, "1:05" and " / 3:00".
fn written(player: &Player, at: f64) -> [String; 2] {
    let whole = player.length.map(|it| format!(" / {}", clock(it)));
    [clock(at), whole.unwrap_or_default()]
}

/// The hours, minutes and seconds of a time.
fn parts(seconds: f64) -> [u64; 3] {
    let whole = seconds.max(0.0) as u64;
    [whole / 3600, whole / 60 % 60, whole % 60]
}

fn clock(seconds: f64) -> String {
    match parts(seconds) {
        [0, minutes, seconds] => format!("{minutes}:{seconds:02}"),
        [hours, minutes, seconds] => format!("{hours}:{minutes:02}:{seconds:02}"),
    }
}

/// A time as a tool says it, "1 minute 5 seconds".
fn spoken(seconds: f64) -> String {
    let named = parts(seconds).into_iter().zip(["hour", "minute", "second"]);
    let named = named.filter(|(count, _)| *count > 0);
    let named: Vec<_> = named
        .map(|(count, name)| format!("{count} {name}{}", if count == 1 { "" } else { "s" }))
        .collect();
    if named.is_empty() {
        "0 seconds".to_owned()
    } else {
        named.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::{clock, spoken};

    #[test]
    fn a_time_is_read_and_said() {
        for (seconds, read, said) in [
            (-1.0, "0:00", "0 seconds"),
            (0.9, "0:00", "0 seconds"),
            (61.0, "1:01", "1 minute 1 second"),
            (65.4, "1:05", "1 minute 5 seconds"),
            (180.0, "3:00", "3 minutes"),
            (3725.0, "1:02:05", "1 hour 2 minutes 5 seconds"),
            (7200.0, "2:00:00", "2 hours"),
        ] {
            assert_eq!(
                (clock(seconds).as_str(), spoken(seconds).as_str()),
                (read, said)
            );
        }
    }
}
