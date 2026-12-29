//! A whole screen of the client, filled from `mikoshi-state`: the header, the contexts, a conversation, the
//! message to send, and what opens over them.
//!
//! Everything a person can use comes from the state: what there is and in which order, what each control says
//! and sends, what covers what, and where the focus goes. Here is only where it all stands.
//!
//! Each concern is a module of its own: what the state's controls are called here (`names`), the page the toolkit
//! asks for (`page`) and what it needs to keep the focus (`focus`), the state's outbox (`outbox`), the look
//! (`look`), and the drawing of each part: the header, the ways to the areas (`areas`), the side pane with the contexts or the
//! chats of all of them (`chats`), the main view, the open
//! dialog, and the help in it, what else lies over them (`over`),
//! each control (`controls`), the calls that wait for a person (`decisions`) and when a session scrolls as one with
//! them (`whole`), the messages over the one to send (`unsent`), what scrolls as one (`body`), and what is
//! kept of each place a person has been at (`places`). This module holds the screen's ids and commands,
//! and its frame: what the toolkit calls, in order.

mod actions;
mod answers;
mod areas;
mod body;
mod card;
mod chats;
mod controls;
mod copying;
mod decisions;
mod details;
mod dialog;
mod events;
mod faults;
mod filter;
mod focus;
mod header;
mod help;
mod icons;
mod item;
mod items;
mod look;
mod names;
mod origin;
mod outbox;
mod over;
mod page;
mod pane;
mod pdf;
mod picker;
mod places;
mod recording;
mod removal;
mod rules;
mod search;
mod session;
mod sessions;
mod signals;
mod stages;
mod unsent;
mod uploads;
mod view;
mod wave;
mod whole;

pub use decisions::SEEN;
pub use events::Act;
pub use names::rows;
pub use pdf::Leaf;

use self::areas::Rooms;
use self::events::EventLog;
use self::faults::Faults;
use self::focus::Filling;

use self::decisions::Given;
use self::items::Listing;
use self::look::{ROLES, offer, offered_sets, tell_of_look, wanted};
use self::outbox::{Ask, InPlace, Refused, Told};
use self::picker::Choosing;
use self::places::Place;
use self::search::Results;
use crate::{Feed, follow};
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::recording::Now;
use mikoshi_domain::id::{ContextId, MessageId, RuleId};
use mikoshi_domain::items::Item;
use mikoshi_domain::signals::LaneKind;
use mikoshi_domain::time::Timestamp;
use mikoshi_state::area::Area;
use mikoshi_state::command::{Command as Asked, Refusal};
use mikoshi_state::drafts::UnsentId;
use mikoshi_state::focus::{InDetails, InDialog, InHeader, InNotices, InPane, InView, Offer};
use mikoshi_state::handed::{Came, ListedId};
use mikoshi_state::location::Location;
use mikoshi_state::numbers::CallNumber;
use mikoshi_state::state::State;
use mikoshi_state::uploads::UploadId;
use mikoshi_state::view::View;
use native_catalog::{Event, Themes};
use native_components::layout::Breadth;
use native_components::tokens::Scheme;
use native_components::{
    Actions, Body, Command as Reading, Destination, EntryList, Grip, InPlayer, Lead, LeafRoom,
    LinkKey, Theme, Tree,
};
use native_frame::Effect;
use native_surface::{Backend, Color, Files, Input, Point, Rect};
use native_view::{Page, Pressing, Ui};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

/// What the client is called: the window's title, its frame's name for a tool, and the header's name.
pub const TITLE: &str = "Mikoshi";
/// How wide the contexts are, and a dialog at most, in em: layout, not tokens.
const PANE: f32 = 320.0 / 16.0;
const DIALOG: f32 = 56.0;

