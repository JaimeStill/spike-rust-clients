//! What can't be taken back takes no press until it has stood for half a second: in any order of what a program, a window and
//! a person may do before one, by values alone.
//!
//! What an accessibility tool asks for isn't in it: a tool names the control that it means, so the half second doesn't hold it, which
//! was decided with the rule (A28 in `context/questions.md`), and `a_tool_names_what_it_means` in `native-components` has it.
//!
//! [`may_act`] says the rule from the frames that were shown, all of them, and knows nothing of how the crate keeps count.

use native_interaction::{Drawn, Interaction, Next, Page, Part, Room, Wrote};
use native_interface::aria::Role;
use native_interface::{Control, Key, Press};
use native_surface::{DOUBLE_CLICK, Event, Input, Point, Rect};

/// How long it has to have stood, in seconds, and how far it may be from where it came to stand and be there still.
const STOOD: f64 = 0.5;
const SLACK: f32 = 1.0;
/// The button's height, and that of the view that it scrolls in.
const HIGH: f32 = 40.0;
const VIEW: f32 = 400.0;

const ASK: &str = "ask";
const OTHER: &str = "other";

/// What happens before a frame.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// Nothing, for as long as this.
    Waits(f64),
    /// The program moves the button by this much.
    Moves(f32),
    /// The person scrolls by this much.
    Scrolls(f32),
    /// Both, in one frame.
    ScrollsAndMoves(f32, f32),
    /// The button comes to do something else, of whoever's doing.
    Means,
    /// What the button is in is another of the same name, as after a navigation.
    Renews,
    /// The button goes, or comes back.
    Goes,
    /// A dialog covers it from now on, or no longer, and lies on it or not.
    Covers { lies_on_it: bool },
    /// The view ends here from now on.
    Ends(f32),
    /// The person presses where the button was shown last, and lets go in the same frame, or this much later.
    Presses { is_finger: bool, lasts: f64 },
    /// They press this far down the window, and nothing of that is the button.
    PressesBeside(f32),
    /// They press a key that the button hears once the focus is there, which Tab takes there first.
    Types(Key),
}

/// A frame as it was shown.
#[derive(Clone, Copy, Debug)]
struct Shown {
    time: f64,
    /// Where the button would be if the person had never scrolled.
    stands: f32,
    /// What it does, and which it is: none where it isn't there, or is covered.
    does: Option<(u64, u64)>,
    /// How much of it is in view, and whether the person scrolled in this frame.
    shows: f32,
    is_scrolled: bool,
}

/// Whether a press that finds these frames may be for a button that does this, and whether it has to be. Between the two is
/// what comes into view as the person scrolls and by itself at once.
fn may_act(frames: &[Shown], does: (u64, u64)) -> (bool, bool) {
    let Some(last) = frames.last() else {
        return (false, false);
    };
    let from = last.time - STOOD;
    // The last frame of before, which shows how it stood as the half second began.
    let Some(first) = frames.iter().rposition(|it| it.time <= from) else {
        return (false, false);
    };
    let stood = &frames[first..];
    let is_same = stood.iter().all(|it| it.does == Some(does));
    // One place has them all by it, so two of them may be twice as far from each other. A little more is a rounding.
    let places = || stood.iter().map(|it| it.stands);
    let apart = places().fold(f32::MIN, f32::max) - places().fold(f32::MAX, f32::min);
    let is_there = apart <= 2.0 * SLACK + 0.01;
    let half = HIGH / 2.0;
    let has_come = |both: &[Shown], by_hand: bool| {
        both[0].shows < half && both[1].shows >= half && (by_hand || !both[1].is_scrolled)
    };
    let may = is_same && is_there && !stood.windows(2).any(|it| has_come(it, false));
    let must = is_same
        && stood.iter().all(|it| it.stands == last.stands)
        && stood.iter().all(|it| it.shows >= HIGH);
    (may, must)
}

struct World {
    own: Interaction<&'static str>,
    time: f64,
    /// Where the button is, and where the person has scrolled to.
    stands: f32,
    scrolled: f32,
    does: (u64, u64),
    is_there: bool,
    is_covered: bool,
    is_under: bool,
    end: f32,
    frames: Vec<Shown>,
    /// Where the button was in view in the last of them.
    shown: Option<Rect>,
    /// When the last press was, and where, if it was on something else. A double click takes its time from there, as in the code, in
    /// Windows, GTK and Qt, and not from when they let go.
    other: Option<(f64, Point)>,
    /// When something else was pressed last, also if the button was pressed since.
    beside: f64,
}

