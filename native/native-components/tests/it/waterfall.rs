//! Lanes on one axis, in the layout of a body: what is painted of them and where, wide and narrow, however much there is.

use crate::reading::usual;
use native_components::layout::Part;
use native_components::{Body, Contents, Lane, Layout, Theme, Track, Waterfall};
use native_contract::{Driver, Mark, Watched};
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Text};
use native_surface::{Backend, Rect};
use native_view::{Page, Ui, width_inside};

on_each_backend!(
    a_lane_is_a_row_where_there_is_room_and_else_a_stack_in_one_order,
    a_bar_is_where_its_time_is_and_as_high_as_its_track,
    a_track_with_very_much_on_it_is_painted_by_its_width,
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    All,
    Axis,
    Lane(usize),
    Name(usize),
    Track(usize),
    Sum(usize),
}

struct Lanes {
    theme: Theme,
    width: f32,
    tracks: Vec<Track>,
    body: Body<Id>,
}

impl App for Lanes {
    type Id = Id;
    type Command = ();

    fn page(&self) -> Page<'_, Id, ()> {
        let mut page = Page::default();
        page.open(Id::All, Control::inert("Lanes", Role::Main), Vec::new());
        self.body.declare(&mut page);
        for at in 0..self.tracks.len() {
            let own = [
                (Id::Name(at), format!("lane {at}")),
                (Id::Track(at), "its time".to_owned()),
            ];
            // The last comes to nothing that is said.
            let sum = (at + 1 < self.tracks.len()).then(|| (Id::Sum(at), "its sum".to_owned()));
            let parts = own.into_iter().chain(sum);
            page.text(Id::Lane(at), parts.map(|(id, said)| (id, Text::from(said))));
        }
        page.close();
        page
    }

    fn run(&mut self, (): (), _: &mut dyn Backend) {}

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let view = Rect::new(0.0, 0.0, self.width, 400.0);
        ui.place(&Id::All, view);
        let page = Contents::of(ui, &Id::All);
        let lanes: Vec<_> = (0..self.tracks.len())
            .map(|at| Lane {
                whole: Id::Lane(at),
                name: Id::Name(at),
                track: Id::Track(at),
                summary: Some(Id::Sum(at)).filter(|it| page.ids().contains(it)),
            })
            .collect();
        let axis = [(0.0, "0s".to_owned()), (0.5, "1s".to_owned())];
        let (theme, tracks) = (&self.theme, &self.tracks);
        let parts: Part<Id> =
            Waterfall::new(width_inside(self.width)).parts(ui, theme, Id::Axis, &lanes);
        let layout = Layout {
            parts,
            size: &|_, _, _| None,
            paint: &|ui, id, place| match id {
                Id::Axis => Waterfall::axis(ui, theme, place, &axis),
                Id::Lane(_) => Waterfall::lane(ui.backend, theme, place),
                Id::Track(at) => {
                    Waterfall::track(ui.backend, theme, place, &axis, &tracks[*at]);
                }
                _ => {}
            },
        };
        self.body.lay(ui, theme, (&Id::All, view), layout);
    }
}

fn open<D: Driver<Lanes>>(width: f32, tracks: Vec<Track>) -> D {
    let lanes = Lanes {
        theme: usual(false),
        width,
        tracks,
        body: Body::new("lanes"),
    };
    let mut window = D::open((width, 400.0), Watched::new(lanes));
    window.frame();
    window.rest();
    window
}

fn at<D: Driver<Lanes>>(window: &D, id: Id) -> Rect {
    window
        .app()
        .extent(&id)
        .unwrap_or_else(|| panic!("{id:?} isn't there"))
}

fn a_lane_is_a_row_where_there_is_room_and_else_a_stack_in_one_order<D: Driver<Lanes>>() {
    for (width, is_row) in [(900.0, true), (390.0, false)] {
        let window = open::<D>(width, vec![Track::default(); 3]);
        let [name, track, sum] = [Id::Name(0), Id::Track(0), Id::Sum(0)].map(|it| at(&window, it));
        if is_row {
            assert!(name.right <= track.left && track.right <= sum.left);
        } else {
            assert!(name.bottom <= track.top && track.bottom <= sum.top);
            assert!(track.width() > 340.0, "{track:?}");
        }
        for lane in [1, 2] {
            let other = at(&window, Id::Track(lane));
            assert_eq!((other.left, other.right), (track.left, track.right));
            assert!(at(&window, Id::Lane(lane - 1)).bottom <= at(&window, Id::Lane(lane)).top);
        }
    }
}

/// What is filled within a track besides its ground, by its place in it from 0 to 1, in the order that it is painted in.
fn stands<D: Driver<Lanes>>(window: &D, lane: usize) -> Vec<(f32, f32)> {
    let track = at(window, Id::Track(lane));
    let marks = window.app().marks().iter();
    let fills = marks.filter_map(|mark| match mark {
        Mark::Fill(rect, _) => Some(*rect),
        _ => None,
    });
    let own = fills.filter(|it| it.top == track.top && it.bottom == track.bottom && *it != track);
    let share = |x: f32| (x - track.left) / track.width();
    own.map(|it| (share(it.left), share(it.right))).collect()
}

fn a_bar_is_where_its_time_is_and_as_high_as_its_track<D: Driver<Lanes>>() {
    let track = Track {
        bars: vec![(0.25, 0.5, false), (0.75, 1.0, true)],
        ticks: vec![0.6],
    };
    let window = open::<D>(900.0, vec![track]);
    let stands = stands(&window, 0);
    let wanted = [(0.25, 0.5), (0.75, 1.0), (0.6, 0.6)];
    // The axis' lines are under them.
    assert_eq!(stands.len(), 2 + wanted.len(), "{stands:?}");
    for (stands, wanted) in stands[2..].iter().zip(wanted) {
        let off = (stands.0 - wanted.0).abs().max((stands.1 - wanted.1).abs());
        assert!(off < 0.01, "{stands:?} for {wanted:?}");
    }
}

fn a_track_with_very_much_on_it_is_painted_by_its_width<D: Driver<Lanes>>() {
    let share = |at: u16| f32::from(at) / 20_000.0;
    let track = Track {
        bars: (0..20_000)
            .map(|at| (share(at), share(at + 1), false))
            .collect(),
        ticks: (0..20_000).map(share).collect(),
    };
    let window = open::<D>(390.0, vec![track]);
    let count = stands(&window, 0).len();
    assert!((300..=2 * 390 + 2).contains(&count), "{count}");
}