/// What there is to use, and the regions it's in.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    /// A control of the header.
    Header(InHeader),
    /// The way to an area, where the layout has one that always stands there.
    Area(Area),
    /// A control of the side pane.
    Pane(InPane),
    /// A control of the main view.
    View(InView),
    /// A control of the details of an item.
    Details(InDetails),
    /// A control of the open dialog.
    Dialog(InDialog),
    /// A control of a notice, by what the notice is about, so that it stays the same one as others come and go.
    Notice(InNotices),
    /// The button that opens the menu of the actions that have no room in their bar.
    More,
    /// The one that opens the menu of what has none in the header.
    HeaderMenu,
    /// The button that has the search's field take the header's row, where that has no room for it beside the others.
    ShowSearch,
    /// The one beside that field, which ends it.
    EndSearch,
    /// A region, or what says something.
    Region(Region),
    /// A link in the conversation.
    Link(LinkKey),
    /// What opens and folds a step of the conversation, by its message there.
    Fold(u64),
    /// A row of the help's table of keys, by its place there, or one of its cells, by its column.
    Key(usize, Option<usize>),
    /// An event of the signal flow, by its number among all that were read.
    Event(u64),
    /// A part of the bar of controls of the sound that is open.
    Player(InPlayer),
    /// The number of the page of a PDF that is read, in which another can be typed.
    PageNumber,
    /// Shows the pages of a PDF larger.
    Larger,
    /// Shows them smaller.
    Smaller,
    /// What selects by touch.
    Grip(Grip),
    /// What happened last, told to an accessibility tool and drawn nowhere; each is another, so that the same
    /// told twice is heard twice.
    Said(u64),
    /// Why the last thing asked for couldn't be done, drawn at the bottom; each refusal is another, for the same
    /// reason.
    Refused(u64),
}