impl World {
    fn new() -> Self {
        Self {
            own: Interaction::default(),
            time: 10.0,
            stands: 100.0,
            scrolled: 0.0,
            does: (1, 1),
            is_there: true,
            is_covered: false,
            is_under: false,
            end: VIEW,
            frames: Vec::new(),
            shown: None,
            other: None,
            beside: f64::NEG_INFINITY,
        }
    }

    fn page(&self) -> Page<'static, &'static str, (u64, u64)> {
        let mut page = Page::default();
        page.generation("part", self.does.1);
        page.cover(self.is_covered.then(|| "It is covered".to_owned()));
        page.open("part", Control::inert("Part", Role::Region), Vec::new());
        page.scrolls("list");
        if self.is_there {
            let button = Control {
                is_final: true,
                meaning: Some(self.does.0),
                ..Control::button("Approve", self.does)
            };
            page.add(ASK, button);
        }
        page.close();
        page.cover(None);
        page.add(OTHER, Control::button("Other", (0, 0)));
        page
    }

    fn place(&self) -> Rect {
        let top = self.stands - self.scrolled;
        Rect::new(0.0, top, 100.0, top + HIGH)
    }

    /// Shows a frame in which this happened, a while after the last. Gives what was sent to the button.
    fn frame(&mut self, wait: f64, by_hand: f32, events: Vec<Event>) -> Vec<(u64, u64)> {
        self.time += wait;
        let input = Input {
            size: (100.0, 600.0),
            time: self.time,
            events,
            ..Input::default()
        };
        let mut own = std::mem::take(&mut self.own);
        let mut sent = Vec::new();
        let mut changed = own.begin(input);
        let rested = loop {
            changed = match changed.next(self.page(), Vec::new()) {
                Next::Landed(_, round) | Next::Focus(round) => round,
                Next::Command(command, round) => {
                    sent.push(command);
                    round
                }
                Next::Rest(round) => break round,
            };
        };
        let (place, view) = (self.place(), Rect::new(0.0, 0.0, 100.0, self.end));
        let shown = place.cut(&view);
        let drawn = |id, rect, shown| Drawn {
            id,
            rect,
            shown,
            part: Part::Whole,
            drags: false,
            handle: false,
        };
        let seen = rested.show(|lent, scene| {
            // A list says how it was moved before what is in it is drawn.
            scene.show_room(Room {
                list: "list",
                rect: view,
                above: 1000.0,
                below: 1000.0,
                by_hand: f64::from(by_hand),
            });
            if self.is_there {
                scene.place(drawn(ASK, place, shown));
                lent.takes_press(&ASK, scene);
            }
            let other = if self.is_under {
                view
            } else {
                Rect::new(0.0, 500.0, 100.0, 540.0)
            };
            scene.place(drawn(OTHER, other, other));
        });
        let wrote = seen.tell(self.page(), |_, _| {});
        assert!(matches!(wrote, Wrote::Nothing(_)));
        self.own = own;
        self.shown = Some(shown);
        self.frames.push(Shown {
            time: self.time,
            stands: self.stands,
            does: (self.is_there && !self.is_covered).then_some(self.does),
            shows: shown.height().max(0.0),
            is_scrolled: by_hand != 0.0,
        });
        sent.retain(|it| *it != (0, 0));
        sent
    }

    /// Holds a press to the rule, which found these frames.
    fn holds(&self, (before, is_on_it): (usize, bool), sent: &[(u64, u64)], count: &mut Count) {
        let frames = &self.frames[..before];
        let last = frames.last().and_then(|it| it.does);
        let (may, must) = last.map_or((false, false), |it| may_act(frames, it));
        assert!(sent.len() <= 1, "one press sent {sent:?}");
        match sent {
            [it] => {
                assert_eq!(Some(*it), last, "it did what the button hadn't said");
                assert!(may, "it was sent before its time");
                count.sent += 1;
            }
            _ => {
                assert!(!must || !is_on_it, "a press that had to count sent nothing");
                count.kept += 1;
            }
        }
    }

