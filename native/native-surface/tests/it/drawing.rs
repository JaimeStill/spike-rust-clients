//! What is painted, as plain data: boxes and colors, a path's outlines, how a text's lines spread, and where a field's text
//! stands.

use native_interface::aria::Bounds;
use native_surface::{
    Color, Family, Generic, Job, Laid, Line, Outline, Path, Point, Rect, Shaped, Style, Weight,
    caret_after, taken_back, text_place,
};
use std::any::Any;

const BLACK: Color = Color::new(0, 0, 0);

#[test]
fn boxes_that_lie_apart_have_nothing_in_common() {
    let one = Rect::sized(Point::new(10.0, 10.0), 20.0, 20.0);
    let both = one.cut(&Rect::new(20.0, 0.0, 50.0, 15.0));
    assert_eq!(both, Rect::new(20.0, 10.0, 30.0, 15.0));
    let apart = one.cut(&one.moved(30.0, 0.0));
    assert!(apart.width() < 0.0);
    assert_eq!(
        one.join(one.moved(30.0, 0.0)),
        Rect::new(10.0, 10.0, 60.0, 30.0)
    );
    assert_eq!(one.moved(3.0, 4.0), Rect::new(13.0, 14.0, 33.0, 34.0));
    assert_eq!(one.center(), Point::new(20.0, 20.0));
    assert_eq!(one.corner().moved(3.0, 4.0), Point::new(13.0, 14.0));
    let told = Bounds {
        left: 10.0,
        top: 10.0,
        right: 30.0,
        bottom: 30.0,
    };
    assert_eq!(Bounds::from(one), told);
    assert!(one.contains(Point::new(30.0, 30.0)) && !one.contains(Point::new(30.1, 30.0)));
}

#[test]
fn a_color_fades_by_what_it_covers_alone() {
    let half = Color::rgba(10, 20, 30, 200).faded(0.5);
    assert_eq!(half.parts(), [10, 20, 30, 100]);
    assert_eq!(BLACK.faded(2.0), BLACK);
}

#[test]
fn a_path_s_outlines_end_at_a_close_or_a_move_and_go_on_from_where_they_began() {
    let at = Point::new;
    let path = Path::new()
        .line_to(at(1.0, 1.0))
        .line_to(at(5.0, 1.0))
        .line_to(at(5.0, 5.0))
        .close()
        .line_to(at(9.0, 9.0))
        .move_to(at(7.0, 7.0));
    let outlines = path.outlines(0.1);
    let start = at(1.0, 1.0);
    let square = Outline {
        points: vec![start, start, at(5.0, 1.0), at(5.0, 5.0)],
        is_closed: true,
    };
    let after = Outline {
        points: vec![start, at(9.0, 9.0)],
        is_closed: false,
    };
    // The last has one place, and covers nothing.
    assert_eq!(outlines, [square, after]);
    assert_eq!(outlines[0].lines().last(), Some((at(5.0, 5.0), start)));
    assert_eq!(outlines[1].lines().count(), 1);
    assert_eq!(path.bounds(), Some(Rect::new(1.0, 1.0, 9.0, 9.0)));
    assert_eq!(Path::of(path.segments()), path);
    assert_eq!(path.segments().len(), 7);
    assert_eq!(Path::new().close().bounds(), None);
    let placed = path.placed(2.0, at(1.0, 0.0)).bounds();
    assert_eq!(placed, Some(Rect::new(3.0, 2.0, 19.0, 18.0)));
}

#[test]
fn a_curve_is_cut_into_lines_that_stay_near_it() {
    // A quarter of a circle, whose places are all as far from its middle.
    let (radius, handle) = (100.0_f32, 55.228_47);
    let path = Path::new().move_to(Point::new(radius, 0.0)).cubic_to(
        Point::new(radius, handle),
        Point::new(handle, radius),
        Point::new(0.0, radius),
    );
    for tolerance in [1.0, 0.1] {
        let outlines = path.outlines(tolerance);
        let far = outlines[0].lines().map(|(from, to)| {
            let middle = (from.x + to.x, from.y + to.y);
            (radius - middle.0.hypot(middle.1) / 2.0).abs()
        });
        // The curve itself strays from the circle by less than 0.03.
        let most = far.fold(0.0, f32::max);
        assert!(most <= tolerance + 0.03, "{most} for {tolerance}");
    }
    // It takes no more lines than that needs: 6, and 19 for a tenth of the distance.
    let count = |tolerance| path.outlines(tolerance)[0].lines().count();
    assert_eq!((count(1.0), count(0.1)), (6, 19));
}