/// What others are in, or that says something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Region {
    /// The header, across the top.
    Header,
    /// The side pane, docked or as a drawer.
    Pane,
    /// The ways to the areas, in the layouts that have them.
    Areas,
    /// The tree of contexts in the side pane.
    Contexts,
    /// The chats of every context, in the side pane or in a view of their own.
    Chats,
    /// That there are none, or that they are being read.
    NoChats,
    /// Why the chats that show aren't those that a person looks for.
    Unsought,
    /// What to do while they are listed beside the view and none is open.
    ChooseChat,
    /// The main view.
    View,
    /// The messages of the session shown.
    Conversation,
    /// The path of the context whose session shows.
    Path,
    /// That nothing has been said in the session yet.
    Empty,
    /// How the session stands, or why there is nothing to see.
    Standing,
    /// How the sub-agent's side that shows is read, beside how the session stands.
    ReadingSide,
    /// That the sub-agent whose side shows has ended. Each of these three is told by itself, as it comes to be so.
    EndedSide,
    /// What leads to the next call that waits, out of view: what comes moves nothing that a person reads.
    NextCall,
    /// What is said of a text of which only the beginning shows, at its end.
    Below,
    /// By which filters a search was asked.
    Summary,
    /// Why a search was by words alone.
    Lexical,
    /// An item or a match of the list that can't be read, by its place there.
    Damaged(usize),
    /// The heading over the sessions of a context.
    Sessions,
    /// The items, the sessions or the matches themselves, which scroll beneath all that stands over them.
    Listed,
    /// What is to be known of a copy of the item's file that opens in another program, and how that stands.
    Copied,
    /// That a message is on its way.
    Sending,
    /// Why the items or the sessions, or more of these, can't be read, or a search failed.
    Unlisted,
    /// The details of the item that shows, beside its content or over it.
    Details,
    /// Whose they are, where they take the whole window.
    DetailsOf,
    /// What the tab of them has that shows.
    Panel,
    /// The dimmed ground beside them, which closes them.
    Ground,
    /// What there is to say of the item that shows, by its place among that: its kind, when it was added.
    Fact(usize),
    /// Why nothing is heard of them, or nothing known.
    Unheard,
    /// One of them, by its place among the five. It is told as one text.
    Stage(usize),
    /// A part of that.
    StagePart(usize, StagePart),
    /// How the read of the signal flow stands. It is told as that changes.
    Reading,
    /// How many events it read, which is told where it stands and never by itself.
    Counted,
    /// The name of the job's file whose lanes show.
    File,
    /// How many jobs wait, and for how long.
    Queue,
    /// What was tried again.
    Retries,
    /// The lanes of the job.
    Lanes,
    /// The axis over them, which a tool isn't told of: each lane says when it was.
    Axis,
    /// One of the lanes. It is told as one text.
    Lane(LaneKind),
    /// A part of that.
    LanePart(LaneKind, LanePart),
    /// The heading over where the analysis that shows came from.
    Origin,
    /// What is said of that, by its row there and its place in the row. The first of a row names it.
    OriginRow(usize, usize),
    /// What says of an item that can't be shown what it is, and hands it over.
    Card,
    /// What it is.
    CardHead,
    /// What there is to do about it.
    CardMore,
    /// What is to be known of a recording as it plays, over its bar.
    CardNote,
    /// Which search led a person to that item.
    FoundBy,
    /// Whose words the passage has.
    AsRead,
    /// The passage of it that the search found.
    Passage,
    /// What the reading of the item left out, or still has to do, beneath its actions.
    Unwhole,
    /// The picture in the item that shows.
    Picture,
    /// The pages of the PDF in it, as one: a tool can read none of them.
    Pages,
    /// Which of them is read, on the line beneath them.
    PageRead,
    /// That what was typed for its number is no page.
    NoPage,
    /// Why that page can't be shown, or that it may lack letters.
    PageNote,
    /// That the PDF is damaged.
    Damage,
    /// How the download of the item that shows stands, beneath what asks for it.
    Saved,
    /// Why the last message wasn't sent, or the last answer ended before its time.
    Failure,
    /// The messages that stand over the one to send.
    Beside,
    /// One of those that weren't sent: its text, and why.
    Unsent(UnsentId),
    /// One that waits in the service's queue: its text, and how it waits.
    Queued(MessageId),
    /// One in the queue that can't be read, by its place among those.
    UnreadQueued(usize),
    /// The message on its way there.
    Queueing,
    /// The calls that wait for a person's decision, at the end of the conversation.
    Decisions,
    /// One of these, with what can be chosen on it.
    Ask(CallNumber),
    /// What one would do: its arguments, whole. It is told as one text.
    Asked(CallNumber),
    /// A part of that.
    AskedPart(CallNumber, AskedPart),
    /// How many of them are chosen on.
    Count,
    /// The list of notices, when it is open.
    Notices,
    /// That the service can't be reached now, atop the main view.
    Unreachable,
    /// The same in a word, in the header, where it shows however the view is scrolled. It leads to what is said atop the view.
    NotUpdating,
    /// That the client only reads at this service, atop the main view.
    ReadOnly,
    /// What says of the last rename or move that it was done, with the button that takes it back.
    Altered,
    /// The open dialog.
    Dialog,
    /// That the signal flow read no event yet.
    NoEvents,
    /// How many it read, under the list of them.
    EventsRead,
    /// The part of the open dialog between its header and its foot, which scrolls.
    Body,
    /// What the open dialog is about, and why it couldn't go ahead.
    Subject,
    /// What goes with what the open dialog deletes, or loses it.
    Costs,
    /// The tree to choose a context from in the open dialog.
    Targets,
    /// Which context is chosen in it.
    Chosen,
    /// The place to drop files.
    Drop,
    /// Why the last ask for files, or the last drop, brought none.
    NoFiles,
    /// How many files wait for the person's word, and where they would go.
    Listing,
    /// That files are over the window, and what a drop does with them.
    Over,
    /// What wasn't taken of what was dropped or picked, and why.
    NotTaken,
    /// The name of a file that waits for the person's word.
    Waiting(ListedId),
    /// How many uploads there are of each kind.
    Tally,
    /// An upload: its file's name, and how it stands.
    Upload(UploadId),
    /// Why the open dialog's last attempt failed.
    Trouble,
    /// How the answer of a turn begins.
    Answer(u32),
    /// That it is saved, before the link to what it was saved as.
    SavedAs(u32),
    /// The heading over a context's own tool rules.
    OwnRules,
    /// That it has none.
    NoOwnRules,
    /// The heading over the rules of the contexts above it.
    InheritedRules,
    /// That there are none.
    NoInheritedRules,
    /// Which context above the rules that follow are on.
    RulesFrom(ContextId),
    /// A tool rule.
    Rule(RuleId),
    /// A tool rule that can't be read, by its place among those.
    UnreadRule(usize),
    /// Which of several rules decides.
    Decides,
    /// What was done last to the rules.
    LastRule,
    /// The heading over the rule being written.
    NewRule,
    /// That the rules are being read.
    ReadingRules,
    /// Why they can't be read.
    Unruled,
    /// The heading over the settings of the look.
    Theme,
    /// The heading over the settings of the keyboard.
    Keyboard,
    /// The help's list of keys.
    Keys,
    /// What the help says of screen readers.
    Note,
}

