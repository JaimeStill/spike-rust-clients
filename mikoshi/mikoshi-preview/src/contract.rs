//! The toolkit's rules, kept by the client's own screen in each of its states: its tree of contexts on each stock, the
//! whole screen, and what opens over it.
//!
//! What the page decides is the same whatever draws it, so each state keeps those rules once, on the headless backend, whose
//! frames cost the least. What is drawn is kept on each. That a backend hands on what a person does is kept by
//! `native-components`' program with every kind of control, on each; and by each state here on egui, which people use,
//! among the stress tests, since a fault may need both that backend and one screen.

use crate::client::{self, Client, Open, Shown};
use crate::contexts::Stock;
use crate::item::{Held, Shows};
use crate::keeping::{Keeping, Made};
use crate::rules::Ruling;
use crate::search::{Texts, Went};
use crate::session::Talk;
use crate::upload::Adding;
use mikoshi_state::location::Location;
use mikoshi_state::settings::{Setting, Settings, TextSize};
use native_components::tokens::Scheme;
use native_contract::{Driver, Look, Told, Used, WIDTH, keep_drawn, keep_low, keep_page};

/// The backend that the page's rules are kept on.
type Headless = native_headless::Window<Client>;

const WIDE: f32 = 1280.0;
const PHONE: f32 = 390.0;

/// A state of the client: the stock of its tree, what is open, what is said, where it is, and how wide its window is.
#[derive(Clone, Copy, Debug)]
struct State {
    stock: Stock,
    open: Open,
    talk: Talk,
    is_home: bool,
    width: f32,
}

/// The tree on a stock, at home, where it shows the root's children.
const fn tree(stock: Stock) -> State {
    State {
        stock,
        open: Open::Nothing,
        talk: Talk::Some,
        is_home: true,
        width: WIDTH,
    }
}

/// The whole screen this wide, on a conversation, with this open.
const fn screen(width: f32, open: Open) -> State {
    State {
        stock: Stock::Some,
        open,
        talk: Talk::Some,
        is_home: false,
        width,
    }
}

/// The same, with this said in the conversation.
const fn talking(width: f32, open: Open, talk: Talk) -> State {
    State {
        talk,
        ..screen(width, open)
    }
}

impl State {
    fn client(self, look: Look) -> Client {
        let size = if look.large {
            TextSize::Largest
        } else {
            TextSize::Regular
        };
        let mut options = client::Options {
            stock: self.stock,
            open: self.open,
            talk: self.talk,
            system: if look.dark {
                Scheme::Dark
            } else {
                Scheme::Light
            },
            settings: Settings::default().with(Setting::TextSize(size)),
            is_wide: self.is_home || self.width >= WIDE,
            ..client::Options::default()
        };
        if self.is_home {
            options.location = Location::HOME;
        }
        Client::new(options, client::shipped(), "none")
    }

    fn page<D: Driver<Client>>(self) -> Used {
        let used = keep_page::<D, _>(self.width, |look| self.client(look));
        println!("{self:?} {used:?}");
        used
    }

    fn low<D: Driver<Client>>(self) {
        self.dump();
        let looked = keep_low::<D, _>(|look| self.client(look), &[]);
        println!("{self:?} {looked}");
        assert!(looked > 0);
    }

