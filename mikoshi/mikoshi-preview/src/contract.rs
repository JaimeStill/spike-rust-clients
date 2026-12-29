//! The toolkit's rules, kept by the client's own screen in each of its states: its tree of contexts on each stock, the
//! whole screen, and what opens over it.
//!
//! What the page decides is kept on egui, which people use: of a few states in the suite, and of the others among the stress
//! tests. What is drawn and told is kept of each. That a backend hands on what a person does is also kept by
//! `native-components`' program with every kind of control, on each backend.

use crate::client::{self, Client, Finding, Open, Shown, Since};
use crate::contexts::Stock;
use crate::copying::{Copied, Copy, Of};
use crate::item::{Held, Shows};
use crate::keeping::{Keeping, Made};
use crate::paper::Paper;
use crate::rules::Ruling;
use crate::search::{Texts, Went};
use crate::session::Talk;
use crate::signals::Relay;
use crate::stages::Ingest;
use crate::tape::{Tape, WIDE as WIDE_PICTURE};
use crate::upload::Adding;
use mikoshi_state::focus::InView;
use mikoshi_state::location::Location;
use mikoshi_state::settings::{Layout, Setting, Settings, TextSize};
use native_components::tokens::Scheme;
use native_contract::{
    Driver, Look, Told, Used, WIDTH, keep_drawn, keep_low, keep_page, keep_rest, keep_stands,
};

/// The backend without a window, whose frames cost the least: for the tree at scale.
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
    layout: Layout,
    /// How many controls it has whose press can't be taken back.
    finals: usize,
}

/// The tree on a stock, at home, where it shows the root's children.
const fn tree(stock: Stock) -> State {
    State {
        stock,
        open: Open::Nothing,
        talk: Talk::Some,
        is_home: true,
        width: WIDTH,
        layout: Layout::Standard,
        finals: 0,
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
        layout: Layout::Standard,
        finals: 0,
    }
}

/// The same in the layout that has a way to each area.
const fn placed(width: f32, open: Open) -> State {
    State {
        layout: Layout::Places,
        ..screen(width, open)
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
    /// The same, where the service has this.
    const fn with(self, stock: Stock) -> Self {
        Self { stock, ..self }
    }

    /// The same, which has this many controls whose press can't be taken back. One that says none has none.
    const fn decides(self, finals: usize) -> Self {
        Self { finals, ..self }
    }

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
            settings: Settings::default()
                .with(Setting::TextSize(size))
                .with(Setting::Layout(self.layout)),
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
        assert_eq!(
            used.stood, self.finals,
            "stands: how many can't be taken back"
        );
        used
    }

    fn low<D: Driver<Client>>(self) {
        let looked = keep_low::<D, _>(|look| self.client(look), &[]);
        println!("{self:?} {looked}");
        assert!(looked > 0);
    }

    fn drawn<D: Driver<Client>>(self) -> Told {
        let told = keep_drawn::<D, _>(self.width, |look| self.client(look));
        println!("{self:?} {told:?}");
        told
    }
}

type OnEgui = native_egui::testing::Contract<Client>;

/// Makes the tests of each state: what is drawn and told of it, and its page's rules, all on egui, which is what ships.
///
/// The page's rules are about kinds of control, keys and widths, and cost most. The suite keeps them of the first few states, and the
/// stress tests of the rest. The few are chosen by kind of control, so that they hold each two kinds that any state has at once, and
/// by layer, the page, the drawer, the details of a file, a dialog, the notices, and by layout: the places too. To count again, print the `Kind` of each control
/// that a state's page has, and look for two that only the rest have together.
///
/// `$used` and `$told` say what has to have been found, so that a state that shows nothing doesn't pass. In each some
/// act has to have been followed until the window rested, and some letter compared with the arrow that it stands for.
/// What of a state [can't be taken back](native_interface::Control::is_final) is counted, and none where it says none: one that comes too
/// late to be followed, or that isn't drawn, would only be missing. Each call that waits in the session or the side that is open is a choice, which
/// is one control. A call that is allowed asks whether always, which is another, and once each call that waits is chosen on, a button sends the choices.
macro_rules! each_state {
    ({$($few:tt)*} {$($rest:tt)*}) => {
        mod page {
            use super::*;
            keeps_the_page!($($few)*);
            mod stress {
                use super::*;
                keeps_the_page!($($rest)*);
            }
        }
        mod low {
            use super::*;
            is_low!($($few)* $($rest)*);
        }
        mod drawn {
            use super::*;
            is_drawn!($($few)* $($rest)*);
        }
    };
}

