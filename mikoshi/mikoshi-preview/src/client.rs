//! The client's own screen, [`mikoshi_screens::Screen`], on made-up answers given at once, with what a
//! measurement does to it. Only the fixture and the bench are the demonstration's; the screen is the client's.

use crate::bench::{Bench, Measure};
use crate::contexts::{REFUSED, Service, Stock};
use crate::item::{Held, Shows};
use crate::keeping::Keeping;
use crate::paper::Paper;
use crate::rules::Ruling;
use crate::search::{Texts, Went};
use crate::session::{self, ANSWER, PIECE, QUESTION, Talk};
use crate::signals::{self, Relay};
use crate::upload::Adding;
use mikoshi_domain::chat::answer::{Ending, Reason, Update};
use mikoshi_domain::chat::turn::Part;
use mikoshi_domain::content::Preview;
use mikoshi_domain::content::recording::Recording;
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::id::ContextId;
use mikoshi_domain::time::{Timestamp, Zone};
use mikoshi_fixture::chat::called;
use mikoshi_screens::Feed;
use mikoshi_screens::screen::rows;
pub use mikoshi_screens::screen::{Command, Id, Leaf, Region};
use mikoshi_state::command::{Choice, Command as Asked, Field, FilterEdit, Refusal, Task};
use mikoshi_state::details::Tab;
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Heard, Listen, Request, Source, Trouble};
use mikoshi_state::settings::{self, Scheme, Setting, Settings, TextSize};
use mikoshi_state::state::{Event as Happened, Start, State};
use mikoshi_state::tree::{RowKey, TreeId};
use mikoshi_state::view::View;
use native_catalog::{Source as Whose, Themes};
use native_components::{Enlarge, Scroll};
#[cfg(test)]
use native_components::{Theme, Transcript};
use native_core::error::Error as ServiceError;
use native_frame::Effect;
use native_interface::{Key, Many as _};
use native_surface::{Backend, Color, Input};
use native_view::{Page, Pressing, Ui};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// What became of a rename since.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Since {
    /// Nothing: it can be taken back.
    Nothing,
    /// It was taken back.
    Undone,
    /// No answer came as it was taken back, and it wasn't: it can be tried again.
    Failed,
    /// Another client changed the context too.
    Overtaken,
}

/// How the looking for a chat goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Finding {
    /// Some are found, in a context that was chosen.
    Some,
    /// None is there.
    Nothing,
    /// The context is being chosen.
    Within,
}

/// What is open when it starts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Open {
    /// Nothing.
    #[default]
    Nothing,
    /// The side pane, as a drawer.
    Drawer,
    /// The dialog that makes a context.
    Dialog,
    /// The dialog, for a context that a filter fills.
    Query,
    /// The same, after the service refused the second of its conditions.
    Refused,
    /// The dialog that renames a context.
    Rename,
    /// A context that was just renamed, with what became of that since.
    Renamed(Since),
    /// The dialog that moves a context, with one chosen to move it into.
    Move,
    /// The dialog that deletes a context, which the service has counted what is below.
    Delete,
    /// The list of notices.
    Notices,
    /// What a person can choose about the client.
    Settings,
    /// The keys.
    Help,
    /// The item with this in it, in place of the conversation.
    Item(Held),
    /// The same, as it couldn't be read again.
    OldItem(Held),
    /// The same, and it is tried again.
    TryingItem(Held),
    /// A file that a search led to, by this text.
    Found(Texts),
    /// A search that went like this.
    Search(Went),
    /// The filters of that search.
    Filters(Went),
    /// The upload dialog, with this in it.
    Upload(Adding),
    /// The dialog of tool rules, which stands like this.
    Rules(Ruling),
    /// The dialog of the conversation's answers, which stands like this.
    Answers(Keeping),
    /// The chats of a context.
    Chats,
    /// Those of every context.
    AllChats,
    /// The same, as a person looks for some of them.
    SomeChats(Finding),
    /// A first message that is being written in a context, which another client has deleted since.
    CutOff,
    /// What was there as the service went away.
    Away,
    /// Two messages that weren't sent, over a third that is being written.
    Unsent,
    /// Every call but one is decided: a press on that one sends them all.
    Chosen,
    /// It was pressed, and the calls are being read again before the decisions go.
    Checking,
    /// The first call was decided elsewhere as it showed, and one has come.
    Passed,
    /// Those choices were sent, and no answer came.
    Doubted,
    /// The sub-agent's side of the session, whose call waits.
    Side,
    /// This one of the sub-agents.
    Agent(Shown),
    /// A session that was deleted while a message was written in it, and another one had come back.
    Gone,
    /// A session that is refused since a message was begun in it.
    Barred,
    /// The dialog that makes a context a filter fills, whose place another client has deleted as it was sent.
    Kept,
    /// The signal flow, which has read this.
    Signals(Relay),
    /// The events of that.
    Events(Relay),
}