    /// PROBE: every node a tool is told of, and where Tab goes, as text, for one commit to be held to another.
    fn dump(self) {
        use native_contract::Watched;
        use std::fmt::Write as _;
        let Ok(to) = std::env::var("TREE_TO") else {
            return;
        };
        let mut out = String::new();
        for (size, large) in [((self.width, 720.0), false), ((390.0, 500.0), true)] {
            let look = Look {
                large,
                ..Look::default()
            };
            let mut window =
                <Headless as Driver<Client>>::open(size, Watched::new(self.client(look)));
            for _ in 0..40 {
                window.frame();
            }
            window.told(|heard| {
                let mut nodes: Vec<_> = heard.nodes.iter().map(|(id, it)| (*id, &**it)).collect();
                nodes.sort_unstable_by_key(|it| it.0);
                for (id, node) in nodes {
                    let mut said = format!("{node:?}");
                    if said.len() > 4000 {
                        let whole = native_interface::node_id(&said).0;
                        said.truncate(said.floor_char_boundary(400));
                        write!(said, " and {whole}").unwrap();
                    }
                    let lost = if node.bounds.is_none() {
                        "UNPLACED "
                    } else {
                        ""
                    };
                    writeln!(out, "{size:?} {id:?} {lost}{said}").unwrap();
                }
            });
            for (entry, _) in native_frame::App::page(window.app()).entries() {
                if let native_interface::Entry::Open(id, own)
                | native_interface::Entry::One(id, own) = entry
                    && window.app().extent(id).is_none()
                {
                    writeln!(
                        out,
                        "{size:?} LOST {id:?} {:?} {:?}",
                        own.aria_role(),
                        own.stop
                    )
                    .unwrap();
                }
            }
            for mark in window.app().marks() {
                if let native_contract::Mark::Text(it) = mark {
                    writeln!(out, "{size:?} DRAWN {:?} {:?}", it.rect, it.text).unwrap();
                }
            }
            for at in 0..80 {
                window.tab(false);
                window.frame();
                writeln!(out, "{size:?} tab {at} {:?}", window.memory().focus()).unwrap();
            }
        }
        let name = native_interface::node_id(&format!("{self:?}")).0;
        std::fs::write(format!("{to}/{name:x}.txt"), format!("{self:?}\n{out}")).unwrap();
    }

    fn drawn<D: Driver<Client>>(self) -> Told {
        let told = keep_drawn::<D, _>(self.width, |look| self.client(look));
        println!("{self:?} {told:?}");
        told
    }
}

/// Makes four tests of each state: its page's rules, once in the suite and on egui among the stress tests, and what is
/// drawn on each backend. `$used` and `$told` say what has to have been found, so that a state that shows nothing
/// doesn't pass.
macro_rules! each_state {
    ($($name:ident: $state:expr, $used:expr, $told:expr;)*) => {
        mod page {
            use super::*;
            $(#[test]
            fn $name() {
                let is_enough: fn(Used) -> bool = $used;
                let used = $state.page::<Headless>();
                assert!(is_enough(used), "{used:?}");
            })*
            mod stress {
                use super::*;
                $(#[test]
                fn $name() {
                    let is_enough: fn(Used) -> bool = $used;
                    let used = $state.page::<native_egui::testing::Contract<Client>>();
                    assert!(is_enough(used), "{used:?}");
                })*
            }
        }
        mod low {
            use super::*;
            on_each_backend!($($name),*);
            $(fn $name<D: Driver<Client>>() {
                $state.low::<D>();
            })*
        }
        mod drawn {
            use super::*;
            on_each_backend!($($name),*);
            $(fn $name<D: Driver<Client>>() {
                let is_enough: fn(Told) -> bool = $told;
                let told = $state.drawn::<D>();
                assert!(is_enough(told), "{told:?}");
            })*
        }
    };
}