macro_rules! keeps_the_page {
    ($($name:ident: $state:expr, $used:expr, $told:expr;)*) => {
        $(#[test]
        fn $name() {
            let is_enough: fn(Used) -> bool = $used;
            let used = $state.page::<OnEgui>();
            assert!(is_enough(used) && used.rested > 0 && used.steered > 0, "{used:?}");
        })*
    };
}

macro_rules! is_low {
    ($($name:ident: $state:expr, $used:expr, $told:expr;)*) => {
        on_egui!($($name),*);
        $(fn $name<D: Driver<Client>>() {
            $state.low::<D>();
        })*
    };
}

macro_rules! is_drawn {
    ($($name:ident: $state:expr, $used:expr, $told:expr;)*) => {
        on_egui!($($name),*);
        $(fn $name<D: Driver<Client>>() {
            let is_enough: fn(Told) -> bool = $told;
            let told = $state.drawn::<D>();
            assert!(is_enough(told), "{told:?}");
        })*
    };
}

each_state! {
{
    a_tree: tree(Stock::Some), |it| it.sent > 0, |it| it.controls > 0;
    the_whole_screen: screen(WIDE, Open::Nothing), |it| it.alike > 20, |it| it.controls > 20;
    a_new_tool_rule: screen(WIDE, Open::Rules(Ruling::Written)), |it| it.alike > 2, |it| it.controls > 2 && it.lists > 2;
    tool_rules_that_are_old: screen(PHONE, Open::Rules(Ruling::OldWritten)), |it| it.alike > 2, |it| it.controls > 2;
    an_undo_with_no_answer: screen(PHONE, Open::Renamed(Since::Failed)), |it| it.alike > 5, |it| it.controls > 5;
    an_item_on_a_phone: screen(PHONE, Open::Item(Held::Markdown)), |it| it.alike > 5, |it| it.controls > 5;
    the_details_of_an_item_on_a_phone: screen(PHONE, Open::Item(Held::Details)), |it| it.alike > 1, |it| it.controls > 5;
    a_recording_that_is_paused: screen(WIDE, Open::Item(Held::Tape(Tape::Paused))), |it| it.alike > 20, |it| it.controls > 20;
    the_signals: screen(WIDE, Open::Signals(Relay::Busy)), |it| it.alike > 20, |it| it.controls > 14 && it.lists > 2;
    the_events_on_a_phone: screen(PHONE, Open::Events(Relay::Retried)), |it| it.alike > 1, |it| it.controls > 2;
    files_that_were_dropped: screen(PHONE, Open::Upload(Adding::Listed)), |it| it.alike > 2, |it| it.controls > 8;
    // Approve, Deny and the box for always, of the main agent's two calls. The third is a sub-agent's, on a side of its own.
    calls_that_wait: talking(WIDE, Open::Nothing, Talk::Asking).decides(6), |it| it.alike > 20, |it| it.controls > 20;
    // The same, with a decision on each.
    calls_that_are_chosen_on: talking(PHONE, Open::Chosen, Talk::Asking).decides(6), |it| it.alike > 5, |it| it.controls > 8;
    a_sub_agent_that_ended_as_it_was_written_to: talking(PHONE, Open::Agent(Shown::Ended), Talk::Agents), |it| it.alike > 5, |it| it.controls > 8;
    a_phone: screen(PHONE, Open::Nothing), |it| it.alike > 5, |it| it.controls > 5;
    the_drawer: screen(PHONE, Open::Drawer), |it| it.alike > 10, |it| it.controls > 10;
    notices_over_it: screen(WIDE, Open::Notices), |it| it.alike > 20, |it| it.controls > 20;
    a_context_to_rename: screen(PHONE, Open::Rename), |it| it.sent > 0, |it| it.controls > 0;
    a_context_to_move: screen(WIDE, Open::Move), |it| it.alike > 2, |it| it.controls > 2;
    a_context_to_delete: screen(PHONE, Open::Delete), |it| it.sent > 0, |it| it.controls > 0;
    the_settings: screen(WIDE, Open::Settings), |it| it.alike > 10, |it| it.controls > 10;
    a_chat_beside_the_others: placed(WIDE, Open::Nothing), |it| it.alike > 20, |it| it.controls > 20;
    an_item_in_a_place_on_a_phone: placed(PHONE, Open::Item(Held::Markdown)), |it| it.alike > 5, |it| it.controls > 5;
}
{
    a_tree_that_is_empty: tree(Stock::Empty), |it| it.sent > 0, |it| it.controls > 0;
    a_tree_that_is_loading: tree(Stock::Silent), |it| it.sent > 0, |it| it.controls > 0;
    a_tree_that_failed: tree(Stock::Broken), |it| it.sent > 0, |it| it.controls > 0;
    a_dialog_over_it: screen(WIDE, Open::Dialog), |it| it.alike > 1, |it| it.controls > 1;
    a_dialog_with_a_filter: screen(WIDE, Open::Query), |it| it.alike > 2, |it| it.controls > 2 && it.lists > 2;
    a_context_that_was_renamed: screen(WIDE, Open::Renamed(Since::Nothing)), |it| it.alike > 20, |it| it.controls > 20;
    a_context_that_was_renamed_on_a_phone: screen(PHONE, Open::Renamed(Since::Nothing)), |it| it.alike > 5, |it| it.controls > 5;
    a_rename_that_was_undone: screen(PHONE, Open::Renamed(Since::Undone)), |it| it.alike > 5, |it| it.controls > 5;
    a_rename_that_was_overtaken: screen(PHONE, Open::Renamed(Since::Overtaken)), |it| it.alike > 5, |it| it.controls > 5;
    a_context_to_move_on_a_phone: screen(PHONE, Open::Move), |it| it.alike > 2, |it| it.controls > 2;
    the_settings_on_a_phone: screen(PHONE, Open::Settings), |it| it.alike > 5, |it| it.controls > 5;
    the_help: screen(WIDE, Open::Help), |it| it.sent > 0, |it| it.controls > 20;
    an_item: screen(WIDE, Open::Item(Held::Markdown)), |it| it.alike > 20, |it| it.controls > 20;
    an_item_and_its_details: screen(WIDE, Open::Item(Held::Details)), |it| it.alike > 20, |it| it.controls > 20;
    an_item_of_json: screen(PHONE, Open::Item(Held::Json)), |it| it.alike > 5, |it| it.controls > 5;
    a_text_whose_beginning_shows: screen(PHONE, Open::Item(Held::Long(Shows::Beginning))), |it| it.alike > 5, |it| it.controls > 5;
    a_text_that_is_read_whole: screen(PHONE, Open::Item(Held::Long(Shows::Reading))), |it| it.alike > 5, |it| it.controls > 5;
    a_picture: screen(PHONE, Open::Item(Held::Picture)), |it| it.alike > 5, |it| it.controls > 5;
    a_pdf: screen(WIDE, Open::Item(Held::Pdf(Paper::Drawn))), |it| it.alike > 20, |it| it.controls > 20;
    a_pdf_on_a_phone: screen(PHONE, Open::Item(Held::Pdf(Paper::Drawn))), |it| it.alike > 5, |it| it.controls > 5;
    a_pdf_that_lacks_letters: screen(PHONE, Open::Item(Held::Pdf(Paper::Lacking))), |it| it.alike > 5, |it| it.controls > 5;
    a_pdf_with_a_page_that_failed: screen(PHONE, Open::Item(Held::Pdf(Paper::Slow))), |it| it.alike > 5, |it| it.controls > 5;
    a_pdf_whose_program_failed: screen(PHONE, Open::Item(Held::Pdf(Paper::Failed))), |it| it.alike > 5, |it| it.controls > 5;
    a_pdf_that_is_damaged: screen(PHONE, Open::Item(Held::Pdf(Paper::Damaged))), |it| it.alike > 5, |it| it.controls > 5;
    a_pdf_whose_pages_are_awaited: screen(PHONE, Open::Item(Held::Pdf(Paper::Awaited))), |it| it.alike > 5, |it| it.controls > 5;
    a_pdf_that_is_locked: screen(PHONE, Open::Item(Held::Pdf(Paper::Locked))), |it| it.alike > 5, |it| it.controls > 5;
    a_pdf_that_is_large: screen(PHONE, Open::Item(Held::Pdf(Paper::Large))), |it| it.alike > 5, |it| it.controls > 5;
    an_item_that_cant_be_shown: screen(PHONE, Open::Item(Held::Unshown)), |it| it.alike > 5, |it| it.controls > 5;
    a_word_document: screen(PHONE, Open::Item(Held::Word(None))), |it| it.alike > 5, |it| it.controls > 5;
    a_word_document_that_a_search_led_to: screen(PHONE, Open::Found(Texts::Passage)), |it| it.alike > 5, |it| it.controls > 5;
    a_file_that_a_search_found_by_its_record: screen(PHONE, Open::Found(Texts::Record)), |it| it.alike > 5, |it| it.controls > 5;
    a_word_document_that_is_read: screen(PHONE, Open::Item(Held::Word(Some(Ingest::Processing)))), |it| it.alike > 5, |it| it.controls > 5;
    a_word_document_that_wasnt_read: screen(WIDE, Open::Item(Held::Word(Some(Ingest::Failed)))), |it| it.alike > 20, |it| it.controls > 20;
    a_file_of_an_unknown_kind: screen(PHONE, Open::Item(Held::Strange)), |it| it.alike > 5, |it| it.controls > 5;
    a_video: screen(PHONE, Open::Item(Held::Film(Tape::Unasked, WIDE_PICTURE))), |it| it.alike > 5, |it| it.controls > 5;
    a_video_on_its_way: screen(PHONE, Open::Item(Held::Film(Tape::Coming, WIDE_PICTURE))), |it| it.alike > 5, |it| it.controls > 5;
    a_video_that_is_paused: screen(WIDE, Open::Item(Held::Film(Tape::Paused, WIDE_PICTURE))), |it| it.alike > 20, |it| it.controls > 20;
    a_video_that_is_paused_on_a_phone: screen(PHONE, Open::Item(Held::Film(Tape::Paused, WIDE_PICTURE))), |it| it.alike > 5, |it| it.controls > 5;
    a_video_that_ended: screen(PHONE, Open::Item(Held::Film(Tape::Ended, WIDE_PICTURE))), |it| it.alike > 5, |it| it.controls > 5;
    a_video_that_stopped: screen(PHONE, Open::Item(Held::Film(Tape::Stopped, WIDE_PICTURE))), |it| it.alike > 5, |it| it.controls > 5;
    a_copy_that_is_fetched: screen(PHONE, Open::Item(Held::Copied(Copy { of: Of::Word, stands: Copied::Coming }))), |it| it.alike > 5, |it| it.controls > 5;
    a_copy_of_a_picture_that_failed: screen(PHONE, Open::Item(Held::Copied(Copy { of: Of::Picture, stands: Copied::Failed }))), |it| it.alike > 5, |it| it.controls > 5;
    a_copy_of_a_pdf_that_the_system_took: screen(PHONE, Open::Item(Held::Copied(Copy { of: Of::Pdf, stands: Copied::Taken }))), |it| it.alike > 5, |it| it.controls > 5;
    a_video_without_its_picture: screen(PHONE, Open::Item(Held::Film(Tape::Unseen, WIDE_PICTURE))), |it| it.alike > 5, |it| it.controls > 5;
    a_video_that_probably_wont_play: screen(PHONE, Open::Item(Held::Film(Tape::Doubted, WIDE_PICTURE))), |it| it.alike > 5, |it| it.controls > 5;
    a_video_without_its_sound: screen(PHONE, Open::Item(Held::Film(Tape::Silent, WIDE_PICTURE))), |it| it.alike > 5, |it| it.controls > 5;
    a_video_whose_package_is_missing: screen(PHONE, Open::Item(Held::Film(Tape::NoLibrary, WIDE_PICTURE))), |it| it.alike > 5, |it| it.controls > 5;
    a_recording: screen(PHONE, Open::Item(Held::Tape(Tape::Unasked))), |it| it.alike > 5, |it| it.controls > 5;
    a_recording_on_its_way: screen(PHONE, Open::Item(Held::Tape(Tape::Coming))), |it| it.alike > 5, |it| it.controls > 5;
    a_recording_that_didnt_come: screen(PHONE, Open::Item(Held::Tape(Tape::Lost))), |it| it.alike > 5, |it| it.controls > 5;
    a_recording_that_is_paused_on_a_phone: screen(PHONE, Open::Item(Held::Tape(Tape::Paused))), |it| it.alike > 5, |it| it.controls > 5;
    a_recording_that_nobody_hears: screen(PHONE, Open::Item(Held::Tape(Tape::Unheard))), |it| it.alike > 5, |it| it.controls > 5;
    a_recording_that_is_damaged: screen(PHONE, Open::Item(Held::Tape(Tape::Damaged))), |it| it.alike > 5, |it| it.controls > 5;
    an_item_that_is_old: screen(PHONE, Open::OldItem(Held::Long(Shows::Beginning))), |it| it.alike > 5, |it| it.controls > 5;
    a_pdf_that_is_old: screen(WIDE, Open::OldItem(Held::Pdf(Paper::Drawn))), |it| it.alike > 20, |it| it.controls > 20;
    a_word_document_that_is_old: screen(PHONE, Open::OldItem(Held::Word(None))), |it| it.alike > 5, |it| it.controls > 5;
    an_item_that_is_tried_again: screen(PHONE, Open::TryingItem(Held::Word(None))), |it| it.alike > 5, |it| it.controls > 5;
    tool_rules_that_are_tried_again: screen(PHONE, Open::Rules(Ruling::Trying)), |it| it.alike > 2, |it| it.controls > 2;
    a_filter_that_was_refused: screen(PHONE, Open::Refused), |it| it.alike > 2, |it| it.controls > 2 && it.lists > 2;
    an_item_that_is_loading: screen(PHONE, Open::Item(Held::Unread)), |it| it.alike > 5, |it| it.controls > 5;
    nothing_told_of_an_ingest_yet: screen(PHONE, Open::Item(Held::Ingest(Ingest::Untold))), |it| it.alike > 1, |it| it.controls > 5;
    an_ingest_that_is_queued: screen(PHONE, Open::Item(Held::Ingest(Ingest::Queued))), |it| it.alike > 1, |it| it.controls > 5;
    an_ingest_that_is_processed: screen(PHONE, Open::Item(Held::Ingest(Ingest::Processing))), |it| it.alike > 1, |it| it.controls > 5;
    an_ingest_that_commits_batches: screen(PHONE, Open::Item(Held::Ingest(Ingest::Committing))), |it| it.alike > 1, |it| it.controls > 5;
    an_ingest_at_its_second_attempt: screen(WIDE, Open::Item(Held::Ingest(Ingest::Again))), |it| it.alike > 20, |it| it.controls > 20;
    an_ingest_whose_job_is_done: screen(PHONE, Open::Item(Held::Ingest(Ingest::Worked))), |it| it.alike > 1, |it| it.controls > 5;
    an_ingest_that_failed: screen(PHONE, Open::Item(Held::Ingest(Ingest::Failed))), |it| it.alike > 1, |it| it.controls > 5;
    an_ingest_that_was_cancelled: screen(PHONE, Open::Item(Held::Ingest(Ingest::Cancelled))), |it| it.alike > 1, |it| it.controls > 5;
    an_ingest_that_ended: screen(PHONE, Open::Item(Held::Ingest(Ingest::Completed))), |it| it.alike > 1, |it| it.controls > 5;
    an_ingest_retried_on_its_job: screen(PHONE, Open::Item(Held::Ingest(Ingest::RetriedSame))), |it| it.alike > 1, |it| it.controls > 5;
    an_ingest_retried_on_another_job: screen(PHONE, Open::Item(Held::Ingest(Ingest::RetriedOther))), |it| it.alike > 1, |it| it.controls > 5;
    an_ingest_retried_with_no_job_before: screen(PHONE, Open::Item(Held::Ingest(Ingest::RetriedNew))), |it| it.alike > 1, |it| it.controls > 5;
    an_ingest_that_isnt_heard: screen(PHONE, Open::Item(Held::Ingest(Ingest::Lost))), |it| it.alike > 1, |it| it.controls > 5;
    an_ingest_of_which_nothing_is_kept: screen(PHONE, Open::Item(Held::Ingest(Ingest::Unkept))), |it| it.alike > 1, |it| it.controls > 5;
    an_ingest_of_which_half_is_kept: screen(PHONE, Open::Item(Held::Ingest(Ingest::HalfKept))), |it| it.alike > 1, |it| it.controls > 5;
    a_failed_ingest_of_which_half_is_kept: screen(PHONE, Open::Item(Held::Ingest(Ingest::HalfKeptFailed))), |it| it.alike > 1, |it| it.controls > 5;
    the_signals_on_a_phone: screen(PHONE, Open::Signals(Relay::Retried)), |it| it.alike > 5, |it| it.controls > 5 && it.lists > 2;
    signals_that_connect: screen(PHONE, Open::Signals(Relay::Unread)), |it| it.alike > 5, |it| it.controls > 5;
    signals_with_no_job: screen(PHONE, Open::Signals(Relay::Quiet)), |it| it.alike > 5, |it| it.controls > 5;
    signals_that_are_lost: screen(PHONE, Open::Signals(Relay::Lost)), |it| it.alike > 5, |it| it.controls > 5;
    signals_whose_read_broke_down: screen(PHONE, Open::Signals(Relay::Ended)), |it| it.alike > 5, |it| it.controls > 5;
    the_events_read: screen(WIDE, Open::Events(Relay::Retried)), |it| it.alike > 1, |it| it.controls > 2;
    no_events_read: screen(PHONE, Open::Events(Relay::Quiet)), |it| it.sent > 0, |it| it.controls > 0;
    a_search: screen(WIDE, Open::Search(Went::Found(Texts::Dozen))), |it| it.alike > 20, |it| it.controls > 20;
    a_search_on_a_phone: screen(PHONE, Open::Search(Went::Found(Texts::Dozen))), |it| it.alike > 5, |it| it.controls > 5;
    a_search_not_asked_yet: screen(PHONE, Open::Search(Went::Unasked)), |it| it.alike > 5, |it| it.controls > 5;
    a_search_that_found_nothing: screen(PHONE, Open::Search(Went::Nothing)), |it| it.alike > 5, |it| it.controls > 5;
    a_search_on_its_way: screen(PHONE, Open::Search(Went::Reading)), |it| it.alike > 5, |it| it.controls > 5;
    a_search_that_was_refused: screen(PHONE, Open::Search(Went::Refused)), |it| it.alike > 5, |it| it.controls > 5;
    the_filters: screen(WIDE, Open::Filters(Went::Found(Texts::Dozen))), |it| it.alike > 2, |it| it.controls > 2 && it.lists > 2;
    filters_that_were_refused: screen(PHONE, Open::Filters(Went::Refused)), |it| it.alike > 2, |it| it.controls > 2;
    a_place_to_add_files: screen(PHONE, Open::Upload(Adding::Nothing)), |it| it.alike > 2, |it| it.controls > 2;
    files_on_their_way: screen(WIDE, Open::Upload(Adding::Going)), |it| it.alike > 2, |it| it.controls > 8;
    files_that_came_to_nothing: screen(PHONE, Open::Upload(Adding::Stuck)), |it| it.alike > 2, |it| it.controls > 8;
    files_on_their_way_on_a_phone: screen(PHONE, Open::Upload(Adding::Going)), |it| it.alike > 2, |it| it.controls > 8;
    the_chats_of_a_context: screen(PHONE, Open::Chats), |it| it.alike > 5, |it| it.controls > 5;
    the_chats_of_every_context: screen(PHONE, Open::AllChats), |it| it.alike > 5, |it| it.controls > 5;
    the_chats_beside_nothing: placed(WIDE, Open::AllChats), |it| it.alike > 10, |it| it.controls > 20;
    no_chats: placed(WIDE, Open::AllChats).with(Stock::Empty), |it| it.alike > 5, |it| it.controls > 5;
    no_chats_on_a_phone: placed(PHONE, Open::AllChats).with(Stock::Empty), |it| it.alike > 3, |it| it.controls > 5;
    chats_that_were_found: placed(WIDE, Open::SomeChats(Finding::Some)), |it| it.alike > 5, |it| it.controls > 5;
    no_chat_that_was_found: placed(PHONE, Open::SomeChats(Finding::Nothing)), |it| it.alike > 3, |it| it.controls > 5;
    the_chats_in_a_place_on_a_phone: placed(PHONE, Open::AllChats), |it| it.alike > 5, |it| it.controls > 5;
    a_chat_in_a_place_on_a_phone: placed(PHONE, Open::Nothing), |it| it.alike > 5, |it| it.controls > 5;
    a_new_chat_beside_the_others: placed(WIDE, Open::Chats), |it| it.alike > 10, |it| it.controls > 20;
    an_item_in_a_place: placed(WIDE, Open::Item(Held::Markdown)), |it| it.alike > 20, |it| it.controls > 20;
    a_message_whose_context_is_gone: screen(PHONE, Open::CutOff), |it| it.alike > 5, |it| it.controls > 5;
    what_isnt_updated: screen(WIDE, Open::Away), |it| it.alike > 20, |it| it.controls > 20;
    what_isnt_updated_on_a_phone: screen(PHONE, Open::Away), |it| it.alike > 5, |it| it.controls > 5;
    messages_that_were_not_sent: screen(PHONE, Open::Unsent), |it| it.alike > 5, |it| it.controls > 8;
    // As on a desktop.
    calls_that_wait_on_a_phone: talking(PHONE, Open::Nothing, Talk::Asking).decides(6), |it| it.alike > 5, |it| it.controls > 8;
    // The same of its one call.
    a_sub_agent_s_call_that_waits: talking(PHONE, Open::Side, Talk::Asking).decides(3), |it| it.alike > 5, |it| it.controls > 8;
    sub_agents_to_choose_from: talking(WIDE, Open::Nothing, Talk::Agents), |it| it.alike > 20, |it| it.controls > 20 && it.lists > 2;
    sub_agents_on_a_phone: talking(PHONE, Open::Nothing, Talk::Agents), |it| it.alike > 5, |it| it.controls > 8 && it.lists > 2;
    a_sub_agent_whose_side_isnt_read: talking(PHONE, Open::Agent(Shown::Unread), Talk::Agents), |it| it.alike > 5, |it| it.controls > 8;
    a_sub_agent_whose_side_couldn_t_be_read: talking(PHONE, Open::Agent(Shown::Lost), Talk::Agents), |it| it.alike > 5, |it| it.controls > 8;
    a_sub_agent_whose_side_couldn_t_be_read_on_a_desk: talking(WIDE, Open::Agent(Shown::Lost), Talk::Agents), |it| it.alike > 20, |it| it.controls > 20;
    a_sub_agent_with_a_long_name_among_eight: talking(PHONE, Open::Agent(Shown::Failed), Talk::EightAgents), |it| it.alike > 5, |it| it.controls > 8 && it.lists > 2;
    a_sub_agent_called_nearly_as_another: talking(PHONE, Open::Agent(Shown::Winter), Talk::EightAgents), |it| it.alike > 5, |it| it.controls > 8 && it.lists > 2;
    a_sub_agent_that_there_is_not: talking(PHONE, Open::Agent(Shown::Nobody), Talk::Agents), |it| it.alike > 5, |it| it.controls > 8;
    // Approve and Deny of each call: the service lists no tool by their name, so no box for always can be ticked. Of the next, those of
    // the second, the third and the fourth, since the first was decided.
    eight_calls_that_wait: talking(PHONE, Open::Nothing, Talk::Waiting(8)).decides(16), |it| it.alike > 5, |it| it.controls > 8;
    a_call_that_was_decided_elsewhere: talking(PHONE, Open::Passed, Talk::Waiting(3)).decides(6), |it| it.alike > 5, |it| it.controls > 8;
    // The buttons of the call that nobody knows, and those of the one whose agent isn't known.
    a_call_that_nobody_knows: talking(PHONE, Open::Nothing, Talk::Strange).decides(4), |it| it.alike > 5, |it| it.controls > 8;
    // Approve and Deny of three calls, and the box of the two on which it can be ticked.
    calls_whose_targets_lie_outside: talking(PHONE, Open::Nothing, Talk::Reaching).decides(8), |it| it.alike > 5, |it| it.controls > 8;
    what_was_written_in_a_session_that_is_gone: screen(PHONE, Open::Gone), |it| it.alike > 5, |it| it.controls > 8;
    what_was_written_in_a_session_that_is_refused: screen(PHONE, Open::Barred), |it| it.alike > 5, |it| it.controls > 8;
    // Its selects are refused, and count as no click here; the arrows of the steppers they replaced did.
    a_new_context_whose_place_is_gone: screen(PHONE, Open::Kept), |it| it.alike > 1, |it| it.controls > 5;
    a_dialog_on_a_phone: screen(PHONE, Open::Dialog), |it| it.sent > 0, |it| it.controls > 0;
}
}

