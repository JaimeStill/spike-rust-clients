//! The bar of a player in each way that it can stand, under each other, over no sound. The first one goes by the clock, so that
//! it plays, pauses, is sought and ends as one over a sound would.

use native_components::{InPlayer, Player, PlayerAct, PlayerBar, Theme, look, ring};
use native_frame::App;
use native_interface::Control;
use native_interface::aria::Role;
use native_surface::{Backend, Input, Point, Rect};
use native_view::{List, Page, Ui};

/// A name for each bar's parts, by its place among them, and for its title.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Page,
    Title(usize),
    In(usize, InPlayer),
}

pub struct Players {
    theme: Theme,
    list: List<(), ()>,
    all: Vec<(&'static str, Player, PlayerBar)>,
    time: f64,
}

/// Each way that a bar can stand.
pub fn states() -> Vec<(&'static str, Player)> {
    let ready = Player {
        plays: false,
        at: 0.0,
        length: Some(180.0),
        volume: 0.7,
        is_muted: false,
        refused: None,
        which: 0,
    };
    let refused = Some("It is being read".to_owned());
    let paused = Player {
        at: 65.0,
        ..ready.clone()
    };
    vec![
        ("Goes by the clock", ready.clone()),
        ("Paused", paused.clone()),
        (
            "At its end",
            Player {
                at: 180.0,
                ..ready.clone()
            },
        ),
        (
            "Muted",
            Player {
                is_muted: true,
                ..paused.clone()
            },
        ),
        (
            "Not ready",
            Player {
                refused: refused.clone(),
                ..ready.clone()
            },
        ),
        (
            "Of no known length",
            Player {
                refused,
                length: None,
                ..ready
            },
        ),
        (
            "An hour and more",
            Player {
                at: 3725.37,
                length: Some(10_800.0),
                ..paused
            },
        ),
    ]
}

impl Players {
    pub fn new(theme: Theme) -> Self {
        let all = states().into_iter().enumerate();
        let all = all.map(|(index, (title, player))| {
            let which = index as u64;
            (title, Player { which, ..player }, PlayerBar::default())
        });
        Self {
            theme,
            list: List::new("players", false),
            all: all.collect(),
            time: 0.0,
        }
    }
}

/// How each bar names its parts. The bars are a fixed few here; a program with one bar has one such function.
const NAMES: [fn(InPlayer) -> Id; 7] = [
    |part| Id::In(0, part),
    |part| Id::In(1, part),
    |part| Id::In(2, part),
    |part| Id::In(3, part),
    |part| Id::In(4, part),
    |part| Id::In(5, part),
    |part| Id::In(6, part),
];

impl App for Players {
    type Id = Id;
    type Command = (usize, PlayerAct);

    fn begin(&mut self, input: &Input, _backend: &mut dyn Backend) {
        let step = input.time - std::mem::replace(&mut self.time, input.time);
        // The clock stands in for a sound: whoever has one says where that is.
        for (_, player, _) in self.all.iter_mut().filter(|it| it.1.plays) {
            let end = player.length.unwrap_or(f64::INFINITY);
            player.at = (player.at + step).min(end);
            player.plays = player.at < end;
        }
    }

    fn page(&self) -> Page<'_, Id, (usize, PlayerAct)> {
        let mut page = Page::default();
        page.open(Id::Page, Control::inert("Players", Role::Main), Vec::new());
        page.scrolls("players");
        for ((index, (title, player, bar)), name) in self.all.iter().enumerate().zip(NAMES) {
            page.add(Id::Title(index), Control::inert(*title, Role::Paragraph));
            bar.declare(&mut page, player, name, move |act| (index, act));
        }
        page.close();
        page.slide = Some(|id, value| match id {
            Id::In(index, part) => Some((*index, part.slid(value)?)),
            _ => None,
        });
        page
    }

    fn run(&mut self, (index, act): (usize, PlayerAct), _backend: &mut dyn Backend) {
        let player = &mut self.all[index].1;
        match act {
            PlayerAct::Play => {
                if player.length.is_some_and(|end| player.at >= end) {
                    player.at = 0.0;
                }
                player.plays = true;
            }
            PlayerAct::Pause => player.plays = false,
            PlayerAct::Seek(at) => player.at = at,
            PlayerAct::Mute(is_muted) => player.is_muted = is_muted,
            PlayerAct::Volume(volume) => (player.volume, player.is_muted) = (volume, false),
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let theme = self.theme.clone();
        let window = ui.window();
        ui.backend.fill(window, 0.0, theme.bg.base);
        ui.place(&Id::Page, window);
        let look = look(&theme, window.width());
        let (left, width) = (theme.space.m, window.width() - 2.0 * theme.space.m);
        // Where each title and bar stands, from the top of all.
        let mut high = theme.space.m;
        let mut places = Vec::new();
        for (title, player, bar) in &self.all {
            let words = ui.words(title, theme.small(theme.muted));
            let named = Rect::sized(Point::new(left, high), words.width, words.height);
            let at = Point::new(left, named.bottom + theme.space.xs2);
            let place = Rect::sized(at, width, bar.height(ui, &theme, player, width));
            high = place.bottom + theme.space.m;
            places.push((words, named, place));
        }
        // What has the focus comes into view with all of its bar.
        let on = match ui.focus() {
            Some(Id::In(index, _)) => Some(&places[*index].2),
            _ => None,
        };
        let size = (high, on.map(|it| (it.top, it.bottom)));
        self.list
            .show_one(ui, window, &look, size, (None, |_, _| None), |_, _| {});
        let top = self.list.top(0);
        ui.within(window, |ui| {
            let all = self.all.iter_mut().zip(&places).zip(NAMES).enumerate();
            for (index, (((_, player, bar), (words, named, place)), name)) in all {
                let named = named.moved(0.0, top);
                ui.place(&Id::Title(index), named);
                ui.backend.text(named.corner(), words, None);
                bar.show(ui, &theme, player, name, place.moved(0.0, top));
            }
        });
        if ui.is_marked(&Id::Page) {
            ring(ui, &theme, window.inset(theme.space.xs2, theme.space.xs2));
        }
    }
}
