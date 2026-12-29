//! The marks of steps, beside one another: what is painted of each.

use crate::reading::usual;
use native_components::{StepMark, Theme, step};
use native_contract::{Driver, Mark, Watched};
use native_frame::App;
use native_interface::Control;
use native_interface::aria::Role;
use native_surface::{Backend, Point, Rect};
use native_view::{Page, Ui};

on_egui!(each_mark_has_a_sign_of_its_own,);

/// One mark, alone in its window.
struct One(Theme, StepMark);

impl App for One {
    type Id = u8;
    type Command = ();

    fn page(&self) -> Page<'_, u8, ()> {
        let mut page = Page::default();
        page.open(0, Control::inert("Steps", Role::Main), Vec::new());
        page.close();
        page
    }

    fn run(&mut self, (): (), _: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        ui.place(&0, Rect::new(0.0, 0.0, 100.0, 100.0));
        step(ui, &self.0, Point::new(10.0, 10.0), (self.1, None));
    }
}

/// What is painted of it, without its colors.
fn painted<D: Driver<One>>(mark: StepMark) -> Vec<String> {
    let mut window = D::open((100.0, 100.0), Watched::new(One(usual(false), mark)));
    window.frame();
    let signs = window.app().marks().iter().map(|mark| match mark {
        Mark::Fill(rect, _) => format!("filled {rect:?}"),
        Mark::Edge(rect, ..) => format!("ring {rect:?}"),
        Mark::Text(text) => text.text.clone(),
        Mark::Path(path, ..) => format!("{path:?}"),
        Mark::Picture(rect, _) => format!("picture {rect:?}"),
    });
    signs.collect()
}

/// None is told by its color alone, and one that nobody knows isn't taken for one that waits.
fn each_mark_has_a_sign_of_its_own<D: Driver<One>>() {
    let [waiting, unknown] = [StepMark::Waiting(1), StepMark::Unknown].map(painted::<D>);
    let others = [
        StepMark::Waiting(2),
        StepMark::Active,
        StepMark::Done,
        StepMark::Failed,
        StepMark::Stopped,
        StepMark::Partly,
    ];
    let mut found = vec![waiting.clone(), unknown.clone()];
    found.extend(others.map(painted::<D>));
    for (at, signs) in found.iter().enumerate() {
        assert!(!signs.is_empty(), "nothing is painted of the mark {at}");
        assert!(
            !found[..at].contains(signs),
            "the mark {at} is like another: {signs:?}"
        );
    }
    let words = |signs: &[String]| signs.last().cloned();
    assert_eq!(words(&waiting).as_deref(), Some("1"));
    assert_eq!(words(&unknown).as_deref(), Some("?"));
    // The ring is the same.
    assert_eq!(waiting[..waiting.len() - 1], unknown[..unknown.len() - 1]);
}