/// How the sub-agent stands whose side shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shown {
    /// It ended while a message was being written to it.
    Ended,
    /// It works, and its side isn't read yet.
    Unread,
    /// It failed, and has a long name.
    Failed,
    /// It has a name that only its last word tells from the next one's.
    Summer,
    /// The next one.
    Winter,
    /// Its side couldn't be read, and it has a long name.
    Lost,
    /// The session has none like it.
    Nobody,
}

impl Default for Options {
    /// A wide, light window on the made-up conversation, with nothing open.
    fn default() -> Self {
        Self {
            stock: Stock::Some,
            talk: Talk::default(),
            open: Open::default(),
            location: session::location().unwrap_or(Location::HOME),
            is_wide: true,
            system: native_components::tokens::Scheme::default(),
            settings: Settings::default(),
            wants_less_motion: false,
            shows_boxes: false,
            measure: None,
        }
    }
}

/// What it starts with.
#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub stock: Stock,
    pub talk: Talk,
    pub open: Open,
    /// Where it opens.
    pub location: Location,
    pub is_wide: bool,
    /// The scheme the system prefers.
    pub system: native_components::tokens::Scheme,
    /// What the person chose before.
    pub settings: Settings,
    /// Whether the person wants less motion.
    pub wants_less_motion: bool,
    /// Whether the boxes of the layouts show.
    pub shows_boxes: bool,
    pub measure: Option<Measure>,
}

/// How many pages are drawn before a frame at the most.
const PAGES: usize = 32;

/// The made-up service, which answers what the state waits for at once.
pub struct Fixture {
    /// Everything the screen shows.
    state: State,
    /// What answers it.
    service: Service,
    /// How the PDF stands in the item that shows, where that has one.
    paper: Option<Paper>,
}

impl Feed for Fixture {
    fn state(&self) -> &State {
        &self.state
    }

    fn run(&mut self, command: Asked) -> Result<(), Refusal> {
        let is_recordings = matches!(command, Asked::Recording(_));
        self.state.run(command)?;
        if is_recordings {
            self.hear_recording();
        }
        Ok(())
    }

    fn settle(&mut self) {
        let service = &self.service;
        self.state.settle_with(|request| service.answer(request));
        // More pages than are ever wanted at once.
        for _ in 0..PAGES {
            let is_page = |it: &Listen| matches!(it.source, Source::Page(_));
            let Some(listen) = self.state.listens().into_iter().find(is_page) else {
                return;
            };
            let Source::Page(page) = &listen.source else {
                return;
            };
            let Some(came) = self.paper.and_then(|it| it.draw(page)) else {
                return;
            };
            self.state.hear(&listen, Heard::Page(came));
        }
    }

    fn events(&mut self) -> Vec<Happened> {
        self.state.events()
    }

    fn now(&self) -> Timestamp {
        signals::now()
    }
}

impl Fixture {
    /// Hears what the recording that shows tells, within the press that it tells it of.
    pub(crate) fn hear_recording(&mut self) {
        let is_recording = |it: &Listen| matches!(it.source, Source::Recording(_));
        let Some(listen) = self.state.listens().into_iter().find(is_recording) else {
            return;
        };
        // It is looked at as a frame does, which finds an end.
        let _ = self.state.recording().map(Recording::now);
        if let Source::Recording(ear) = &listen.source
            && let Poll::Ready(told) =
                pin!(ear.told()).poll(&mut Context::from_waker(Waker::noop()))
        {
            self.state.hear(&listen, Heard::Recording(told));
        }
    }
}

/// The client's screen on the made-up service, with a bench where one measures it.
pub struct Client {
    pub(crate) screen: mikoshi_screens::Screen<Fixture>,
    bench: Option<Bench>,
    /// What is still to come of a bench's answer.
    answer: std::vec::IntoIter<char>,
    /// In how many frames another client decides the first call that waits, and this one reads the session again.
    reads_again: Option<u8>,
    /// The tab at which the details of the item are opened: at once, and again where the first frame has them over it.
    details: Option<Tab>,
}

/// How many frames show a call before it goes: the first finds its place.
const SHOWN: u8 = 4;