    fn take(&mut self, step: Step, count: &mut Count) {
        let short = 0.016;
        let mut sent = Vec::new();
        match step {
            Step::Waits(by) => sent = self.frame(by, 0.0, Vec::new()),
            Step::Moves(by) => self.stands += by,
            Step::Scrolls(by) => {
                self.scrolled += by;
                sent = self.frame(short, by, Vec::new());
            }
            Step::ScrollsAndMoves(by, moved) => {
                self.scrolled += by;
                self.stands += moved;
                sent = self.frame(short, by, Vec::new());
            }
            Step::Means => self.does.0 += 1,
            Step::Renews => self.does.1 += 1,
            Step::Goes => self.is_there = !self.is_there,
            Step::Covers { lies_on_it } => {
                self.is_covered = !self.is_covered;
                self.is_under = self.is_covered && lies_on_it;
            }
            Step::Ends(at) => self.end = at,
            Step::Presses { is_finger, lasts } => {
                let at = self.place().center();
                let down = Event::Down {
                    at,
                    touch: is_finger,
                    shift: false,
                };
                let found = self.frames.len();
                let last = self.frames.last().and_then(|it| it.does.and(self.shown));
                let is_on = last.is_some_and(|it| it.contains(at));
                let mut sent = Vec::new();
                // What changed since the last frame came before the press too, and nobody has seen it yet.
                let is_as_shown = self.frames.last().is_some_and(|it| {
                    it.does == (self.is_there && !self.is_covered).then_some(self.does)
                        && it.stands == self.stands
                });
                let is_in_view = at.y > 0.0 && at.y < self.end && self.end == VIEW;
                let is_after_another = self.time - self.beside < STOOD + 0.001;
                let pressed = self.time + short;
                if lasts > 0.0 {
                    sent = self.frame(short, 0.0, vec![down]);
                    sent.extend(self.frame(lasts, 0.0, vec![Event::Up(at)]));
                } else {
                    sent.extend(self.frame(short, 0.0, vec![down, Event::Up(at)]));
                }
                let is_on_it = is_as_shown && is_in_view && !is_after_another;
                self.holds((found, is_on_it), &sent, count);
                if let Some((then, place)) = self.other
                    && pressed - then <= STOOD.min(DOUBLE_CLICK)
                    && last.is_some_and(|it| it.contains(place))
                {
                    assert!(sent.is_empty(), "it was one more press of what lay there");
                }
                self.other = (!is_on).then_some((pressed, at));
                if !is_on {
                    self.beside = pressed;
                }
            }
            Step::PressesBeside(down) => {
                let at = Point::new(50.0, down);
                let events = vec![
                    Event::Down {
                        at,
                        touch: false,
                        shift: false,
                    },
                    Event::Up(at),
                ];
                // A press is on what the last frame showed there.
                let last = self.frames.last().and_then(|it| it.does.and(self.shown));
                let is_on_it = last.is_some_and(|it| it.contains(at));
                if !is_on_it {
                    sent = self.frame(short, 0.0, events);
                    self.other = Some((self.time, at));
                    self.beside = self.time;
                }
            }
            Step::Types(key) => {
                if self.own.focus() != Some(&ASK) {
                    self.frame(short, 0.0, vec![Event::Tab { back: false }]);
                }
                let is_there = self.own.focus() == Some(&ASK);
                let found = self.frames.len();
                let sent = self.frame(short, 0.0, vec![Event::Key(Press::from(key))]);
                self.holds((found, false), &sent, count);
                count.keys += usize::from(is_there && !sent.is_empty());
            }
        }
        assert!(sent.is_empty(), "{sent:?} was sent by no press");
    }
}

#[derive(Debug, Default)]
struct Count {
    sent: usize,
    kept: usize,
    keys: usize,
}

/// Knuth's generator, by which a seed gives the same steps on every machine.
struct Random(u64);

impl Random {
    fn below(&mut self, most: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % most
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len() as u64) as usize]
    }

    fn step(&mut self) -> Step {
        let by = [-300.0, -30.0, -2.0, 0.6, 2.0, 30.0, 300.0];
        match self.below(22) {
            0..=5 => Step::Waits(self.one_of(&[0.016, 0.1, 0.24, 0.49, 0.51, 0.6])),
            6 => Step::Moves(self.one_of(&by)),
            7 => Step::Scrolls(self.one_of(&by)),
            8 => Step::ScrollsAndMoves(self.one_of(&by), self.one_of(&by)),
            9 => Step::Means,
            10 => Step::Renews,
            11 => Step::Goes,
            12 => Step::Covers {
                lies_on_it: self.below(2) == 0,
            },
            13 => Step::Ends(self.one_of(&[VIEW, 110.0, 60.0])),
            14..=17 => Step::Presses {
                is_finger: self.below(2) == 0,
                lasts: self.one_of(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.45]),
            },
            18 | 19 => Step::PressesBeside(self.one_of(&[90.0, 120.0, 150.0])),
            _ => Step::Types(self.one_of(&[Key::Enter, Key::Space])),
        }
    }
}