/// What there is to read of a stage of an ingest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StagePart {
    /// What it is called.
    Name,
    /// How it stands.
    Standing,
    /// When it began or ended, and how long it took.
    When,
    /// Which attempt it is, after the first.
    Attempt,
    /// More about it: the machine that does it, or how many batches there are.
    Note,
    /// Why it failed, or the attempt before did.
    Reason,
}

/// What there is to read of a lane of the signal flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LanePart {
    /// What it is called.
    Name,
    /// Its track, whose text says when what is on it was.
    Track,
    /// What it comes to.
    Summary,
}

/// What there is to read of a call that waits for a decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AskedPart {
    /// What there is to know before its arguments, by its place among that.
    Note(usize),
    /// The same, where that is a warning.
    Warning(usize),
    /// Its arguments.
    Given,
    /// Why it can't be decided yet.
    Later,
    /// Why it can't be decided at all.
    Twice,
    /// What the buttons that decide it do, or what was chosen by them.
    Line,
    /// That it no longer waits.
    Gone,
}

/// What a person can do here.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// What the state offers, or why it doesn't.
    Mikoshi(Box<Offer>),
    /// Something in the conversation.
    Conversation(Reading),
    /// Something among the events.
    Event(Act),
    /// Something with the pages of a PDF.
    Pages(Leaf),
    /// Files that came from outside: dropped, or picked in the system's dialog.
    Files(Files),
    /// Ends telling why the last thing couldn't be done.
    EndRefusal,
    /// Goes to why what shows isn't kept up to date, atop the main view.
    ShowUnreachable,
    /// Goes to what was last done to the context, atop the main view, where Undo's key was pressed and that is out of view.
    ShowAltered,
    /// Has the header back in its place, where the search had its row.
    EndSearch,
    /// Leads to this call, which waits out of view. Sending it twice is safe.
    ToCall(CallNumber),
    /// Closes the window.
    Quit,
    /// Reads the sets again and offers what is there now, as when a file of them changed. Sending it twice is safe.
    ReadSets,
    /// Notes the scheme the system prefers now, which shows where a person chose the system's. Sending it twice is safe.
    Prefer(Scheme),
    /// What a control does as the focus lands on it: a tree's row becomes the current one (selection follows focus),
    /// a field leaves no text selected elsewhere, and the view's is noted for coming back to.
    /// Beside it is what is gone that the focus fell there from.
    Focused(Id, Option<Id>),
}

/// How far out of every window something is that nobody sees.
const AWAY: f32 = 10_000.0;

