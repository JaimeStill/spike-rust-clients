//! What the contract asks of a low window with the largest text, and that it refuses what breaks it.

use crate::reading::usual;
use native_components::{Kind, Theme, button, look};
use native_contract::{Driver, Look, keep_low};
use native_frame::App;
use native_interface::Control;
use native_interface::aria::Role;
use native_surface::{Backend, Point, Rect};
use native_view::{List, Page, Ui};

on_each_backend!(a_low_window_s_faults_are_refused_and_a_known_one_is_struck_once_it_is_mended,);

fn worn(look: Look) -> Theme {
    assert!(look.large);
    usual(look.dark).with_text(Theme::LARGEST)
}

/// What is wrong with a [`Room`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fault {
    None,
    /// The second button reaches past the window's bottom.
    Cut,
    /// It lies on the first.
    Over,
    /// It lies on the words.
    OnWords,
    /// It lies on a text of no region's, all of which it hides.
    OverText,
    /// It is higher than the window and begins at its top, and nothing scrolls it.
    High,
    /// The same, where its region scrolls it, which is none.
    Scrolled,
    /// The same, where the region is a strip, and another that the same list shows has the rest, which is none.
    Shared,
    /// The same, where it shows in the strip alone.
    InStrip,
    /// Its region scrolls it, and is higher than the window too.
    InCut,
    /// The region that scrolls it has 30 points, and it is higher.
    Squeezed,
    /// Its region scrolls it, and it reaches over the window's top.
    Above,
    /// Its region scrolls it, and it reaches over the window's right side.
    Beyond,
    /// A region that nothing places.
    Nowhere,
    /// The same, which says that it is only told. That is none.
    OnlyTold,
    /// A button that nothing places, and that says it is only told, which none that does something can be.
    ToldButton,
    /// Two more things to read, in one place, with another's text partly over both. That is none.
    Twins,
    /// The same, the second a little lower.
    TwinsApart,
    /// The same in one place, each with a text of its own.
    TwinTexts,
}

/// Two buttons, and words between them, in one region.
struct Room(Theme, Fault);

const AROUND: u8 = 0;
const FIRST: u8 = 1;
const WORDS: u8 = 2;
const SECOND: u8 = 3;
const BENEATH: u8 = 4;
const TWINS: [u8; 2] = [5, 6];

impl Fault {
    fn is_scrolled(self) -> bool {
        use Fault::{Above, Beyond, InCut, InStrip, Scrolled, Shared, Squeezed};
        matches!(
            self,
            Scrolled | Shared | InStrip | InCut | Squeezed | Above | Beyond
        )
    }

    /// Whether one list shows two regions.
    fn is_shared(self) -> bool {
        matches!(self, Self::Shared | Self::InStrip)
    }

    fn is_twins(self) -> bool {
        matches!(self, Self::Twins | Self::TwinsApart | Self::TwinTexts)
    }
}

/// How high the strip is: too low to read in alone.
const STRIP: f32 = 60.0;

fn high_at(window: Rect) -> Rect {
    Rect::new(320.0, 0.0, 380.0, window.bottom + 50.0)
}

impl App for Room {
    type Id = u8;
    type Command = u8;