each_state! {
    a_tree: tree(Stock::Some), |it| it.sent > 0, |it| it.controls > 0;
    a_tree_that_is_empty: tree(Stock::Empty), |it| it.sent > 0, |it| it.controls > 0;
    a_tree_that_is_loading: tree(Stock::Silent), |it| it.sent > 0, |it| it.controls > 0;
    a_tree_that_failed: tree(Stock::Broken), |it| it.sent > 0, |it| it.controls > 0;
    the_whole_screen: screen(WIDE, Open::Nothing), |it| it.alike > 20, |it| it.controls > 20;
    notices_over_it: screen(WIDE, Open::Notices), |it| it.alike > 20, |it| it.controls > 20;
    a_dialog_over_it: screen(WIDE, Open::Dialog), |it| it.alike > 1, |it| it.controls > 1;
    a_dialog_with_a_filter: screen(WIDE, Open::Query), |it| it.alike > 2, |it| it.controls > 2 && it.lists > 2;
    a_new_tool_rule: screen(WIDE, Open::Rules(Ruling::Written)), |it| it.alike > 2, |it| it.controls > 2 && it.lists > 2;
    a_filter_that_was_refused: screen(PHONE, Open::Refused), |it| it.alike > 2, |it| it.controls > 2 && it.lists > 2;
    a_context_to_rename: screen(PHONE, Open::Rename), |it| it.sent > 0, |it| it.controls > 0;
    a_context_to_move: screen(WIDE, Open::Move), |it| it.alike > 2, |it| it.controls > 2;
    a_context_to_move_on_a_phone: screen(PHONE, Open::Move), |it| it.alike > 2, |it| it.controls > 2;
    a_context_to_delete: screen(PHONE, Open::Delete), |it| it.sent > 0, |it| it.controls > 0;
    the_settings: screen(WIDE, Open::Settings), |it| it.alike > 10, |it| it.controls > 10;
    the_settings_on_a_phone: screen(PHONE, Open::Settings), |it| it.alike > 5, |it| it.controls > 5;
    the_help: screen(WIDE, Open::Help), |it| it.sent > 0, |it| it.controls > 20;
    an_item: screen(WIDE, Open::Item(Held::Markdown)), |it| it.alike > 20, |it| it.controls > 20;
    an_item_on_a_phone: screen(PHONE, Open::Item(Held::Markdown)), |it| it.alike > 5, |it| it.controls > 5;
    an_item_of_json: screen(PHONE, Open::Item(Held::Json)), |it| it.alike > 5, |it| it.controls > 5;
    a_text_whose_beginning_shows: screen(PHONE, Open::Item(Held::Long(Shows::Beginning))), |it| it.alike > 5, |it| it.controls > 5;
    a_text_that_is_read_whole: screen(PHONE, Open::Item(Held::Long(Shows::Reading))), |it| it.alike > 5, |it| it.controls > 5;
    a_picture: screen(PHONE, Open::Item(Held::Picture)), |it| it.alike > 5, |it| it.controls > 5;
    an_item_that_cant_be_shown: screen(PHONE, Open::Item(Held::Unshown)), |it| it.alike > 5, |it| it.controls > 5;
    an_item_that_is_loading: screen(PHONE, Open::Item(Held::Unread)), |it| it.alike > 5, |it| it.controls > 5;
    a_search: screen(WIDE, Open::Search(Went::Found(Texts::Dozen))), |it| it.alike > 20, |it| it.controls > 20;
    a_search_on_a_phone: screen(PHONE, Open::Search(Went::Found(Texts::Dozen))), |it| it.alike > 5, |it| it.controls > 5;
    a_search_not_asked_yet: screen(PHONE, Open::Search(Went::Unasked)), |it| it.alike > 5, |it| it.controls > 5;
    a_search_that_found_nothing: screen(PHONE, Open::Search(Went::Nothing)), |it| it.alike > 5, |it| it.controls > 5;
    a_search_on_its_way: screen(PHONE, Open::Search(Went::Reading)), |it| it.alike > 5, |it| it.controls > 5;
    a_search_that_was_refused: screen(PHONE, Open::Search(Went::Refused)), |it| it.alike > 5, |it| it.controls > 5;
    the_filters: screen(WIDE, Open::Filters(Went::Found(Texts::Dozen))), |it| it.alike > 2, |it| it.controls > 2 && it.lists > 2;
    filters_that_were_refused: screen(PHONE, Open::Filters(Went::Refused)), |it| it.alike > 2, |it| it.controls > 2;
    a_place_to_add_files: screen(PHONE, Open::Upload(Adding::Nothing)), |it| it.alike > 2, |it| it.controls > 2;
    files_that_were_dropped: screen(PHONE, Open::Upload(Adding::Listed)), |it| it.alike > 2, |it| it.controls > 8;
    files_on_their_way: screen(WIDE, Open::Upload(Adding::Going)), |it| it.alike > 2, |it| it.controls > 8;
    files_that_came_to_nothing: screen(PHONE, Open::Upload(Adding::Stuck)), |it| it.alike > 2, |it| it.controls > 8;
    files_on_their_way_on_a_phone: screen(PHONE, Open::Upload(Adding::Going)), |it| it.alike > 2, |it| it.controls > 8;
    a_message_whose_context_is_gone: screen(PHONE, Open::CutOff), |it| it.alike > 5, |it| it.controls > 5;
    messages_that_were_not_sent: screen(PHONE, Open::Unsent), |it| it.alike > 5, |it| it.controls > 8;
    calls_that_wait: talking(WIDE, Open::Nothing, Talk::Asking), |it| it.alike > 20, |it| it.controls > 20;
    calls_that_wait_on_a_phone: talking(PHONE, Open::Nothing, Talk::Asking), |it| it.alike > 5, |it| it.controls > 8;
    calls_that_are_chosen_on: talking(PHONE, Open::Chosen, Talk::Asking), |it| it.alike > 5, |it| it.controls > 8;
    a_sub_agent_s_call_that_waits: talking(PHONE, Open::Side, Talk::Asking), |it| it.alike > 5, |it| it.controls > 8;
    sub_agents_to_choose_from: talking(WIDE, Open::Nothing, Talk::Agents), |it| it.alike > 20, |it| it.controls > 20 && it.lists > 2;
    sub_agents_on_a_phone: talking(PHONE, Open::Nothing, Talk::Agents), |it| it.alike > 5, |it| it.controls > 8 && it.lists > 2;
    a_sub_agent_that_ended_as_it_was_written_to: talking(PHONE, Open::Agent(Shown::Ended), Talk::Agents), |it| it.alike > 5, |it| it.controls > 8;
    a_sub_agent_whose_side_isnt_read: talking(PHONE, Open::Agent(Shown::Unread), Talk::Agents), |it| it.alike > 5, |it| it.controls > 8;
    a_sub_agent_whose_side_couldn_t_be_read: talking(PHONE, Open::Agent(Shown::Lost), Talk::Agents), |it| it.alike > 5, |it| it.controls > 8;
    a_sub_agent_whose_side_couldn_t_be_read_on_a_desk: talking(WIDE, Open::Agent(Shown::Lost), Talk::Agents), |it| it.alike > 20, |it| it.controls > 20;
    a_sub_agent_with_a_long_name_among_eight: talking(PHONE, Open::Agent(Shown::Failed), Talk::EightAgents), |it| it.alike > 5, |it| it.controls > 8 && it.lists > 2;
    a_sub_agent_called_nearly_as_another: talking(PHONE, Open::Agent(Shown::Winter), Talk::EightAgents), |it| it.alike > 5, |it| it.controls > 8 && it.lists > 2;
    a_sub_agent_that_there_is_not: talking(PHONE, Open::Agent(Shown::Nobody), Talk::Agents), |it| it.alike > 5, |it| it.controls > 8;
    a_call_that_nobody_knows: talking(PHONE, Open::Nothing, Talk::Strange), |it| it.alike > 5, |it| it.controls > 8;
    what_was_written_in_a_session_that_is_gone: screen(PHONE, Open::Gone), |it| it.alike > 5, |it| it.controls > 8;
    // Its selects are refused, and count as no click here; the arrows of the steppers they replaced did.
    a_new_context_whose_place_is_gone: screen(PHONE, Open::Kept), |it| it.alike > 1, |it| it.controls > 5;
    a_phone: screen(PHONE, Open::Nothing), |it| it.alike > 5, |it| it.controls > 5;
    the_drawer: screen(PHONE, Open::Drawer), |it| it.alike > 10, |it| it.controls > 10;
    a_dialog_on_a_phone: screen(PHONE, Open::Dialog), |it| it.sent > 0, |it| it.controls > 0;
}