/// The whole client screen: the header, the contexts, a conversation, the message to send, and what opens over
/// them, over a [`Feed`] of the state.
pub struct Screen<F> {
    feed: F,
    /// When the window's clock began, by which the state is told moments.
    began: Instant,
    /// What the last frame was drawn with, made from the settings at its start.
    theme: Theme,
    themes: Themes,
    /// The system's scheme, which the setting `System` follows.
    system: Scheme,
    /// Whether nothing is to move that needn't, for a person who wants less motion.
    wants_less_motion: bool,
    tree: Tree<Id>,
    /// The tree to choose a context from, in a dialog that has one.
    choosing: Option<Choosing>,
    /// The context whose row the tree was last asked to bring into view.
    selected_in_tree: Option<ContextId>,
    /// The chats in the side pane, and where each goes in the list.
    chats: EntryList<Id>,
    chats_at: RefCell<Option<Rc<chats::Places>>>,
    /// The place that shows, and those a person may come back to.
    here: Place,
    places: Vec<Place>,
    /// Whether the boxes of its layouts show, with their names.
    shows_boxes: bool,
    /// What had the focus in a place that has just come back, until the toolkit is asked to give it back.
    returned: Option<Id>,
    /// The menu that the focus went into with an action that had no more room, and that action. It comes back to that once it
    /// shows again. One for every bar.
    left_for_menu: Option<(Id, Id)>,
    /// How much of the header there is room for.
    head: header::Head,
    /// Where the screen itself has the focus go, until the toolkit is asked for it.
    goes_to: Option<Effect<Id>>,
    /// What scrolls of the open dialog, or of the last one, by [which](State::dialogs) that is.
    body: (u64, Body<Id>),
    /// What the system is to be asked, in order: of its dialog for files, and of the clipboard.
    asks: Vec<Ask>,
    /// What the system's dialog last asked a place for, until its answer. Whether one is open, the backend knows alone.
    placing: Option<Box<Item>>,
    /// Whether files are over the window, which a drop may bring.
    is_over: bool,
    /// Where the sheet of a dialog ends whose foot has to stay in its place: that dialog, the window's size, and the edge.
    foot: Option<(u64, Point, f32)>,
    /// What has come to the open upload dialog and is still to be brought into view.
    came: Option<Came>,
    /// Whether why something failed has just come to the open dialog, which brings that into view.
    has_trouble_come: bool,
    /// What the view said of itself in the last frame.
    was_in_place: InPlace,
    /// Which line with Undo the person saw in the last frame, by [its edition](State::altered_edition): its key asks by that of
    /// the one that is there now, so that no other passes for it. It is noted as that is painted.
    altered_seen: Cell<Option<u64>>,
    /// The field of the open dialog that the person is at.
    filling: Filling,
    /// Why the last thing that was asked for couldn't be done, until something else is asked for, a person types on, or
    /// what is told holds no more.
    refusal: Told,
    /// What that is told of, where it can come to hold no more.
    refused: Option<Refused>,
    /// What happened last that a person is to hear of.
    said: Told,
    /// Where the palette of this name fails the check, as the settings list it. Kept, since the check resolves the
    /// palette in each scheme, about 2 ms; out of date when the palette chosen or the sets read change.
    warnings: Option<(String, Option<String>)>,
    /// What the items on view say, and where each goes.
    listing: RefCell<Option<Rc<Listing>>>,
    /// What the matches on view say, and where each goes.
    results: RefCell<Option<Rc<Results>>>,
    /// What the calls that show were given, set out and laid out once for each.
    given: RefCell<Vec<Rc<Given>>>,
    faults: Faults,
    /// Since when the calls that wait are read again before the decisions on them go.
    checks_since: Option<Timestamp>,
    /// How the recording that shows stands in this frame.
    stands: Option<Now>,
    /// The events in their dialog, or in the last one.
    events: EventLog,
    /// The moment that the frame is of, from its start.
    now: Timestamp,
    /// What can be done with what shows, as the bar has room for it.
    actions: Actions<Id>,
    /// How wide and high the window is, and how a press in it stands.
    wide: f32,
    high: f32,
    pressing: Pressing,
}

impl<F: Feed> Screen<F> {
    /// The screen over `feed`, with the sets of `themes`; `system` is the scheme the system prefers, as far as is
    /// known by then, and [`Self::prefer`] says it anew.
    pub fn new(feed: F, themes: Themes, system: Scheme) -> Self {
        let (mut feed, mut themes) = (feed, themes);
        themes.state(ROLES);
        let _ = feed.run(offer(offered_sets(themes.catalog())));
        let wanted_now = wanted(feed.state().settings(), system);
        themes.choose(&wanted_now);
        let theme = Theme::new(&themes.resolved(&wanted_now), wanted_now.text, 1280.0);
        for Event::Told(told) in themes.events() {
            let _ = feed.run(tell_of_look(told));
        }
        let here = Place::new(feed.state());
        let now = feed.now();
        let mut client = Self {
            feed,
            began: Instant::now(),
            theme,
            themes,
            system,
            wants_less_motion: false,
            tree: Tree::new("contexts"),
            choosing: None,
            selected_in_tree: None,
            chats: EntryList::new(chats::CHATS),
            chats_at: RefCell::new(None),
            here,
            places: Vec::new(),
            shows_boxes: false,
            returned: None,
            left_for_menu: None,
            head: header::Head::default(),
            goes_to: None,
            body: (0, Body::new(body::BODY)),
            asks: Vec::new(),
            placing: None,
            is_over: false,
            came: None,
            has_trouble_come: false,
            was_in_place: InPlace::default(),
            altered_seen: Cell::default(),
            foot: None,
            filling: Filling::default(),
            refusal: Told::default(),
            refused: None,
            said: Told::default(),
            warnings: None,
            listing: RefCell::new(None),
            results: RefCell::new(None),
            given: RefCell::default(),
            faults: Faults::default(),
            checks_since: None,
            stands: None,
            events: EventLog::new(0),
            now,
            actions: Actions::default(),
            wide: 1280.0,
            high: f32::INFINITY,
            pressing: Pressing::default(),
        };
        client.settle();
        client
    }