impl Client {
    pub(crate) fn new(options: Options, themes: Themes, adapter: &str) -> Self {
        let held = match options.open {
            Open::Item(held) | Open::OldItem(held) | Open::TryingItem(held) => Some(held),
            Open::Found(Texts::Record) => Some(Held::Strange),
            Open::Found(_) => Some(Held::Word(None)),
            _ => None,
        };
        let went = match options.open {
            Open::Search(went) | Open::Filters(went) => Some(went),
            Open::Found(texts) => Some(Went::Found(texts)),
            _ => None,
        };
        let ruling = match options.open {
            Open::Rules(ruling) => Some(ruling),
            _ if matches!(
                options.talk,
                Talk::Asking | Talk::Reaching | Talk::Waiting(_) | Talk::Strange | Talk::Huge
            ) =>
            {
                Some(Ruling::Nothing)
            }
            _ => None,
        };
        let keeping = match options.open {
            Open::Answers(keeping) => Some(keeping),
            _ => None,
        };
        let mut start = Start {
            // By nothing: what a copy came to is made up.
            opens_copies: true,
            location: held
                .filter(|_| !matches!(options.open, Open::Found(_)))
                .and_then(|_| Held::location())
                .or_else(|| went?.location())
                .or_else(|| match options.open {
                    Open::Agent(Shown::Unread) => session::side(Some(session::UNREAD)),
                    Open::Agent(Shown::Failed | Shown::Lost) => {
                        session::side(Some(session::FAILED))
                    }
                    Open::Agent(Shown::Summer) => session::side(Some(session::SUMMER)),
                    Open::Agent(Shown::Winter) => session::side(Some(session::WINTER)),
                    Open::Agent(Shown::Nobody) => session::side(Some(session::NOBODY)),
                    Open::Signals(_) | Open::Events(_) => Some(Location::Signals),
                    Open::AllChats | Open::SomeChats(_) => Some(Location::Chats),
                    _ => None,
                })
                .or_else(|| {
                    let context = options.location.context()?;
                    let is_it = matches!(options.open, Open::CutOff | Open::Chats);
                    is_it.then_some(Location::Sessions(context))
                })
                .unwrap_or(options.location),
            is_wide: options.is_wide,
            ..Start::in_zone(Zone::UTC)
        };
        start.left.settings = options.settings;
        let feed = Fixture {
            state: State::new(start),
            service: Service::talking(options.stock, options.talk, (held, went), (ruling, keeping)),
            paper: match held {
                Some(Held::Pdf(paper)) => Some(paper),
                Some(Held::Copied(copy)) => match copy.held() {
                    Held::Pdf(paper) => Some(paper),
                    _ => None,
                },
                _ => None,
            },
        };
        if options.open == Open::Agent(Shown::Lost) {
            feed.service.lose_side();
        }
        if options.open == Open::Chats {
            feed.service.list_chats();
        }
        let mut screen = mikoshi_screens::Screen::new(feed, themes, options.system);
        screen.less_motion(options.wants_less_motion);
        let mut client = Self {
            screen: match options.shows_boxes {
                true => screen.with_boxes(),
                false => screen,
            },
            bench: options.measure.map(|measure| Bench::new(measure, adapter)),
            reads_again: None,
            details: None,
            answer: Vec::new().into_iter(),
        };
        let opening: &[Asked] = match options.open {
            Open::Nothing | Open::Item(_) | Open::OldItem(_) | Open::TryingItem(_) => &[],
            Open::Found(_) | Open::Search(_) => &[],
            Open::CutOff | Open::Chats | Open::AllChats | Open::Away | Open::Unsent => &[],
            Open::SomeChats(_) => &[],
            Open::Gone | Open::Barred => &[],
            Open::Chosen
            | Open::Checking
            | Open::Passed
            | Open::Doubted
            | Open::Side
            | Open::Agent(_) => &[],
            Open::Signals(_) | Open::Events(_) => &[],
            Open::Filters(_) => &[Asked::Begin(Task::FilterSearch)],
            Open::Drawer => &[Asked::ToggleContexts],
            Open::Dialog => &[Asked::Begin(Task::CreateContext)],
            Open::Query => &[
                Asked::Begin(Task::CreateContext),
                Asked::ChooseKind(mikoshi_state::command::Kind::Query),
            ],
            Open::Refused | Open::Kept => &[
                Asked::Begin(Task::CreateContext),
                Asked::ChooseKind(mikoshi_state::command::Kind::Query),
                Asked::EditFilter(FilterEdit::Add),
            ],
            Open::Rename | Open::Renamed(_) => &[Asked::Begin(Task::RenameContext)],
            Open::Move => &[Asked::Begin(Task::MoveContext)],
            Open::Delete => &[Asked::Begin(Task::DeleteContext)],
            Open::Notices => &[Asked::ToggleNotices],
            Open::Settings => &[Asked::ShowSettings],
            Open::Help => &[Asked::ShowHelp],
            Open::Upload(_) => &[Asked::Begin(Task::Upload)],
            Open::Rules(_) => &[Asked::Begin(Task::EditRules)],
            Open::Answers(_) => &[Asked::Begin(Task::Answers)],
        };
        if matches!(options.open, Open::Answers(_)) {
            // There has to be something to save.
            client.screen.feed_mut().settle();
        }
        for command in opening {
            client.ask(command.clone());
        }
        match options.open {
            Open::Refused | Open::Kept => {
                let is_kept = options.open == Open::Kept;
                let last = if is_kept { "invoice" } else { REFUSED };
                let fields = [Field::Name, Field::Condition(0), Field::Condition(1)];
                for (field, text) in fields.into_iter().zip(["Records", "record", last]) {
                    client.ask(Asked::Write(field, text.to_owned()));
                }
                if is_kept {
                    client.screen.feed_mut().service.lose();
                }
                client.confirm();
                if is_kept {
                    client.screen.feed_mut().settle();
                }
            }
            Open::Move => {
                let into = match client.state().dialog() {
                    Some(Dialog::MoveContext { to, .. }) => Some(to.tree()),
                    _ => None,
                };
                let into = into.and_then(|tree| tree.rows().last().map(|row| row.key));
                if let Some(RowKey::Context(into)) = into {
                    client.ask(Asked::ChooseParent(into));
                }
            }
            Open::Delete => client.confirm(),
            Open::SomeChats(finding) => client.find_chats(finding),
            Open::Renamed(since) => client.rename(since),
            Open::Upload(adding) => client.add_files(adding),
            Open::Rules(ruling) => client.rule(ruling),
            Open::Answers(keeping) => client.keep(keeping),
            Open::CutOff => {
                let words = "What did the harbor master sign, and when?".to_owned();
                client.ask(Asked::Write(Field::Message, words));
                client.screen.feed_mut().settle();
                client.screen.feed_mut().service.lose();
                client.ask(Asked::Reload);
            }
            Open::Away => {
                client.screen.feed_mut().settle();
                let is_events = |it: &Listen| it.source == Source::Events;
                if let Some(listen) = client.state().listens().into_iter().find(is_events) {
                    let lost = ServiceError::Network("the connection was lost".to_owned());
                    client.hear(&listen, Heard::Events(Told::Lost(lost.into())));
                }
            }
            Open::Chosen => client.decide(),
            Open::Doubted => {
                client.decide();
                client.send_all();
                client.lose_decisions();
            }
            Open::Passed => {
                // They are to have been shown.
                client.screen.feed_mut().settle();
                client.reads_again = Some(SHOWN);
            }
            Open::Checking => {
                client.decide();
                client.screen.feed_mut().service.hold_session();
                client.send_all();
            }
            Open::Side => {
                client.screen.feed_mut().settle();
                client.click(&Focus::View(InView::Undecided));
                client.screen.feed_mut().settle();
            }
            Open::Agent(Shown::Ended) => client.write_to_the_end(),
            Open::Signals(relay) => client.read_relay(relay),
            Open::Events(relay) => {
                client.read_relay(relay);
                client.ask(Asked::Begin(Task::Events));
            }
            Open::Found(_) => {
                client.screen.feed_mut().settle();
                let found = match client.state().view() {
                    View::Search(view) => view.found().and_then(|it| it.matches.found.first()),
                    _ => None,
                };
                if let Some(at) = found.map(|it| InView::Match(it.text_sha256, it.item)) {
                    client.click(&Focus::View(at));
                }
            }
            Open::Barred => {
                client.screen.feed_mut().settle();
                let words = "And who paid for the crates that came by sea?".to_owned();
                client.ask(Asked::Write(Field::Message, words));
                client.screen.feed_mut().service.bar_session();
                client.ask(Asked::Reload);
            }
            Open::Unsent | Open::Gone => client.leave_unsent(options.open == Open::Gone),
            _ => {}
        }
        if let Some(content) = held.and_then(Held::preview) {
            client.give(content);
        }
        if let Some(reel) = held.and_then(Held::reel) {
            reel.play(&mut client);
        }
        if let Some(Held::Copied(copy)) = held {
            copy.open(&mut client);
        }
        if let Some(Held::Ingest(ingest) | Held::Word(Some(ingest))) = held {
            let is_stages = |it: &Listen| matches!(it.source, Source::Stages(_));
            if let Some(listen) = client.state().listens().into_iter().find(is_stages) {
                for heard in ingest.told() {
                    client.hear(&listen, heard);
                }
            }
        }
        client.details = match held {
            Some(Held::Details) => Some(Tab::Metadata),
            Some(Held::Ingest(_)) => Some(Tab::Events),
            _ => None,
        };
        client.open_details();
        if let Some(Held::Long(shows @ (Shows::Reading | Shows::Failed))) = held {
            client.ask(Asked::Fetch);
            client.screen.feed_mut().settle();
            client.answer_content(match shows {
                Shows::Reading => Heard::Read(2_600_000),
                _ => Heard::Failed(
                    ServiceError::Network("the connection was lost".to_owned()).into(),
                ),
            });
        }
        let tries = matches!(
            options.open,
            Open::TryingItem(_) | Open::Rules(Ruling::Trying)
        );
        let is_old = matches!(
            options.open,
            Open::OldItem(_) | Open::Rules(Ruling::Old | Ruling::OldWritten)
        );
        if is_old || tries {
            client.screen.feed_mut().settle();
            client.screen.feed_mut().service.go_away();
            client.ask(Asked::Reload);
            client.screen.feed_mut().settle();
            if tries {
                client.screen.feed_mut().service.fall_silent();
                client.ask(Asked::Reload);
            }
        }
        if matches!(options.talk, Talk::Working | Talk::Failing) {
            client.work(options.talk == Talk::Failing);
        }
        client
    }