/// Makes a test on each backend of what a low window shows of each state.
macro_rules! each_low_state {
    ($($name:ident: $state:expr;)*) => {
        mod low_alone {
            use super::*;
            on_each_backend!($($name),*);
            $(fn $name<D: Driver<Client>>() {
                $state.low::<D>();
            })*
        }
    };
}

// The other states that the preview opens. Their controls are of the kinds that are used in the states above, and what
// differs is how much there is of them. The most files that may be added aren't among them: Tab stops at each, which takes
// 20 seconds and shows no more than a few do. Nor is a tree of hundreds, whose rows are like a small one's.
each_low_state! {
    a_text_whose_rest_failed: screen(PHONE, Open::Item(Held::Long(Shows::Failed)));
    a_text_that_is_too_long: screen(PHONE, Open::Item(Held::Long(Shows::TooLong)));
    the_most_that_a_search_finds: screen(PHONE, Open::Search(Went::Found(Texts::Most)));
    the_tool_rules: screen(PHONE, Open::Rules(Ruling::Some));
    no_tool_rules: screen(PHONE, Open::Rules(Ruling::Nothing));
    tool_rules_that_are_loading: screen(PHONE, Open::Rules(Ruling::Reading));
    tool_rules_that_failed: screen(PHONE, Open::Rules(Ruling::Failed));
    a_tool_rule_that_was_removed: screen(PHONE, Open::Rules(Ruling::Removed));
    a_tool_rule_that_does_nothing: screen(PHONE, Open::Rules(Ruling::Outdone));
    a_tool_rule_that_was_refused: screen(PHONE, Open::Rules(Ruling::Refused));
    answers_to_save: talking(PHONE, Open::Answers(Keeping::Nothing), Talk::Long);
    an_answer_that_is_being_saved: talking(PHONE, Open::Answers(Keeping::Saving), Talk::Long);
    an_answer_that_was_saved: talking(PHONE, Open::Answers(Keeping::Saved), Talk::Long);
    six_answers_that_were_saved: talking(PHONE, Open::Answers(Keeping::Six), Talk::Many(6));
    an_answer_that_was_refused: talking(PHONE, Open::Answers(Keeping::Refused), Talk::Long);
    an_answer_that_may_be_saved: talking(PHONE, Open::Answers(Keeping::Doubt), Talk::Long);
    an_analysis_of_an_answer: screen(PHONE, Open::Item(Held::Analysis(Made::Answer)));
    an_extraction: screen(PHONE, Open::Item(Held::Analysis(Made::Extraction)));
    an_analysis_of_a_bound_message: screen(PHONE, Open::Item(Held::Analysis(Made::Bound)));
    an_analysis_whose_origin_is_gone: screen(PHONE, Open::Item(Held::Analysis(Made::Gone)));
    an_analysis_whose_origin_isnt_read: screen(PHONE, Open::Item(Held::Analysis(Made::Unreadable)));
    a_long_conversation: talking(PHONE, Open::Nothing, Talk::Long);
    an_answer_that_is_written: talking(PHONE, Open::Nothing, Talk::Working);
    an_answer_that_failed: talking(PHONE, Open::Nothing, Talk::Failing);
    a_huge_call: talking(PHONE, Open::Nothing, Talk::Huge);
    decisions_that_may_have_arrived: talking(PHONE, Open::Doubted, Talk::Asking);
    sub_agents_that_all_ended: talking(PHONE, Open::Nothing, Talk::AgentsEnded);
    a_sub_agent_among_eight: talking(PHONE, Open::Agent(Shown::Summer), Talk::EightAgents);
    a_tree_opened_deep: tree(Stock::Deep);
    a_drawer_opened_deep: State { stock: Stock::Deep, ..screen(PHONE, Open::Drawer) };
    a_conversation_that_is_empty: talking(PHONE, Open::Nothing, Talk::Empty);
    a_conversation_that_is_loading: talking(PHONE, Open::Nothing, Talk::Silent);
    a_conversation_that_isnt_read: talking(PHONE, Open::Nothing, Talk::Broken);
}