    fn page(&self) -> Page<'_, u8, u8> {
        let mut page = Page::default();
        page.open(AROUND, Control::inert("Room", Role::Region), Vec::new());
        if self.1.is_scrolled() {
            page.scrolls("room");
        }
        page.add(FIRST, Control::button("First", FIRST));
        page.add(WORDS, Control::inert("Some words", Role::Paragraph));
        page.add(SECOND, Control::button("Second", SECOND));
        for id in TWINS.into_iter().filter(|_| self.1.is_twins()) {
            page.add(id, Control::inert("It", Role::Paragraph));
        }
        page.close();
        if matches!(self.1, Fault::Nowhere | Fault::OnlyTold) {
            let beneath = Control {
                is_only_told: self.1 == Fault::OnlyTold,
                ..Control::inert("Beneath", Role::Region)
            };
            page.open(BENEATH, beneath, Vec::new());
            page.close();
        }
        if self.1 == Fault::ToldButton {
            let button = Control {
                is_only_told: true,
                ..Control::button("Beneath", BENEATH)
            };
            page.add(BENEATH, button);
        }
        if self.1.is_shared() {
            page.open(BENEATH, Control::inert("Beneath", Role::Region), Vec::new());
            page.scrolls("room");
            page.close();
        }
        page
    }

    fn run(&mut self, _command: u8, _backend: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let Self(theme, fault) = self;
        let window = ui.window();
        ui.backend.fill(window, 0.0, theme.bg.base);
        let around = Rect {
            bottom: match fault {
                Fault::InCut => window.bottom + 100.0,
                Fault::Squeezed => 30.0,
                Fault::Shared | Fault::InStrip => STRIP,
                _ => window.bottom,
            },
            ..window
        };
        ui.place(&AROUND, around);
        if fault.is_scrolled() {
            // There is a list, as the page says. What stands in it is placed beneath, as a program with the fault would.
            let list = &mut List::new("room", false);
            let look = look(theme, around.width());
            list.show_one(
                ui,
                around,
                &look,
                (around.height(), None),
                (None, |_, _| None),
                |_, _| {},
            );
        }
        if fault.is_shared() {
            ui.place(
                &BENEATH,
                Rect {
                    top: STRIP,
                    ..window
                },
            );
        }
        button(ui, theme, Kind::Plain, &FIRST, |_, _| {
            Point::new(12.0, 12.0)
        });
        ui.place(&WORDS, Rect::new(12.0, 200.0, 300.0, 240.0));
        let high = high_at(window);
        let high = match fault {
            Fault::High | Fault::Scrolled | Fault::Shared | Fault::InCut => Some(high),
            Fault::Above => Some(Rect { top: -20.0, ..high }),
            Fault::Beyond => Some(Rect {
                right: window.right + 20.0,
                ..high
            }),
            _ => None,
        };
        if *fault == Fault::Squeezed {
            let low = Rect::new(320.0, 0.0, 380.0, 40.0);
            ui.within(around, |ui| ui.place(&SECOND, low));
            return;
        }
        if *fault == Fault::InStrip {
            ui.within(around, |ui| ui.place(&SECOND, high_at(window)));
            return;
        }
        if let Some(high) = high {
            ui.place(&SECOND, high);
            return;
        }
        if *fault == Fault::OverText {
            let words = ui.words("It", theme.words(theme.ink));
            ui.backend.text(Point::new(40.0, 312.0), &words, None);
        }
        if fault.is_twins() {
            for (id, down) in TWINS.into_iter().zip([0.0, 6.0]) {
                let down = if *fault == Fault::TwinsApart {
                    down
                } else {
                    0.0
                };
                let place = Rect::new(12.0, 110.0 + down, 300.0, 180.0 + down);
                ui.place(&id, place);
                let own = match fault {
                    // A text of something else's, such as a notice, lies partly over both.
                    Fault::Twins => -10.0,
                    _ => 0.0,
                };
                if id == TWINS[0] || *fault == Fault::TwinTexts {
                    let words = ui.words("It", theme.words(theme.ink));
                    let at = Point::new(place.left, place.top + own);
                    ui.backend.text(at, &words, None);
                }
            }
        }
        let top = match fault {
            Fault::Cut => window.bottom - 20.0,
            Fault::Over => 20.0,
            Fault::OnWords => 220.0,
            _ => 300.0,
        };
        button(ui, theme, Kind::Plain, &SECOND, |_, _| {
            Point::new(12.0, top)
        });
    }
}

fn a_low_window_s_faults_are_refused_and_a_known_one_is_struck_once_it_is_mended<
    D: Driver<Room>,
>() {
    let cut = "3 is cut";
    for (fault, known, said) in [
        (Fault::None, None, None),
        (Fault::Cut, None, Some(cut)),
        (Fault::Cut, Some(cut), None),
        (
            Fault::None,
            Some(cut),
            Some("known, and mended: [\"3 is cut\"]"),
        ),
        (Fault::Over, None, Some("3 is over 1")),
        (Fault::Over, Some(cut), Some("3 is over 1")),
        (Fault::OnWords, None, Some("3 is over 2")),
        (Fault::OverText, None, Some("3 hides \"It\"")),
        (Fault::High, None, Some("nothing scrolls it")),
        (Fault::Scrolled, None, None),
        (Fault::Shared, None, None),
        (Fault::InStrip, None, Some(cut)),
        (Fault::InCut, None, Some("what scrolls it is cut itself")),
        (Fault::Squeezed, None, Some(cut)),
        (Fault::Above, None, Some(cut)),
        (Fault::Beyond, None, Some(cut)),
        (Fault::Nowhere, None, Some("4, a Region has no place")),
        (Fault::OnlyTold, None, None),
        (Fault::ToldButton, None, Some("4, a Button has no place")),
        (Fault::Twins, None, None),
        (Fault::TwinsApart, None, Some("6 is over 5")),
        (Fault::TwinTexts, None, Some("6 is over 5")),
    ] {
        let kept = std::panic::catch_unwind(|| {
            keep_low::<D, _>(|look| Room(worn(look), fault), known.as_slice())
        });
        let told = match kept {
            Ok(looked) => {
                assert_eq!(looked, 4, "both, there and back");
                None
            }
            Err(panic) => panic.downcast_ref::<String>().cloned(),
        };
        match said {
            None => assert_eq!(told, None, "{fault:?}"),
            Some(said) => assert!(
                told.as_ref().is_some_and(|told| told.contains(said)),
                "{fault:?}: {told:?}"
            ),
        }
    }
}