    /// Decides each call that waits but the second: the first is approved for always, and the one of the sub-agent denied. The
    /// second has a reason written, and a press there sends them all.
    fn decide(&mut self) {
        self.screen.feed_mut().settle();
        let asks = self.state().shown_chat().map(|chat| {
            let sides = [None, session::SURVEY.parse().ok()];
            let asks = sides.into_iter().flat_map(|side| chat.asks(side));
            (chat.id(), asks.cloned().collect::<Vec<_>>())
        });
        let Some((session, asks)) = asks else {
            return;
        };
        let [first, last, beside] = asks.as_slice() else {
            return;
        };
        let choices = [
            (first, Choice::Always(true)),
            (first, Choice::Approve),
            (beside, Choice::Deny),
        ];
        for (ask, choice) in choices {
            self.ask(Asked::Choose(session, ask.clone(), choice));
        }
        let call = self.state().shown_chat().and_then(|chat| chat.number(last));
        if let Some(call) = call {
            self.ask(Asked::AddNote(call));
            let note = "Only the first seven clauses.".to_owned();
            self.ask(Asked::Write(Field::Note(call), note));
        }
    }

    /// Denies the call that is still open where the client shows, which sends all of them.
    fn send_all(&mut self) {
        let state = self.state();
        let last = state.shown_chat().and_then(|chat| {
            let mut asks = chat.asks(None).into_iter();
            let open = asks.find(|it| chat.sends_all(it))?;
            state.decides(chat.id(), open, false).ok()
        });
        if let Some(send) = last {
            self.ask(send);
        }
    }