/// The one rule that needs egui as well as a screen of calls, without the other rules, which are among the stress tests.
#[test]
fn all_that_comes_of_a_fold_beside_calls_shows_by_itself() {
    let state = talking(PHONE, Open::Nothing, Talk::Asking);
    let is_fold = |id: &client::Id| matches!(id, client::Id::Fold(_));
    let followed = keep_rest::<OnEgui, _>(PHONE, |look| state.client(look), is_fold);
    assert!(followed > 0, "no fold was tried");
}

mod decisions {
    use super::*;
    on_egui!(each_kind_of_decision_takes_a_press_once_it_has_stood);

    /// Frame by frame, since the page's other rules go through that time in the few frames that a window shows. Each kind has to
    /// have been in view, or nothing was shown of it, and one of them out of view at first.
    fn each_kind_of_decision_takes_a_press_once_it_has_stood<D: Driver<Client>>() {
        let followed = |open, talk| {
            let state = talking(WIDE, open, talk);
            let ids = keep_stands::<D, _>(WIDE, |look| state.client(look));
            println!("{state:?} {ids:?}");
            ids
        };
        let followed: Vec<(client::Id, bool)> = [
            followed(Open::Nothing, Talk::Asking),
            followed(Open::Chosen, Talk::Asking),
            followed(Open::Nothing, Talk::Strange),
        ]
        .concat();
        assert!(
            followed.iter().any(|(_, was_out)| *was_out),
            "one that was out of view: {followed:?}"
        );
        let ids: Vec<_> = followed.into_iter().map(|it| it.0).collect();
        let approves = |id: &client::Id| matches!(id, client::Id::View(InView::Approve(_)));
        let denies = |id: &client::Id| matches!(id, client::Id::View(InView::Deny(_)));
        let is_always = |id: &client::Id| matches!(id, client::Id::View(InView::Always(_)));
        assert!(ids.iter().any(approves), "approved: {ids:?}");
        assert!(ids.iter().any(denies), "denied: {ids:?}");
        assert!(ids.iter().any(is_always), "for always: {ids:?}");
    }
}