    /// Shows the boxes of its layouts over them, each with its name, as a browser's inspector does: for whoever works on it.
    /// It is so from the first frame on or never, since what is laid out is kept.
    #[must_use]
    pub fn with_boxes(mut self) -> Self {
        self.shows_boxes = true;
        self
    }

    /// What went wrong in the program itself as it drew, each once, for its owner to record: a control that a layout had
    /// left out, and was given a place at its end. A debug build panics instead.
    pub fn take_faults(&mut self) -> Vec<String> {
        self.faults.take()
    }

    /// Everything the screen shows.
    pub fn state(&self) -> &State {
        self.feed.state()
    }

    /// Gives back the feed, for its owner to shut down.
    pub fn into_feed(self) -> F {
        self.feed
    }

    /// The feed, for its owner to set what it answers, as a stand-in service or a measurement does. A person's
    /// command goes through [`Self::ask`], which says why it was refused and takes in what follows.
    pub fn feed_mut(&mut self) -> &mut F {
        &mut self.feed
    }

    /// What the last frame was drawn with, for tests.
    #[cfg(feature = "testing")]
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// The conversation as it is shown, for tests.
    #[cfg(feature = "testing")]
    pub fn transcript(&self) -> &native_components::Transcript<Id> {
        &self.here.transcript
    }

    /// Notes the scheme the system prefers, which the next frame shows where a person chose the system's.
    pub fn prefer(&mut self, scheme: Scheme) {
        self.system = scheme;
    }

    /// Notes whether a person wants less motion, which the next frame shows.
    pub fn less_motion(&mut self, is_wanted: bool) {
        self.wants_less_motion = is_wanted;
    }

    /// Runs `command` as a control asks for it, with what the client does around it.
    pub fn ask(&mut self, command: Asked) {
        if command == Asked::ShowSettings {
            // A set a person added since shows in the list.
            self.read_sets();
        }
        match self.feed.run(command.clone()) {
            Ok(()) => {
                self.refusal.clear();
                self.refused = None;
            }
            Err(refusal) => self.tell_refused(refusal, Some(command)),
        }
        self.settle();
    }

    /// Follows a link of the conversation's: a place of this client's opens here, as a citation's item does, and a page
    /// of the web in the person's browser. The transcript has decided that it can be followed.
    fn open(&mut self, lead: &Lead, backend: &mut dyn Backend) {
        match lead.to() {
            Destination::Page(page) => backend.visit(page),
            Destination::Own(path) => match Location::read(path) {
                Location::Unknown(_) => {}
                place => self.ask(Asked::Open(place)),
            },
        }
    }

    /// Brings the place and the conversation shown to what the state has, as each frame does.
    fn follow(&mut self) {
        self.follow_step();
        self.follow_picker();
        self.follow_events();
        let here = &mut self.here;
        let state = self.feed.state();
        if let View::Item(view) = state.view() {
            let content = view.content();
            if let Some((pdf, content)) = state.pdf().zip(content) {
                let sizes = Arc::clone(pdf.sizes());
                let shape = move |page: usize, room: LeafRoom| {
                    let size = sizes.get(page);
                    size.map_or((1, 1), |it| it.shown_in(pdf::room(room)))
                };
                here.leaves.set(content.of(), pdf.sizes().len(), shape);
            }
            if let Some(Preview::Text(text)) = content.and_then(|it| it.shown().shown()) {
                follow::read(text, &mut here.read, &mut here.transcript);
            }
        } else {
            follow::follow(state, &mut here.shown, &mut here.transcript);
        }
        self.turn();
    }

    fn settle(&mut self) {
        self.feed.settle();
        self.tell_of_areas();
        self.follow();
        self.end_refusal();
    }
}

impl<F: Feed> native_frame::App for Screen<F> {
    type Id = Id;
    type Command = Command;

    fn ground(&self) -> Option<Color> {
        Some(self.theme.bg.base)
    }

