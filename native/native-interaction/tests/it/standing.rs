//! What can't be taken back takes no press until it has stood for half a second: in any order of what a program, a window and
//! a person may do before one, by values alone.
//!
//! What an accessibility tool asks for isn't in it: a tool names the control that it means, so the half second doesn't hold it, which
//! was decided with the rule (A28 in `context/questions.md`), and `a_tool_names_what_it_means` in `native-components` has it.
//!
//! [`DOUBLE_CLICK`] is another on macOS and Windows than on Linux. With theirs set on Linux every other test of both workspaces passed on
//! 2026-12-28, so only this property rests on it.
//!
//! [`may_act`] says the rule from the frames that were shown, all of them, and knows nothing of how the crate keeps count.

use native_interaction::{Drawn, Effect, Interaction, Next, Page, Part, RING, Room, Wrote};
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
    /// It goes this much further at once, by a key that they press or to what they went to by Tab.
    Jumps(f32),
    /// Both, in one frame.
    ScrollsAndMoves(f32, f32),
    /// The button comes to do something else, of whoever's doing.
    Means,
    /// What the button is in is another of the same name, as after a navigation.
    Renews,
    /// The button goes, or comes back.
    Goes,
    /// A dialog covers it from now on, or no longer, and lies on it or not.
    Covers {
        lies_on_it: bool,
    },
    /// The view ends here from now on.
    Ends(f32),
    /// The person presses where the button was shown last, and lets go in the same frame, or this much later.
    Presses {
        is_finger: bool,
        lasts: f64,
    },
    /// They do that twice, in one frame or this much later.
    PressesTwice {
        is_finger: bool,
        after: Option<f64>,
    },
    /// They hold it, and let go once the button does something else, or is another of its name, or has moved from under them or not,
    /// and has been shown so for this long.
    Holds {
        is_finger: bool,
        does: Does,
        shows: f64,
    },
    /// They press this far down the window, and nothing of that is the button.
    PressesBeside(f32),
    /// They press a key that the button hears once the focus is there, which Tab takes there first; or press it twice in a frame.
    Types(Key),
    TypesTwice(Key),
    /// They do all of this before the next frame, in this order, where the other button does something to this one.
    Together {
        acts: [Act; 5],
        does: Does,
    },
}

/// One thing that a person does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Nothing,
    Tabs {
        back: bool,
    },
    Types(Key),
    /// A press where the button was shown last, or on the other one.
    Clicks {
        is_finger: bool,
        is_other: bool,
    },
}

/// What comes of the other button, while the events of the frame go on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Nothing,
    Means,
    Renews,
    Goes,
    Covers,
    Moves(f32),
    /// The program sends the focus to the button.
    Leads,
}

/// A frame as it was shown.
#[derive(Clone, Copy, Debug)]
struct Shown {
    time: f64,
    /// Where the button would be if the person had never scrolled.
    stands: f32,
    /// What it does, and which it is: none where it isn't there, or is covered.
    does: Option<(u64, u64)>,
    /// What of it is in view, how high that is, and whether the person scrolled in this frame and watched it come.
    part: Option<Rect>,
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

/// How long a frame lasts here.
const SHORT: f64 = 0.016;

/// A press of the pointer, and what it found.
struct Aim {
    at: Point,
    /// When it goes down. A double click takes its time from there, as in the code, in Windows, GTK and Qt, and not from when they
    /// let go.
    time: f64,
    /// How many frames had been shown.
    found: usize,
    /// What of the button the last of them had in view.
    part: Option<Rect>,
    /// Whether the button is as that showed it, in a view that nothing makes lower.
    is_as_shown: bool,
    is_in_view: bool,
}

impl Aim {
    fn is_on(&self) -> bool {
        self.part.is_some_and(|it| it.contains(self.at))
    }