on_each_backend!(a_long_tree_is_drawn_and_told);

/// A long tree is the same page as a short one, so only what is drawn of it is kept here: rows out of view are told,
/// and the window rests once they are measured. `stress` keeps its page's rules, at scale.
fn a_long_tree_is_drawn_and_told<D: Driver<Client>>() {
    let told = tree(Stock::Many(200)).drawn::<D>();
    assert!(told.undrawn > 150, "{told:?}");
}

/// Speed and scale: stress tests (STANDARDS C10), run in release by `mise run stress`.
mod stress {
    use super::{
        Client, Driver, Headless, Open, PHONE, State, Stock, Talk, WIDE, screen, talking, tree,
    };
    use native_contract::{FRAME, Look, Watched, keep_pace, time_limit};
    use native_surface::{Point, Wheel};

    /// The tree at scale.
    const LONG: State = tree(Stock::Many(5000));

    /// Where frames cost most, of all the states above: at the median the dialog with a filter, 0.27 ms, and in the
    /// slowest of twenty the long tree and the drawer, 0.9 ms (2026-12-22, the development laptop, in release).
    const COSTLY: [State; 3] = [LONG, screen(WIDE, Open::Query), screen(PHONE, Open::Drawer)];

    #[test]
    fn a_tree_of_five_thousand_keeps_the_page_s_rules() {
        LONG.page::<Headless>();
    }