/// Whatever comes before a press, in whatever order, it does what the button has said it does, there, for half a second, or
/// nothing; and where the button has, the press counts. Whoever changed what it does, the person themself too, the half
/// second begins anew: the program says that by the button's meaning.
#[test]
fn a_press_counts_once_what_it_does_has_stood_there_for_half_a_second() {
    walk(0..10_000);
}

mod stress {
    /// The orders that 10,000 walks don't come to. Seeds 21,043, 45,012 and 51,699 each showed that the model said the rule wrongly.
    #[test]
    fn a_press_counts_once_it_has_stood_in_rarer_orders() {
        super::walk(10_000..1_000_000);
    }
}

fn walk(seeds: std::ops::Range<u64>) {
    let mut count = Count::default();
    for seed in seeds {
        let mut random = Random(seed);
        let steps: Vec<Step> = (0..40).map(|_| random.step()).collect();
        let run = std::panic::AssertUnwindSafe(|| {
            let (mut world, mut count) = (World::new(), Count::default());
            for (at, step) in steps.iter().enumerate() {
                let done = std::panic::AssertUnwindSafe(|| world.take(*step, &mut count));
                if let Err(why) = std::panic::catch_unwind(done) {
                    eprintln!("seed {seed}, step {at}:");
                    steps[..=at].iter().for_each(|it| eprintln!("  {it:?}"));
                    let last = world.frames.len().saturating_sub(12);
                    world.frames[last..]
                        .iter()
                        .for_each(|it| eprintln!("  {it:?}"));
                    std::panic::resume_unwind(why);
                }
            }
            count
        });
        let own = run.0();
        count.sent += own.sent;
        count.kept += own.kept;
        count.keys += own.keys;
    }
    assert!(
        count.sent > 1_000 && count.kept > 1_000 && count.keys > 100,
        "{count:?}"
    );
}

/// Goes through these steps, and says how many of its presses were for something.
fn sent(steps: &[Step]) -> usize {
    let (mut world, mut count) = (World::new(), Count::default());
    steps.iter().for_each(|it| world.take(*it, &mut count));
    count.sent
}

const PRESS: Step = Step::Presses {
    is_finger: false,
    lasts: 0.0,
};

/// The person chooses on one call, and by that the button of the other comes to send them both. The walk of `decisions::joining`
/// found it, with its seed 19: a press sent both 0.05 seconds after the button first said so.
#[test]
fn the_person_s_own_choice_on_another_begins_the_half_second_anew() {
    let chosen = [Step::Waits(0.6), Step::Means, Step::Waits(0.05), PRESS];
    assert_eq!(sent(&chosen), 0);
    assert_eq!(sent(&[&chosen[..], &[Step::Waits(0.6), PRESS]].concat()), 1);
}

/// They press before the button shows and hold that for a while. The next press is no second one of that by the time that they
/// let go: the button has stood for half a second since it went down. Seed 2864 found it, where a double click may take 0.5 seconds.
#[test]
fn a_press_that_was_held_takes_no_time_from_the_next_as_it_ends() {
    let held = Step::Presses {
        is_finger: false,
        lasts: 0.45,
    };
    assert_eq!(sent(&[held, Step::Waits(0.1), PRESS]), 1);
}

/// It moves by less than what counts as a move between two frames, and by 24 points in its half second.
#[test]
fn what_moves_a_little_in_each_frame_has_moved() {
    let mut steps = vec![Step::Waits(0.6)];
    for _ in 0..40 {
        steps.extend([Step::Moves(0.6), Step::Waits(0.016)]);
    }
    steps.push(PRESS);
    assert_eq!(sent(&steps), 0);
    steps.extend([Step::Waits(0.6), PRESS]);
    assert_eq!(sent(&steps), 1);
}