    /// Its button going down, and up.
    fn events(&self, is_finger: bool) -> (Event, Event) {
        let down = Event::Down {
            at: self.at,
            touch: is_finger,
            shift: false,
        };
        (down, Event::Up(self.at))
    }
}

struct World {
    own: Interaction<&'static str>,
    time: f64,
    /// Where the button is, and where the person has scrolled to.
    stands: f32,
    scrolled: f32,
    does: (u64, u64),
    /// Whether it does something else once it was pressed, as an Approve that takes its choice back then.
    turns: bool,
    /// What the other button does, while a step says so.
    other_does: Does,
    /// Whether what the person moves in this frame jumps.
    jumps: bool,
    is_there: bool,
    is_covered: bool,
    is_under: bool,
    end: f32,
    frames: Vec<Shown>,
    /// When the last press was, and where, if it was on something else.
    other: Option<(f64, Point)>,
    /// Every press on something else.
    beside: Vec<(f64, Point)>,
}

impl World {
    fn new(turns: bool) -> Self {
        Self {
            own: Interaction::default(),
            time: 10.0,
            stands: 100.0,
            scrolled: 0.0,
            does: (1, 1),
            turns,
            other_does: Does::Nothing,
            jumps: false,
            is_there: true,
            is_covered: false,
            is_under: false,
            end: VIEW,
            frames: Vec::new(),
            other: None,
            beside: Vec::new(),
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
        let mut asked = Vec::new();
        let rested = loop {
            changed = match changed.next(self.page(), std::mem::take(&mut asked)) {
                Next::Landed(_, round) | Next::Focus(round) => round,
                Next::Command(command, round) => {
                    sent.push(command);
                    if command == (0, 0) {
                        asked.extend(self.press_other());
                    }
                    self.does.0 += u64::from(self.turns && command != (0, 0));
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
                jumped: self.jumps,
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
        let does = (self.is_there && !self.is_covered).then_some(self.does);
        self.frames.push(Shown {
            time: self.time,
            stands: self.stands,
            does,
            part: does.and(Some(shown)),
            shows: shown.height().max(0.0),
            is_scrolled: by_hand != 0.0 && !self.jumps,
        });
        sent.retain(|it| *it != (0, 0));
        sent
    }

    /// Does what the other button does, and gives what the program asks for by that.
    fn press_other(&mut self) -> Option<Effect<&'static str>> {
        match self.other_does {
            Does::Nothing => {}
            Does::Means => self.does.0 += 1,
            Does::Renews => self.does.1 += 1,
            Does::Goes => self.is_there = !self.is_there,
            Does::Covers => {
                self.is_covered = !self.is_covered;
                // What lies there is the dialog's own, which is drawn while it is open and in no frame after.
                self.is_under = false;
            }
            Does::Moves(by) => self.stands += by,
            Does::Leads => return Some(Effect::Focus(ASK)),
        }
        None
    }

    /// A press where the button would be now.
    fn aim(&self) -> Aim {
        let last = self.frames.last();
        Aim {
            at: self.place().center(),
            time: self.time + SHORT,
            found: self.frames.len(),
            part: last.and_then(|it| it.part),
            // What changed since the last frame came before the press too, and nobody has seen it yet.
            is_as_shown: last.is_some_and(|it| {
                it.does == (self.is_there && !self.is_covered).then_some(self.does)
                    && it.stands == self.stands
            }),
            is_in_view: self.end == VIEW,
        }
    }

    /// Whether a press that was aimed so may be for the button by the rule, and whether it has to be.
    fn rule(&self, aim: &Aim) -> (bool, bool) {
        let frames = &self.frames[..aim.found];
        let last = frames.last().and_then(|it| it.does);
        let (may, must) = last.map_or((false, false), |it| may_act(frames, it));
        let is_in_view = aim.is_in_view && aim.at.y > 0.0 && aim.at.y < VIEW;
        // A press on something else where the button came to show since is the first of a double click, or was meant for that.
        let is_second = frames.last().is_some_and(|last| {
            let is_late = |then: f64| last.time - then < STOOD + 0.001;
            let shows = |then: f64, at| {
                let since = frames.iter().rev().take_while(|it| it.time >= then);
                since.filter_map(|it| it.part).any(|it| it.contains(at))
            };
            let mut beside = self.beside.iter().rev().take_while(|it| is_late(it.0));
            beside.any(|(then, at)| shows(*then, *at))
        });
        (may, must && aim.is_as_shown && is_in_view && !is_second)
    }

    /// Notes what a press was on.
    fn went(&mut self, aim: &Aim) {
        self.other = (!aim.is_on()).then_some((aim.time, aim.at));
        self.beside.extend(self.other);
    }

    /// Holds one press, or two in a frame, to the rule by what came of it.
    fn took(&mut self, aim: &Aim, sent: Vec<(u64, u64)>, count: &mut Count) {
        let last = self.frames[..aim.found].last().and_then(|it| it.does);
        let (may, must) = self.rule(aim);
        let most = if self.turns { 1 } else { 2 };
        assert!(sent.len() <= most, "a button that had turned sent {sent:?}");
        for it in &sent {
            assert_eq!(Some(*it), last, "it did what the button hadn't said");
        }
        assert!(may || sent.is_empty(), "it was sent before its time");
        assert!(
            !must || !sent.is_empty(),
            "a press that had to count sent nothing"
        );
        if let Some((then, place)) = self.other
            && aim.time - then <= STOOD.min(DOUBLE_CLICK)
            && aim.part.is_some_and(|it| it.contains(place))
        {
            assert!(sent.is_empty(), "it was one more press of what lay there");
        }
        self.went(aim);
        count.sent += sent.len();
        count.kept += usize::from(sent.is_empty());
    }

    fn press(&mut self, is_finger: bool, lasts: f64, count: &mut Count) {
        let aim = self.aim();
        let (down, up) = aim.events(is_finger);
        let sent = if lasts > 0.0 {
            let mut sent = self.frame(SHORT, 0.0, vec![down]);
            sent.extend(self.frame(lasts, 0.0, vec![up]));
            sent
        } else {
            self.frame(SHORT, 0.0, vec![down, up])
        };
        assert!(sent.len() <= 1, "one press sent {sent:?}");
        self.took(&aim, sent, count);
    }

    /// Presses these keys in one frame, on the button.
    fn types(&mut self, keys: Vec<Key>, count: &mut Count) {
        if self.own.focus() != Some(&ASK) {
            self.frame(SHORT, 0.0, vec![Event::Tab { back: false }]);
        }
        let frames = &self.frames;
        let last = frames.last().and_then(|it| it.does);
        let (may, _) = last.map_or((false, false), |it| may_act(frames, it));
        // A point of it may be missing, or what a ring takes of a view that is lower than it is.
        let shows = frames.last().map_or(0.0, |it| it.shows);
        let is_whole = shows > HIGH.min(self.end - 2.0 * RING) - 1.1;
        let most = if self.turns { 1 } else { keys.len() };
        let keys = keys.into_iter().map(|it| Event::Key(Press::from(it)));
        let sent = self.frame(SHORT, 0.0, keys.collect());
        for it in &sent {
            assert_eq!(Some(*it), last, "a key did what the button hadn't said");
        }
        assert!(may || sent.is_empty(), "a key sent it before its time");
        assert!(
            is_whole || sent.is_empty(),
            "a key sent it with {shows} of it in view"
        );
        assert!(sent.len() <= most, "{most} keys sent {sent:?}");
        count.keys += sent.len();
    }

    /// Does all of this before one frame. What the button does by any of it, it had said for long enough before, and by a key alone it
    /// was also in view.
    fn together(&mut self, acts: [Act; 5], does: Does, count: &mut Count) {
        let own = self.aim();
        let other = Aim {
            at: Point::new(50.0, 520.0),
            ..self.aim()
        };
        let (mut events, mut keys, mut clicks) = (Vec::new(), 0, 0);
        // Whether the program sent the focus to the button by what was pressed last. No key is for it then until they go there.
        let mut is_led = false;
        for act in acts {
            match act {
                Act::Nothing => {}
                Act::Tabs { back } => {
                    is_led = false;
                    events.push(Event::Tab { back });
                }
                Act::Types(key) => {
                    keys += usize::from(!is_led);
                    count.led += usize::from(is_led);
                    events.push(Event::Key(Press::from(key)));
                }
                Act::Clicks {
                    is_finger,
                    is_other,
                } => {
                    let aim = if is_other { &other } else { &own };
                    clicks += usize::from(!is_other && own.is_on());
                    // What lies on the button is the other one, which isn't at its own place then.
                    is_led = is_other && does == Does::Leads && !self.is_under;
                    let (down, up) = aim.events(is_finger);
                    events.extend([down, up]);
                }
            }
        }
        let last = self.frames.last().copied();
        let does_now = last.and_then(|it| it.does);
        let may = does_now.is_some_and(|it| may_act(&self.frames, it).0);
        let shows = last.map_or(0.0, |it| it.shows);
        self.other_does = does;
        let sent = self.frame(SHORT, 0.0, events);
        self.other_does = Does::Nothing;
        for it in &sent {
            assert_eq!(Some(*it), does_now, "it did what the button hadn't said");
        }
        assert!(may || sent.is_empty(), "it was sent before its time");
        let is_whole = shows > HIGH - 1.1;
        // What was sent doesn't say by which key, so one that should have sent and didn't would hide a led one that did. The tests of
        // where the focus falls in `native-components` hold a led key by itself.
        assert!(
            sent.len() <= clicks + if is_whole { keys } else { 0 },
            "a key sent it that wasn't for it, with {shows} of it in view: {sent:?} by {clicks} clicks and {keys} keys"
        );
        for act in acts {
            if let Act::Clicks { is_other, .. } = act {
                self.went(if is_other { &other } else { &own });
            }
        }
        count.together += sent.len();
    }

    fn take(&mut self, step: Step, count: &mut Count) {
        let mut sent = Vec::new();
        match step {
            Step::Waits(by) => sent = self.frame(by, 0.0, Vec::new()),
            Step::Moves(by) => self.stands += by,
            Step::Scrolls(by) => {
                self.scrolled += by;
                sent = self.frame(SHORT, by, Vec::new());
            }
            Step::Jumps(by) => {
                self.scrolled += by;
                self.jumps = true;
                sent = self.frame(SHORT, by, Vec::new());
                self.jumps = false;
            }
            Step::ScrollsAndMoves(by, moved) => {
                self.scrolled += by;
                self.stands += moved;
                sent = self.frame(SHORT, by, Vec::new());
            }
            Step::Means => self.does.0 += 1,
            Step::Renews => self.does.1 += 1,
            Step::Goes => self.is_there = !self.is_there,
            Step::Covers { lies_on_it } => {
                self.is_covered = !self.is_covered;
                self.is_under = self.is_covered && lies_on_it;
            }
            Step::Ends(at) => self.end = at,
            Step::Presses { is_finger, lasts } => self.press(is_finger, lasts, count),
            Step::PressesTwice {
                is_finger,
                after: Some(after),
            } => {
                self.press(is_finger, 0.0, count);
                if after > 0.0 {
                    sent = self.frame(after, 0.0, Vec::new());
                }
                self.press(is_finger, 0.0, count);
            }
            Step::PressesTwice {
                is_finger,
                after: None,
            } => {
                let aim = self.aim();
                let (down, up) = aim.events(is_finger);
                let events = vec![down.clone(), up.clone(), down, up];
                let sent = self.frame(SHORT, 0.0, events);
                assert!(sent.len() <= 2, "two presses sent {sent:?}");
                self.took(&aim, sent, count);
            }
            Step::Holds {
                is_finger,
                does,
                shows,
            } => {
                let aim = self.aim();
                let (down, up) = aim.events(is_finger);
                sent = self.frame(SHORT, 0.0, vec![down]);
                let is_same = matches!(does, Does::Moves(_));
                match does {
                    Does::Moves(by) => self.stands += by,
                    Does::Renews => self.does.1 += 1,
                    _ => self.does.0 += 1,
                }
                if shows > 0.0 {
                    sent.extend(self.frame(shows, 0.0, Vec::new()));
                }
                let last = self.frames.last().and_then(|it| it.does);
                let shown = self.frames.last().and_then(|it| it.part);
                let is_under = shown.is_some_and(|it| it.contains(aim.at));
                let mut ends = self.frame(SHORT, 0.0, vec![up]);
                if is_same && is_under && self.rule(&aim).0 && ends.len() == 1 {
                    // It is the one that they pressed, which had stood there as they did, and is under their hand still.
                    count.moved += 1;
                    ends.retain(|it| Some(*it) != last);
                }
                // Else what they pressed is no more, however long the other has stood there by now, or it went from under them.
                sent.extend(ends);
                self.went(&aim);
                count.held += usize::from(self.rule(&aim).0);
            }
            Step::PressesBeside(down) => {
                let at = Point::new(50.0, down);
                let aim = Aim { at, ..self.aim() };
                // A press is on what the last frame showed there.
                if !aim.is_on() {
                    let (down, up) = aim.events(false);
                    sent = self.frame(SHORT, 0.0, vec![down, up]);
                    self.went(&aim);
                }
            }
            Step::Types(key) => self.types(vec![key], count),
            Step::TypesTwice(key) => self.types(vec![key; 2], count),
            Step::Together { acts, does } => self.together(acts, does, count),
        }
        assert!(sent.is_empty(), "{sent:?} was sent by no press");
    }
}

#[derive(Debug, Default)]
struct Count {
    sent: usize,
    kept: usize,
    keys: usize,
    /// Those that would have counted, and were held until the button was another.
    held: usize,
    /// Those that counted in a frame with more than them.
    together: usize,
    /// The keys that came right after the program had sent the focus to the button.
    led: usize,
    /// The presses that counted though the button moved under them.
    moved: usize,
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

    fn act(&mut self) -> Act {
        match self.below(8) {
            0 | 1 => Act::Nothing,
            2 | 3 => Act::Tabs {
                back: self.below(2) == 0,
            },
            4 | 5 => Act::Types(self.one_of(&[Key::Enter, Key::Space])),
            _ => Act::Clicks {
                is_finger: self.below(2) == 0,
                is_other: self.below(2) == 0,
            },
        }
    }

    fn step(&mut self) -> Step {
        let by = [-300.0, -30.0, -2.0, 0.6, 2.0, 30.0, 300.0];
        match self.below(33) {
            0..=5 => Step::Waits(self.one_of(&[0.016, 0.1, 0.24, 0.49, 0.51, 0.6])),
            6 => Step::Moves(self.one_of(&by)),
            7 => Step::Scrolls(self.one_of(&by)),
            8 => Step::ScrollsAndMoves(self.one_of(&by), self.one_of(&by)),
            32 => Step::Jumps(self.one_of(&by)),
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
            20 | 21 => Step::Types(self.one_of(&[Key::Enter, Key::Space])),
            22 => Step::TypesTwice(self.one_of(&[Key::Enter, Key::Space])),
            23 | 24 => Step::PressesTwice {
                is_finger: self.below(2) == 0,
                after: self.one_of(&[None, None, Some(0.0), Some(0.1), Some(0.51)]),
            },
            25..=28 => Step::Together {
                acts: [(); 5].map(|()| self.act()),
                does: self.one_of(&[
                    Does::Nothing,
                    Does::Means,
                    Does::Renews,
                    Does::Goes,
                    Does::Covers,
                    Does::Moves(30.0),
                    Does::Leads,
                ]),
            },
            _ => Step::Holds {
                is_finger: self.below(2) == 0,
                does: self.one_of(&[
                    Does::Means,
                    Does::Means,
                    Does::Renews,
                    Does::Moves(15.0),
                    Does::Moves(-15.0),
                    Does::Moves(30.0),
                ]),
                shows: self.one_of(&[0.0, 0.016, 0.6]),
            },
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
    /// The orders that 10,000 walks don't come to. Three of them showed that the model said the rule wrongly, as it was written.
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
            let (mut world, mut count) = (World::new(seed % 2 == 0), Count::default());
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
        count.held += own.held;
        count.together += own.together;
        count.led += own.led;
        count.moved += own.moved;
    }
    assert!(
        count.sent > 1_000 && count.kept > 1_000 && count.keys > 100 && count.held > 1_000,
        "{count:?}"
    );
    assert!(
        count.together > 1_000 && count.led > 1_000 && count.moved > 100,
        "{count:?}"
    );
}

/// Goes through these steps, and says how many of its presses were for something.
fn sent(steps: &[Step]) -> usize {
    let (mut world, mut count) = (World::new(false), Count::default());
    steps.iter().for_each(|it| world.take(*it, &mut count));
    count.sent + count.keys + count.together
}

/// The button shows, and stands for more than its half second.
const STANDS: [Step; 2] = [Step::Waits(SHORT), Step::Waits(0.6)];

const PRESS: Step = Step::Presses {
    is_finger: false,
    lasts: 0.0,
};

/// The person chooses on one call, and by that the button of the other comes to send them both. The walk of `decisions::joining`
/// found it, with its seed 19: a press sent both 0.05 seconds after the button first said so.
#[test]
fn the_person_s_own_choice_on_another_begins_the_half_second_anew() {
    let chosen = [&STANDS[..], &[Step::Means, Step::Waits(0.05), PRESS]].concat();
    assert_eq!(sent(&chosen), 0);
    assert_eq!(sent(&[&chosen[..], &[Step::Waits(0.6), PRESS]].concat()), 1);
}

/// These, and then nothing, before one frame.
fn together<const N: usize>(acts: [Act; N], does: Does) -> Step {
    let mut all = [Act::Nothing; 5];
    all[..N].copy_from_slice(&acts);
    Step::Together { acts: all, does }
}

const ON_OTHER: Act = Act::Clicks {
    is_finger: false,
    is_other: true,
};
const TAB_BACK: Act = Act::Tabs { back: true };

/// One frame takes long, and a person who knows the way goes to the button and presses it before the next, by keys alone. It counts
/// where the button was in view, and not where a wheel had taken it away.
#[test]
fn a_key_after_a_tab_in_one_frame_sends_only_what_was_in_view() {
    let goes = together([TAB_BACK, Act::Types(Key::Space)], Does::Nothing);
    for (by, expected) in [(0.0, 1), (300.0, 0)] {
        let first = [together([ON_OTHER], Does::Nothing), Step::Scrolls(by)];
        let steps = [&STANDS[..], &first, &[Step::Waits(0.6), goes]].concat();
        assert_eq!(sent(&steps), expected, "scrolled by {by}");
    }
}

/// They choose on another call, go back to the button and press it, all before a frame shows what it does by now.
#[test]
fn a_key_sends_nothing_that_the_button_came_to_do_in_the_same_frame() {
    for (does, expected) in [(Does::Nothing, 1), (Does::Means, 0), (Does::Renews, 0)] {
        let goes = together([ON_OTHER, TAB_BACK, Act::Types(Key::Enter)], does);
        let steps = [&STANDS[..], &[goes]].concat();
        assert_eq!(sent(&steps), expected, "{does:?}");
    }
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

/// They press something elsewhere, and right after that the button, which nothing holds for it.
#[test]
fn a_press_elsewhere_holds_no_button_that_has_stood_long_enough() {
    let elsewhere = [Step::PressesBeside(300.0), Step::Waits(0.1), PRESS];
    assert_eq!(sent(&[&STANDS[..], &elsewhere].concat()), 1);
}

/// It jumps as the person presses a key, into view or in it, and the press comes right after. What was in view already keeps its time.
#[test]
fn what_jumps_into_view_begins_its_half_second_then() {
    for (from, by, expected) in [(300.0, -300.0, 0), (0.0, -30.0, 1), (30.0, -30.0, 1)] {
        let there = [Step::Scrolls(from), Step::Waits(0.6), Step::Jumps(by)];
        let steps = [&STANDS[..], &there, &[PRESS]].concat();
        assert_eq!(sent(&steps), expected, "from {from} by {by}");
        let steps = [&steps[..], &[Step::Waits(0.6), PRESS]].concat();
        assert_eq!(sent(&steps), expected + 1, "from {from} by {by}");
    }
}

/// It moves in one frame, and the press comes right after.
#[test]
fn what_moves_by_more_than_a_point_has_moved() {
    for (by, expected) in [(1.2, 0), (-1.2, 0), (0.6, 1), (-0.6, 1)] {
        let moved = [Step::Moves(by), Step::Waits(SHORT), PRESS];
        assert_eq!(sent(&[&STANDS[..], &moved].concat()), expected, "{by}");
    }
}

/// It moves by less than what counts as a move between two frames, and by 24 points in its half second.
#[test]
fn what_moves_a_little_in_each_frame_has_moved() {
    let mut steps = STANDS.to_vec();
    for _ in 0..40 {
        steps.extend([Step::Moves(0.6), Step::Waits(0.016)]);
    }
    steps.push(PRESS);
    assert_eq!(sent(&steps), 0);
    steps.extend([Step::Waits(0.6), PRESS]);
    assert_eq!(sent(&steps), 1);
}