    /// Has the connection be lost as the decisions are on their way.
    fn lose_decisions(&mut self) {
        let is_post = |it: &Listen| matches!(it.source, Source::Decisions(..));
        if let Some(post) = self.state().listens().into_iter().find(is_post) {
            let lost = ServiceError::Network("the connection was lost".to_owned());
            self.hear(&post, Heard::Refused(Trouble::Failed(lost.into())));
        }
    }

    /// Has the signal flow read this.
    fn read_relay(&mut self, relay: Relay) {
        let is_relay = |it: &Listen| it.source == Source::Signals;
        if let Some(listen) = self.state().listens().into_iter().find(is_relay) {
            for heard in relay.told() {
                self.hear(&listen, heard);
            }
        }
        let flow = self.state().signals().map(|it| it.flow());
        let named = flow.zip(relay.chosen()).and_then(|(flow, file)| {
            let job = flow.jobs().find(|job| job.file == Some(file))?;
            Some(job.id.clone())
        });
        if let Some(job) = named {
            self.ask(Asked::ShowJob(job));
        }
    }

    /// Has a sub-agent end while a message is written to it.
    fn write_to_the_end(&mut self) {
        self.answer_on();
        let (Some(side), Ok(agent)) = (
            session::side(Some(session::WORKING)),
            session::WORKING.parse(),
        ) else {
            return;
        };
        self.ask(Asked::Open(side));
        self.screen.feed_mut().settle();
        let words = "Look at the cold store too, please.".to_owned();
        self.ask(Asked::Write(Field::Message, words));
        let is_post = |it: &Listen| matches!(it.source, Source::Message(..));
        let post = self.state().listens().into_iter().find(is_post);
        if let (Some(post), Ok(status)) = (post, serde_json::from_str("\"finished\"")) {
            let ended = Update::Finished {
                agent,
                status,
                item: None,
            };
            self.screen.feed_mut().service.end_agent();
            for update in [ended, Update::Ended(Ending::Done)] {
                self.hear(&post, Heard::Update(update));
            }
            // The screen takes in what is read as it is asked for something.
            self.screen.feed_mut().settle();
            self.ask(Asked::Reload);
        }
    }