/// Makes a test of what a low window shows of each state.
macro_rules! each_low_state {
    ($($name:ident: $state:expr;)*) => {
        mod low_alone {
            use super::*;
            on_egui!($($name),*);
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
    more_jobs_than_are_kept: screen(PHONE, Open::Signals(Relay::Many));
    more_events_than_show: screen(PHONE, Open::Events(Relay::Many));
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
    an_answer_without_a_word: talking(PHONE, Open::Nothing, Talk::Unanswered);
    a_job_that_was_cancelled: screen(PHONE, Open::Signals(Relay::Cancelled));
    a_huge_call: talking(PHONE, Open::Nothing, Talk::Huge);
    decisions_that_wait_for_a_read: talking(PHONE, Open::Checking, Talk::Asking);
    decisions_that_may_have_arrived: talking(PHONE, Open::Doubted, Talk::Asking);
    sub_agents_that_all_ended: talking(PHONE, Open::Nothing, Talk::AgentsEnded);
    a_sub_agent_among_eight: talking(PHONE, Open::Agent(Shown::Summer), Talk::EightAgents);
    a_tree_opened_deep: tree(Stock::Deep);
    a_drawer_opened_deep: State { stock: Stock::Deep, ..screen(PHONE, Open::Drawer) };
    a_conversation_that_is_empty: talking(PHONE, Open::Nothing, Talk::Empty);
    a_conversation_that_is_loading: talking(PHONE, Open::Nothing, Talk::Silent);
    a_conversation_that_isnt_read: talking(PHONE, Open::Nothing, Talk::Broken);
}

on_egui!(a_long_tree_is_drawn_and_told);

/// A long tree is the same page as a short one, so only what is drawn of it is kept here: rows out of view are told,
/// and the window rests once they are measured. `stress` keeps its page's rules, at scale.
fn a_long_tree_is_drawn_and_told<D: Driver<Client>>() {
    let told = tree(Stock::Many(200)).drawn::<D>();
    assert!(told.undrawn > 150, "{told:?}");
}

/// Speed and scale: stress tests (STANDARDS C10), run in release by `mise run stress`.
mod stress {
    use super::{
        Client, Driver, Headless, Open, PHONE, Relay, State, Stock, Talk, WIDE, screen, talking,
        tree,
    };
    use native_contract::{FRAME, Look, Watched, keep_pace, time_limit};
    use native_surface::{Point, Wheel};

    /// The tree at scale.
    const LONG: State = tree(Stock::Many(5000));

    /// Where frames cost most, of all the states above: at the median the dialog with a filter, 0.27 ms, and in the
    /// slowest of twenty the long tree and the drawer, 0.9 ms (2026-12-22, the development laptop, in release).
    /// The signal flow at its limits costs more than these: 1.8 ms at the median and 2.0 in the slowest of twenty with a thousand
    /// jobs to choose from, and 2.7 and 3.0 with its events over it (2026-12-25, the same laptop, in release).
    const COSTLY: [State; 5] = [
        LONG,
        screen(WIDE, Open::Query),
        screen(PHONE, Open::Drawer),
        screen(WIDE, Open::Signals(Relay::Many)),
        screen(WIDE, Open::Events(Relay::Many)),
    ];

    #[test]
    fn a_tree_of_five_thousand_keeps_the_page_s_rules() {
        LONG.page::<Headless>();
    }

    on_egui!(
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