    fn begin(&mut self, input: &Input, pressing: Pressing, backend: &mut dyn Backend) {
        let is_wide = Breadth::of(input.size.0) == Breadth::Wide;
        if self.feed.state().is_wide() != is_wide {
            let _ = self.feed.run(Asked::SetWide(is_wide));
        }
        self.pressing = pressing;
        (self.wide, self.high) = input.size;
        self.see_pages(input.time);
        self.end_over(input);
        self.press_on(input);
        self.say_of_left();
        self.settle();
        // What shows as gone was there for this, and goes after it.
        let chat = self.feed.state().shown_chat();
        let waits = chat.is_some_and(|it| it.count_waiting() > 0);
        let here = &mut self.here;
        here.turned
            .asks
            .see(input, &here.cards, (here.focus.as_ref(), waits));
        self.now = self.feed.now();
        self.checks_since = self
            .is_checking()
            .then(|| self.checks_since.unwrap_or(self.now));
        self.look_at_recording();
        self.fit_bars(backend);
    }

    fn page(&self) -> Page<'_, Id, Command> {
        self.declare()
    }

    fn run(&mut self, command: Command, backend: &mut dyn Backend) {
        match command {
            Command::Mikoshi(offer) => match *offer {
                // One that can't be done is shown as such, and some keys have nowhere to show it.
                Ok(command) => self.ask(command),
                // Enter in what isn't filled in yet does nothing, as on the web: its button says what is missing.
                Err(Refusal::Unfinished(_)) => {}
                Err(refusal) => self.tell_refused(refusal, None),
            },
            Command::Conversation(command) => {
                let left = self.here.transcript.run(command, backend);
                if let Some(Reading::Open(lead)) = left {
                    self.open(&lead, backend);
                }
            }
            Command::Event(act) => self.act_on_events(act),
            Command::Pages(leaf) => self.leaf(leaf),
            Command::Files(files) => self.take_files(files),
            Command::EndRefusal => self.refusal.clear(),
            Command::ShowUnreachable => {
                self.goes_to = Some(Effect::Focus(Id::Region(Region::Unreachable)));
            }
            Command::ShowAltered => self.goes_to = Some(Effect::Focus(Id::Region(Region::Altered))),
            Command::EndSearch => {
                self.end_search();
                self.goes_to = Some(Effect::Focus(Id::ShowSearch));
            }
            Command::ToCall(call) => {
                self.here.cards.lead(call);
                self.goes_to = Some(Effect::Focus(Id::Region(Region::Ask(call))));
            }
            Command::Quit => backend.close(),
            Command::ReadSets => self.read_sets(),
            Command::Prefer(scheme) => self.prefer(scheme),
            Command::Focused(id, from) => self.focused(&id, from.as_ref()),
        }
        self.look_at_recording();
        self.fit_bars(backend);
    }

    fn events(&mut self) -> Vec<Effect<Id>> {
        self.take_events()
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        let window = ui.window();
        self.altered_seen.set(None);
        self.ask_system(ui.backend);
        let theme = self.theme.clone();
        ui.backend.fill(window, 0.0, theme.bg.base);
        let header = self.header(ui, window);
        let view = Rect {
            top: header,
            ..window
        };
        let Rooms { areas, pane, view } = self.rooms(ui.backend, view);
        if let Some(areas) = areas {
            self.areas(ui, areas);
        }
        if let Some(pane) = pane {
            self.pane(ui, pane);
            let line = Rect::new(pane.right - 1.0, pane.top, pane.right, pane.bottom);
            ui.backend.fill(line, 0.0, theme.rule);
        }
        if self.is_covered(window) {
            // It keeps its places for when it comes back, and nothing of it shows: so what moves in it asks for no frame either.
            let nowhere = Rect::sized(Point::new(-AWAY, -AWAY), 0.0, 0.0);
            ui.within(nowhere, |ui| self.view(ui, view));
        } else {
            self.view(ui, view);
        }
        if self.feed.state().shows_notices() {
            self.notices(ui, window, header);
        }
        self.show_details_over(ui, window);
        if self.feed.state().has_drawer() && self.feed.state().shows_contexts() {
            // All of the window, as the web client's.
            self.pane(ui, window);
        }
        if self.feed.state().dialog().is_some() {
            self.dialog(ui, window);
        }
        self.refusal(ui, window, view);
        self.over(ui, window);
        // The tree is told of what was drawn; what comes from here on, as of a letter that was typed, is the next frame's.
        self.refusal.stand(ui.time());
        if let Some(left) = self.said.was_told(ui.time()) {
            ui.backend.wake_after(left);
        }
        let turns = self.turns_in().into_iter();
        for left in turns.chain(self.filling.says_in(self.pressing)) {
            ui.backend.wake_after(left);
        }
        self.was_in_place = self.in_place();
    }
}