    /// Has one message refused and one with no answer while the next was written, and then, maybe, no session.
    fn leave_unsent(&mut self, is_gone: bool) {
        self.screen.feed_mut().settle();
        let lost = ServiceError::Network("the connection was lost".to_owned());
        let went = [
            (
                "Which crates came by sea?\n\nI mean those that the harbor master signed for, in the week before the \
              storm, and not what the wagons brought.",
                session::refused(422, "the message is too long"),
            ),
            ("And who paid?", lost.into()),
        ];
        for (text, why) in went {
            self.ask(Asked::Write(Field::Message, text.to_owned()));
            let send = self.state().control(&Focus::View(InView::Send));
            if let Some(Ok(send)) = send.and_then(|it| it.kind.click().cloned()) {
                self.ask(send);
            }
            self.ask(Asked::Write(Field::Message, "Was it".to_owned()));
            let is_post = |it: &Listen| matches!(it.source, Source::Message(..));
            if let Some(post) = self.state().listens().into_iter().find(is_post) {
                self.hear(&post, Heard::Refused(Trouble::Failed(why)));
            }
            self.screen.feed_mut().settle();
        }
        if is_gone {
            // The conversation shows what was read last from here on, so it is to have seen the last message come back.
            self.ask(Asked::Write(Field::Message, "Was it".to_owned()));
            self.screen.feed_mut().service.lose_session();
            self.ask(Asked::Reload);
            self.screen.feed_mut().settle();
        }
    }

    /// Looks for chats among those of a context, of which there are some, or none by these words.
    fn find_chats(&mut self, finding: Finding) {
        self.ask(Asked::Begin(Task::LookWithin));
        self.screen.feed_mut().settle();
        if finding == Finding::Within {
            return;
        }
        let tree = self.state().tree(TreeId::Target);
        let first = tree.and_then(|tree| {
            tree.rows().find_map(|row| match row.key {
                RowKey::Context(id) if id != ContextId::ROOT => Some(id),
                _ => None,
            })
        });
        self.ask(Asked::LookWithin(first));
        let words = if finding == Finding::Some {
            "wa"
        } else {
            "tonnage"
        };
        self.ask(Asked::Write(Field::Chats, words.to_owned()));
        self.screen.feed_mut().settle();
    }

    /// Goes ahead with the open dialog, as its button does.
    fn confirm(&mut self) {
        self.click(&Focus::Dialog(InDialog::Confirm));
    }

    /// Gives the context another name, and brings it to where this leaves it.
    pub(crate) fn rename(&mut self, since: Since) {
        self.ask(Asked::Write(Field::Name, "Harbor".to_owned()));
        self.confirm();
        self.screen.feed_mut().settle();
        match since {
            Since::Nothing => {}
            Since::Undone => self.ask(Asked::Undo),
            Since::Failed => {
                // The feed would answer it at once.
                let state = &mut self.screen.feed_mut().state;
                let _ = state.run(Asked::Undo);
                let mut waits = state.waits_for().into_iter();
                if let Some(wait) = waits.find(|it| matches!(it.request, Request::Change(..))) {
                    let silence = ServiceError::Timeout.into();
                    state.answer(&wait, wait.request.failed(silence));
                }
            }
            Since::Overtaken => {
                let renamed = self.state().selected();
                if let Ok(name) = mikoshi_domain::contexts::Name::new("Port") {
                    self.screen.feed_mut().service.rename(renamed, name);
                }
                self.ask(Asked::Reload);
            }
        }
        self.screen.feed_mut().settle();
    }

    /// Does what a control does, where it does anything now.
    pub(crate) fn click(&mut self, at: &Focus) {
        let button = self.state().control(at);
        if let Some(Ok(command)) = button.and_then(|it| it.kind.click().cloned()) {
            self.ask(command);
        }
    }

    /// Has this be what is in the item that shows.
    pub(crate) fn give(&mut self, content: Preview) {
        self.screen.feed_mut().settle();
        self.answer_content(Heard::Preview(content));
    }

    pub(crate) fn answer_content(&mut self, heard: Heard) {
        let is_content = |it: &Listen| matches!(it.source, Source::Content(..));
        if let Some(listen) = self.state().listens().into_iter().find(is_content) {
            self.hear(&listen, heard);
        }
    }