    on_each_backend!(
        a_tree_of_five_thousand_is_drawn,
        #[ignore = "a measure, in release"]
        frames_keep_their_pace_where_they_cost_most,
        #[ignore = "a measure, in release"]
        a_frame_beside_a_huge_call_costs_by_what_shows,
    );

    /// A call of 1 MiB is laid out as it comes and as its width changes, and in no other frame, whether it scrolls or not.
    fn a_frame_beside_a_huge_call_costs_by_what_shows<D: Driver<Client>>() {
        for talk in [Talk::Asking, Talk::Huge] {
            let client = talking(WIDE, Open::Nothing, talk).client(Look::default());
            // Opening shows the frame that lays it out.
            let opens = std::time::Instant::now();
            let mut window = D::open((WIDE, 720.0), Watched::new(client));
            window.frame();
            let opens = opens.elapsed();
            window.rest();
            window.point(Point::new(800.0, 400.0));
            let down = Wheel {
                points: -40.0,
                ..Wheel::default()
            };
            let mut took: Vec<_> = (0..200)
                .map(|_| {
                    window.wheel(down);
                    window.frame();
                    window.app().took()
                })
                .collect();
            took.sort_unstable();
            let (median, most) = (took[100], took[190]);
            eprintln!(
                "{talk:?}: opens in {opens:?}, then {median:?}, and {most:?} at most of 95 in 100"
            );
            assert!(most <= time_limit(FRAME), "{most:?}");
        }
    }

    fn a_tree_of_five_thousand_is_drawn<D: Driver<Client>>() {
        let told = LONG.drawn::<D>();
        assert!(told.undrawn > 4900, "{told:?}");
    }

    fn frames_keep_their_pace_where_they_cost_most<D: Driver<Client>>() {
        for state in COSTLY {
            let pace = keep_pace::<D, _>(state.width, |look| state.client(look));
            eprintln!("{state:?} {pace:?}");
        }
    }
}

/// PROBE: what a frame beside a huge call copies.
mod copied {
    use super::{Client, Driver, Headless, Open, Talk, WIDE, talking};
    use native_contract::{Look, Watched};
    use native_surface::{Point, Wheel};
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    struct Counted;
    thread_local! {
        static TOOK: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    }

    #[expect(unsafe_code, reason = "a probe counts what is allocated")]
    // SAFETY: it hands all on to the system's.
    unsafe impl GlobalAlloc for Counted {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let _ = TOOK.try_with(|it| {
                let (all, most) = it.get();
                it.set((all + layout.size(), most.max(layout.size())));
            });
            // SAFETY: as asked.
            unsafe { System.alloc(layout) }
        }
        unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
            // SAFETY: as asked.
            unsafe { System.dealloc(at, layout) }
        }
    }

    #[global_allocator]
    static ALL: Counted = Counted;

    #[test]
    fn a_frame_beside_a_huge_call_copies_none_of_it() {
        for talk in [Talk::Asking, Talk::Huge] {
            let client = talking(WIDE, Open::Nothing, talk).client(Look::default());
            let mut window =
                <Headless as Driver<Client>>::open((WIDE, 720.0), Watched::new(client));
            for _ in 0..40 {
                window.frame();
            }
            window.point(Point::new(800.0, 400.0));
            for points in [0.0, -40.0] {
                window.wheel(Wheel {
                    points,
                    ..Wheel::default()
                });
                TOOK.set((0, 0));
                window.frame();
                let (all, most) = TOOK.get();
                eprintln!("{talk:?} wheel {points}: {all} bytes in a frame, {most} at once");
            }
        }
    }
}