#[test]
fn a_stack_is_monospace_by_its_last_name() {
    let mono = Family::stack(["Fira Code", "ui-monospace"]);
    assert!(mono.is_monospace());
    assert!(!Family::stack(["Fira Code", "sans-serif"]).is_monospace());
    assert!(!Family::default().is_monospace());
    for generic in Generic::ALL {
        assert_eq!(Generic::from_css(generic.css()), Some(generic));
    }
}

#[test]
fn a_style_changes_in_one_thing_and_keeps_the_rest() {
    let plain = Style::new(20.0, BLACK);
    assert_eq!(plain.line.to_bits(), 29.0_f32.to_bits());
    let family = Family::Generic(Generic::Monospace);
    let other = plain
        .clone()
        .in_family(family.clone())
        .weighing(Weight::BOLD);
    let weight = Weight::BOLD;
    assert_eq!(
        other,
        Style {
            family,
            weight,
            ..plain
        }
    );
}

#[test]
fn a_weight_is_held_to_what_faces_have() {
    assert_eq!(
        [0, 550, 1000].map(|it| Weight::new(it).get()),
        [100, 550, 900]
    );
    assert!(Weight::BOLD.is_bold() && !Weight::new(599).is_bold());
}

/// A backend's text, in which every letter is 10 wide and which says how often it was asked for its lines.
struct Tens(std::rc::Rc<std::cell::Cell<usize>>);

impl Shaped for Tens {
    fn lines(&self, text: &str) -> Vec<Line> {
        self.0.set(self.0.get() + 1);
        let stops = (0..=text.len()).map(|it| (it, it as f32 * 10.0));
        vec![Line {
            top: 0.0,
            bottom: 14.0,
            stops: stops.collect(),
            hard: false,
        }]
    }
    fn longest_word(&self) -> f32 {
        50.0
    }
    fn any(&self) -> &dyn Any {
        self
    }
}

#[test]
fn a_text_s_lines_are_worked_out_once_and_say_where_its_letters_are() {
    let asked = std::rc::Rc::default();
    let mut job = Job::new("Save ", Style::new(14.0, BLACK));
    job.push("all", Style::new(14.0, BLACK).weighing(Weight::BOLD));
    assert_eq!((job.text.as_str(), &job.styles[1].0), ("Save all", &(5..8)));
    let laid = Laid::new(
        job,
        (80.0, 14.0),
        1,
        Box::new(Tens(std::rc::Rc::clone(&asked))),
    );
    assert_eq!(asked.get(), 0);
    assert_eq!(laid.lines()[0].spread(&(5..8)), Some((50.0, 80.0)));
    assert_eq!(laid.lines()[0].spread(&(6..40)), Some((60.0, 80.0)));
    assert_eq!(laid.lines()[0].spread(&(8..40)), None);
    assert_eq!(asked.get(), 1);
    assert!(laid.shaped().is::<Tens>());
    assert_eq!(laid.longest_word().to_bits(), 50.0_f32.to_bits());
}

#[test]
fn a_field_shows_whole_lines_in_its_middle() {
    let field = Rect::sized(Point::ZERO, 200.0, 50.0);
    let one = text_place(field, 20.0, false);
    assert_eq!(one, Rect::new(8.0, 15.0, 192.0, 35.0));
    let two = text_place(field, 20.0, true);
    assert_eq!(two, Rect::new(8.0, 5.0, 192.0, 45.0));
    // A field that rounding made a little too low for its lines keeps them all.
    let low = Rect::sized(Point::ZERO, 200.0, 59.95);
    assert!((text_place(low, 20.0, true).height() - 59.95).abs() < 0.001);
}

#[test]
fn backspace_takes_an_emoji_whole_and_of_a_letter_its_last_mark() {
    assert_eq!(taken_back("a"), 1);
    // An e with its accent as a character of its own.
    assert_eq!(taken_back("e\u{301}"), 2);
    let family = "\u{1F469}\u{200D}\u{1F467}";
    assert_eq!(taken_back(family), family.len());
    assert_eq!(taken_back(""), 0);
}

#[test]
fn the_caret_stays_at_its_letters_where_only_what_is_before_them_changed() {
    assert_eq!(caret_after("note", "a note", 2), 4);
    assert_eq!(caret_after("a note", "note", 4), 2);
    assert_eq!(caret_after("note", "other", 2), 5);
}