    /// Has an answer on its way that has called for something and been given it, and has said a little. It goes no
    /// further, or it `fails` then.
    fn work(&mut self, fails: bool) {
        self.answer_on();
        self.answer_on();
        let is_post = |it: &Listen| matches!(it.source, Source::Message(..));
        let Some(post) = self.state().listens().into_iter().find(is_post) else {
            return;
        };
        let call = |json: &str| serde_json::from_str::<Part>(json);
        if let Ok(Part::Called(call)) = call(&called("call-2", "search", session::SEARCHED)) {
            let id = call.id.clone();
            self.hear(&post, Heard::Update(Update::Called { agent: None, call }));
            let gave = Update::Returned {
                agent: None,
                call: id,
                output: session::HITS.to_owned(),
            };
            self.hear(&post, Heard::Update(gave));
        }
        let delta = "The warehouse keeps them for".to_owned();
        self.hear(&post, Heard::Update(Update::Text { agent: None, delta }));
        if fails {
            let ending = Ending::Failed {
                reason: Reason::Model,
                message: "The model took too long to answer.".to_owned(),
            };
            self.hear(&post, Heard::Update(Update::Ended(ending)));
        }
    }

    /// Everything the screen shows.
    pub fn state(&self) -> &State {
        self.screen.state()
    }

    /// The made-up state itself, for tests that set it as they need.
    #[cfg(test)]
    pub(crate) fn fixture(&mut self) -> &mut State {
        &mut self.screen.feed_mut().state
    }

    /// What the last frame was drawn with.
    #[cfg(test)]
    pub(crate) fn theme(&self) -> &Theme {
        self.screen.theme()
    }

    /// The conversation as it is shown.
    #[cfg(test)]
    pub(crate) fn transcript(&self) -> &Transcript<Id> {
        self.screen.transcript()
    }

    /// Runs `command` as a control asks for it.
    pub(crate) fn ask(&mut self, command: Asked) {
        self.screen.ask(command);
    }

    /// Opens the dialog that makes a context, or closes it, for a bench. Returns whether it did.
    pub(crate) fn open_dialog(&mut self, opens: bool) -> bool {
        self.ask(if opens {
            Asked::Begin(Task::CreateContext)
        } else {
            Asked::Close
        });
        self.state().dialog().is_some() == opens
    }

    /// Has the pages of a PDF as large as they can be, or as they fit.
    pub(crate) fn enlarge(&mut self, is_larger: bool, backend: &mut dyn Backend) -> bool {
        let steps = if is_larger { 5 } else { 1 };
        for _ in 0..steps {
            let to = if is_larger {
                Enlarge::Larger
            } else {
                Enlarge::Fit
            };
            native_frame::App::run(self, Command::Pages(Leaf::Enlarge(to)), backend);
        }
        self.state().pdf().is_some()
    }

    /// The same of the drawer.
    pub(crate) fn open_drawer(&mut self, opens: bool) -> bool {
        if self.state().has_drawer() && self.state().shows_contexts() != opens {
            self.ask(Asked::ToggleContexts);
        }
        self.state().has_drawer() && self.state().shows_contexts() == opens
    }

    /// Opens the items of the conversation's context, or the conversation again, by the way back or by its address, for a
    /// bench.
    pub(crate) fn open_items(&mut self, opens: bool, by_back: bool) -> bool {
        let to = match (opens, by_back) {
            (true, _) => Asked::Open(Location::Context(self.state().selected())),
            (false, true) => Asked::Back,
            (false, false) => Asked::Open(session::location().unwrap_or(Location::HOME)),
        };
        self.ask(to);
        self.has_items() == opens
    }

    fn has_items(&self) -> bool {
        matches!(self.state().view(), View::Context(_))
    }

    /// Scrolls the conversation, for a bench.
    pub(crate) fn scroll(&mut self, way: Scroll, backend: &mut dyn Backend) {
        let scroll = Command::Conversation(native_components::Command::Scroll(way));
        native_frame::App::run(&mut self.screen, scroll, backend);
    }

    /// Sends a message, and then takes a little of its answer each time, for a bench. Returns whether there is
    /// more to come.
    pub(crate) fn answer_on(&mut self) -> bool {
        let is_post = |it: &Listen| matches!(it.source, Source::Message(..));
        let post = self.state().listens().into_iter().find(is_post);
        let Some(post) = post else {
            self.ask(Asked::Write(Field::Message, QUESTION.to_owned()));
            let send = self.state().control(&Focus::View(InView::Send));
            let send = send.and_then(|it| it.kind.click().cloned());
            if let Some(Ok(send)) = send {
                self.ask(send);
            }
            let post = self.state().listens().into_iter().find(is_post);
            if let Some(post) = &post {
                self.hear(post, Heard::Started);
                if let Ok(message) = "00000000-0000-0000-0000-000000000061".parse() {
                    let text = QUESTION.to_owned();
                    let took = Update::Took {
                        agent: None,
                        message,
                        text,
                    };
                    self.hear(post, Heard::Update(took));
                }
            }
            self.answer = answer().chars().collect::<Vec<_>>().into_iter();
            return post.is_some();
        };
        let delta: String = self.answer.by_ref().take(PIECE).collect();
        let is_over = delta.is_empty();
        let heard = Heard::Update(Update::Text { agent: None, delta });
        self.hear(&post, heard);
        !is_over
    }

    /// Keeps an answer streaming, for a bench: once one is over, another follows.
    pub(crate) fn stream_on(&mut self) {
        if !self.answer_on() {
            self.answer = answer().chars().collect::<Vec<_>>().into_iter();
        }
    }

    /// Chooses this text size, for a bench.
    pub(crate) fn size_text(&mut self, size: TextSize) {
        self.ask(Asked::Settings(settings::Command::Set(Setting::TextSize(
            size,
        ))));
    }

    /// Chooses the dark scheme where it is light, and the light one where it is dark, for a bench.
    pub(crate) fn turn_scheme(&mut self) {
        let scheme = match self.state().settings().scheme {
            Scheme::Dark => Scheme::Light,
            Scheme::Light | Scheme::System => Scheme::Dark,
        };
        self.ask(Asked::Settings(settings::Command::Set(Setting::Scheme(
            scheme,
        ))));
    }

    /// How many rows the tree has, for a bench.
    pub(crate) fn rows_in_tree(&self) -> usize {
        rows(self.state()).map_or(0, |rows| rows.count())
    }

    /// Does what a key means on the tree's row with the focus, for a bench.
    pub(crate) fn press_in_tree(&mut self, key: Key, backend: &mut dyn Backend) {
        if let Some(command) = rows(self.state()).and_then(|rows| rows.press(key)) {
            native_frame::App::run(self, command, backend);
        }
    }

    /// Gives the made-up state what a bench hears.
    pub(crate) fn hear(&mut self, listen: &Listen, heard: Heard) {
        self.screen.feed_mut().state.hear(listen, heard);
    }
}

impl Client {
    fn open_details(&mut self) {
        if let Some(tab) = self.details
            && !self.state().shows_details()
        {
            self.ask(Asked::ToggleDetails);
            self.ask(Asked::ShowTab(tab));
        }
    }
}

impl native_frame::App for Client {
    type Id = Id;
    type Command = Command;

    fn ground(&self) -> Option<Color> {
        self.screen.ground()
    }

    fn begin(&mut self, input: &Input, pressing: Pressing, backend: &mut dyn Backend) {
        // What a bench hears, the screen takes in at the start of this frame.
        if let Some(mut bench) = self.bench.take() {
            bench.frame(self, input, backend);
            self.bench = Some(bench);
        }
        if let Some(rest) = self.reads_again.take() {
            self.reads_again = rest.checked_sub(1);
            if self.reads_again.is_none() {
                self.screen.feed_mut().service.pass_first();
                self.ask(Asked::Reload);
                self.screen.feed_mut().settle();
            }
            backend.wake();
        }
        self.screen.begin(input, pressing, backend);
        self.open_details();
        self.details = None;
    }

    fn page(&self) -> Page<'_, Id, Command> {
        self.screen.page()
    }

    fn run(&mut self, command: Command, backend: &mut dyn Backend) {
        self.screen.run(command, backend);
    }

    fn show(&mut self, ui: &mut Ui<'_, Id>) {
        self.screen.show(ui);
        // A release doesn't end over what a debug build does.
        for fault in self.screen.take_faults() {
            eprintln!("mikoshi-preview: {fault}");
        }
    }

    fn events(&mut self) -> Vec<Effect<Id>> {
        self.screen.events()
    }
}

/// What a bench streams: the answer, five times over.
fn answer() -> String {
    [ANSWER.trim_end(); 5].join("\n\n")
}

/// Where a person's sets and the system's are read from, from the lowest precedence up.
/// `PREVIEW_THEMES` names the person's folder in place of the data folder, for captures and tests.
pub(crate) fn folders() -> Vec<(Whose, std::path::PathBuf)> {
    let mut folders: Vec<_> = native_http::folders::system_data("mikoshi")
        .into_iter()
        .map(|it| (Whose::System, it.join("themes")))
        .collect();
    let person = std::env::var_os("PREVIEW_THEMES")
        .map(std::path::PathBuf::from)
        .or_else(|| native_http::folders::Folders::of("mikoshi").map(|it| it.data.join("themes")));
    folders.extend(person.map(|it| (Whose::Person, it)));
    folders
}

/// The shipped sets alone, for tests.
#[cfg(test)]
pub(crate) fn shipped() -> Themes {
    Themes::read(Vec::new()).unwrap_or_else(|notice| panic!("the shipped default: {notice}"))
}
