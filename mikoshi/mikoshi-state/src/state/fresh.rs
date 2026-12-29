//! Keeping what shows as new as the service: which reads an event makes old, and when they are asked again.
//!
//! An event only says that something changed, so what it concerns is read again. Four rules hold:
//!
//! 1. A read that was asked again after an event is never answered by one sent before it.
//! 2. However many events come, a read is under way at most once, and asked again at most once after that.
//! 3. What is read to know whether a change was done isn't said not to be by an answer that is old already.
//! 4. An event neither closes nor covers anything, whatever is open on top.

use std::collections::BTreeSet;

use mikoshi_domain::digest::Sha256;
use mikoshi_domain::error::Error;
use mikoshi_domain::events::{Event, Happening, Heard, Put};
use mikoshi_domain::id::{ContextId, SessionId};

use super::State;
use crate::dialog::Dialog;
use crate::doubt::Keep;
use crate::removal::{Removal, Target};
use crate::request::{Pace, Request, Wait};
use crate::tree::TreeId;
use crate::view::View;

/// Something that shows and was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Topic {
    /// The way down to the selected context.
    Path,
    /// The way down to a context that is named, or that a change in doubt is of.
    Way(ContextId),
    /// One context's children in a tree.
    Branch(TreeId, ContextId),
    /// What the main pane shows, but for a list.
    View,
    /// The list, as the view or [beside](State::list) it.
    List,
    /// A session.
    Chat(SessionId),
    /// The list of every context's chats.
    Conversations,
    /// The rules of a context: the open dialog's, or those a change in doubt is of.
    Rules(ContextId),
    /// What became of something that was to be kept of a chat.
    Kept(Keep),
    /// The names of the contexts that lose the item the open dialog deletes.
    Losers,
}

/// A read that doesn't go by the turn of all the others.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Pin {
    wait: Wait,
    /// What to read again once it has been answered, since something happened while it was under way. One read may be for
    /// several. Where it is given up, they are read by themselves.
    again: Vec<Topic>,
}

/// How the client hears of what others change.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Live {
    /// It connects for the first time, or isn't meant to.
    #[default]
    Waiting,
    /// It hears everything.
    Connected,
    /// It couldn't connect, or not again after a break, and goes on trying. A break alone isn't told. A loss that lasts is [`Lost`](Self::Lost).
    Reconnecting,
    /// It has lost the service, and tries again by itself. What shows may be old.
    Lost(Error),
    /// The work that listens broke down. Reading again by hand starts it anew.
    Ended,
}

impl State {
    /// Whether what others change still reaches this client.
    pub fn live(&self) -> &Live {
        &self.live
    }

    pub(super) fn wait(&self, request: Request) -> Wait {
        let pinned = self.pins.iter().find(|pin| pin.wait.request == request);
        match pinned {
            Some(pin) => pin.wait.clone(),
            None => Wait {
                turn: self.asked_in,
                request,
                pace: Pace::Now,
            },
        }
    }

    /// Asks for everything that is under way anew, since an answer already on its way may be older than what
    /// has just happened.
    pub(super) fn ask_anew(&mut self) {
        self.asked_in = self.next_turn();
        let pins = std::mem::take(&mut self.pins);
        self.mark_owed(pins);
    }

    /// Reads `topics` again, each after a rest. One that is being read already is let go on and is read once more
    /// after its answer, so a burst of events never starts a burst of reads, and never keeps a read from ending.
    pub(super) fn touch(&mut self, topics: &[Topic]) {
        self.drop_pins();
        for request in self.reads() {
            if !self.pins.iter().any(|pin| pin.wait.request == request) {
                let (wait, again) = (self.wait(request), Vec::new());
                self.pins.push(Pin { wait, again });
            }
        }
        self.asked_in = self.next_turn();
        // Before any of them is read anew, since one read may be for several.
        let topics: Vec<_> = topics.iter().map(|it| (*it, self.awaited(*it))).collect();
        for (topic, awaited) in topics {
            match awaited {
                Some(request) => {
                    let mut pins = self.pins.iter_mut();
                    let pin = pins.find(|pin| pin.wait.request == request);
                    if let Some(pin) = pin.filter(|pin| !pin.again.contains(&topic)) {
                        pin.again.push(topic);
                    }
                }
                None => self.read_anew(topic),
            }
        }
        self.drop_pins();
    }

    fn read_anew(&mut self, topic: Topic) {
        self.mark(topic);
        self.read_calmly(topic);
    }

    /// Has the read of `topic`, which is just wanted, wait for a short rest.
    pub(super) fn read_calmly(&mut self, topic: Topic) {
        if let Some(request) = self.awaited(topic)
            && !self.pins.iter().any(|pin| pin.wait.request == request)
        {
            let wait = Wait {
                turn: self.asked_in,
                request,
                pace: Pace::Calm,
            };
            let again = Vec::new();
            self.pins.push(Pin { wait, again });
        }
    }

    /// Reads what the page shows again as far as `what` concerns it, which this client has just done itself.
    pub(super) fn read_what_tells_of(&mut self, what: &Happening) {
        let mut topics = self.concerns(what);
        topics.retain(|it| matches!(it, Topic::View | Topic::List));
        for topic in topics {
            self.mark(topic);
        }
    }

    /// Has whatever shows `topic` wait for it to be read again.
    fn mark(&mut self, topic: Topic) {
        match topic {
            Topic::Path => self.path.again(),
            Topic::Way(context) => {
                // Whoever has come to it since the answer was asked for took that too.
                if context == self.selected {
                    self.path.again();
                }
                self.read_way_again(context);
                self.doubts.look_at(context);
            }
            Topic::Branch(tree, context) => {
                self.with_tree(tree, |tree| tree.read_branch_again(context));
            }
            // Each by what it is and not by where it stands: what is owed to a list while it is the view is the list's once
            // something from it is.
            Topic::View if self.view.is_list() => {}
            Topic::View => self.view.read_again(),
            Topic::List if self.listing().is_list() => self.listing_mut().read_again(),
            Topic::List => {}
            Topic::Chat(session) => self.read_chat_again(session),
            Topic::Conversations => self.conversations.read_again(),
            Topic::Rules(context) => {
                self.read_rules_of(context);
                self.doubts.look_at_rules(context);
                self.always.read_rules_again(context);
            }
            Topic::Kept(keep) => self.doubts.look_at_kept(keep),
            Topic::Losers => {
                if let Some(removal) = self.removal_mut() {
                    removal.read_names_again();
                }
            }
        }
    }

    /// Has what was to be read again after a read that is given up be read by itself.
    fn mark_owed(&mut self, given_up: Vec<Pin>) {
        for topic in given_up.into_iter().flat_map(|pin| pin.again) {
            self.mark(topic);
        }
    }

    /// The read of `topic` that is under way, whoever asked for it: an answer that was on its way before is as old for all.
    fn awaited(&self, topic: Topic) -> Option<Request> {
        let reads = self.reads().into_iter();
        let mut own: Vec<Request> = reads.filter(|it| self.tells_of(it, topic)).collect();
        // A session says all of itself, and a sub-agent's read only what that did.
        let whole = own
            .iter()
            .position(|it| matches!(it, Request::Session(..)))
            .unwrap_or_default();
        (!own.is_empty()).then(|| own.swap_remove(whole))
    }

    /// Whether the answer to `request` tells of `topic`. Each kind of read is here with what makes its answer old, or that no
    /// event does, so that a new kind can't be added without saying which.
    fn tells_of(&self, request: &Request, topic: Topic) -> bool {
        match request {
            Request::Path(id) => {
                topic == Topic::Way(*id) || topic == Topic::Path && *id == self.selected
            }
            Request::Children(tree, context, _) => topic == Topic::Branch(*tree, *context),
            Request::Covered(..) | Request::Search(_) | Request::Sessions(..) => {
                topic == Topic::List
            }
            Request::Item(_) => topic == Topic::View,
            Request::Names(..) => {
                let own = match topic {
                    Topic::View => self.view.waits_for(self.selected),
                    Topic::Losers => self.removal().and_then(Removal::waits_for),
                    _ => None,
                };
                own.as_ref() == Some(request)
            }
            Request::Session(context, session) => {
                topic == Topic::Chat(*session)
                    || topic == Topic::Kept(Keep::Session(*context, *session))
            }
            Request::Subagent(_, session, _) => topic == Topic::Chat(*session),
            Request::Conversations(..) => topic == Topic::Conversations,
            Request::SavedAs(context, session, seq) => {
                topic == Topic::Kept(Keep::Answer(*context, *session, *seq))
            }
            Request::Rules(context) => topic == Topic::Rules(*context),
            // No event tells that an item is called otherwise.
            Request::Cited(_) | Request::ContentName(_) => false,
            // These read nothing of the service.
            Request::Note(..)
            | Request::Place(_)
            | Request::Settings(_)
            | Request::Pause(_)
            | Request::Change(..) => false,
        }
    }

    /// Whether `topic` is old, and is read once another read of it has ended.
    pub(super) fn reads_later(&self, topic: Topic) -> bool {
        self.pins.iter().any(|pin| pin.again.contains(&topic))
    }

    /// Lets go of the pin on a read that was answered, and says what to read again when something happened
    /// meanwhile.
    pub(super) fn unpin(&mut self, wait: &Wait) -> Vec<Topic> {
        let place = self.pins.iter().position(|pin| pin.wait == *wait);
        place.map_or(Vec::new(), |place| self.pins.remove(place).again)
    }

    pub(super) fn drop_pins(&mut self) {
        if self.pins.is_empty() {
            return;
        }
        let (reads, pins) = (self.reads(), std::mem::take(&mut self.pins));
        let is_wanted = |pin: &Pin| reads.contains(&pin.wait.request);
        let (kept, given_up) = pins.into_iter().partition(is_wanted);
        self.pins = kept;
        self.mark_owed(given_up);
    }
}

/// Events.
impl State {
    pub(super) fn hear_event(&mut self, heard: Heard) {
        let topics = match heard {
            Heard::Connected { missed } => {
                let was_lost = matches!(self.live, Live::Lost(_));
                let was_heard = self.live == Live::Connected;
                self.live = Live::Connected;
                let go_on = self
                    .uploads
                    .connection_is_back(self.is_read_only, &mut self.turns);
                self.take_upload_events(go_on);
                // After an outage what shows is read again, as after a missed event: the reads that failed meanwhile
                // are among it, and the rest cost one read each, once. What a view has of it that isn't worth reading
                // again, the view itself keeps (`View::read_again`).
                if missed || was_lost {
                    // Another service may have come.
                    self.conversations.hope_again();
                    self.all()
                } else if was_heard {
                    Vec::new()
                } else {
                    // Nothing tells of what came between a read and the first connection, nor when all that a break held back
                    // has been told. An approval can't be taken back, so what one goes by is read anew.
                    self.always.ways_on(None).map(Topic::Way).collect()
                }
            }
            Heard::Reconnecting => {
                self.live = Live::Reconnecting;
                Vec::new()
            }
            Heard::Lost(error) => {
                self.live = Live::Lost(error);
                Vec::new()
            }
            Heard::Event(Ok(Event { what, .. })) => {
                let topics = self.concerns(&what);
                match what {
                    Happening::ContextDeleted(id) => _ = self.is_gone_now(Target::Context(id)),
                    Happening::ItemDeleted(id) => _ = self.is_gone_now(Target::Item(id)),
                    Happening::SessionDeleted { context, session } => {
                        _ = self.is_gone_now(Target::Chat(context, session));
                    }
                    _ => {}
                }
                topics
            }
            // It can't say what changed, so anything may have.
            Heard::Event(Err(_)) => self.all(),
        };
        if !topics.is_empty() {
            self.touch(&topics);
        }
    }

    /// Everything that shows.
    fn all(&self) -> Vec<Topic> {
        let mut topics = vec![Topic::Path, Topic::List, Topic::View, Topic::Losers];
        let ruled = self.doubts.ruled().chain(self.rules_open());
        let ruled = ruled.chain(self.always.contexts());
        let ruled: BTreeSet<ContextId> = ruled.collect();
        topics.extend(ruled.into_iter().map(Topic::Rules));
        for keep in self.doubts.kept() {
            topics.push(Topic::Kept(keep));
            if let Keep::Session(_, session) = keep {
                topics.push(Topic::Chat(session));
            }
        }
        topics.extend(self.ways(None));
        for id in [TreeId::Side, TreeId::Target] {
            let open = self.tree(id).map(|tree| tree.read_branches());
            let open = open.into_iter().flatten();
            topics.extend(open.map(|context| Topic::Branch(id, context)));
        }
        let chats = self.chats.iter().filter(|chat| self.concerns_anyone(chat));
        topics.extend(chats.map(|chat| Topic::Chat(chat.id)));
        let shows_all = self.conversations.is_shown();
        topics.extend(shows_all.then_some(Topic::Conversations));
        topics
    }

    /// The ways that `changed` may be on, or all of them where that isn't known.
    fn ways(&self, changed: Option<ContextId>) -> impl Iterator<Item = Topic> {
        let looks = self.doubts.altered().chain(self.doubts.looks());
        let looks = looks.filter(|it| changed.is_none_or(|changed| changed == *it));
        let mut ways: BTreeSet<ContextId> = looks.collect();
        ways.extend(self.ways_wanted());
        ways.extend(self.adding().into_iter().flat_map(|it| it.ways_on(changed)));
        ways.extend(self.always.ways_on(changed));
        ways.into_iter().map(Topic::Way)
    }

    /// The reads under way that say what contexts are called, or which rules hold. What their answers name isn't known yet,
    /// so it may be any.
    fn telling(&self) -> impl Iterator<Item = Topic> {
        self.reads().into_iter().flat_map(|request| match request {
            Request::Rules(context) => vec![Topic::Rules(context)],
            Request::Names(..) => {
                let mut own = vec![Topic::View, Topic::Losers];
                own.retain(|topic| self.tells_of(&request, *topic));
                own
            }
            _ => Vec::new(),
        })
    }

    /// The contexts whose rules are being read.
    fn ruled_reads(&self) -> impl Iterator<Item = ContextId> {
        self.telling().filter_map(|it| match it {
            Topic::Rules(context) => Some(context),
            _ => None,
        })
    }

    fn concerns(&self, what: &Happening) -> Vec<Topic> {
        let is_list = matches!(self.listing(), View::Context(_));
        let list = |concerns: bool| concerns.then_some(Topic::List);
        let view = |concerns: bool| concerns.then_some(Topic::View);
        let chat = |session| {
            let chat = self.chat(session).filter(|chat| self.concerns_anyone(chat));
            // One that is read for something else alone may be opened before the answer comes.
            let topic = Topic::Chat(session);
            (chat.is_some() || self.awaited(topic).is_some()).then_some(topic)
        };
        match what {
            Happening::ContextPut {
                context,
                parent,
                how,
            } => {
                let was_in = self.trees().filter_map(|tree| tree.parent(*context));
                let was_in = was_in.filter(|_| *how == Put::Moved);
                let branches: BTreeSet<_> = parent.iter().copied().chain(was_in).collect();
                let mut topics = self.branches(branches);
                topics.extend(self.is_on_path(*context).then_some(Topic::Path));
                topics.extend(list(is_list && *how != Put::Made));
                topics.extend(view(self.origin_names(*context)));
                topics.extend(self.ways(Some(*context)));
                topics.extend(self.telling().filter(|_| *how != Put::Made));
                let loses = self.removal().is_some_and(|it| it.names(*context));
                topics.extend(loses.then_some(Topic::Losers));
                let shows = self.rules_show(*context, *how);
                let ruled: BTreeSet<ContextId> = shows
                    .into_iter()
                    .chain(self.always.mentioning(*context))
                    .collect();
                topics.extend(ruled.into_iter().map(Topic::Rules));
                let names = *how != Put::Made && self.conversations.may_name(*context);
                topics.extend(names.then_some(Topic::Conversations));
                topics
            }
            Happening::ContextDeleted(context) => {
                let was_in = self.trees().filter_map(|tree| tree.parent(*context));
                let was_in: BTreeSet<_> = was_in.collect();
                let mut topics = self.branches(was_in);
                topics.extend(self.is_on_path(*context).then_some(Topic::Path));
                topics.extend(list(is_list));
                topics.extend(view(self.origin_names(*context)));
                topics.extend(self.ways(Some(*context)));
                topics.extend(self.telling());
                let shows = self.rules_show(*context, Put::Renamed);
                let doubts = self.doubts.ruled().filter(|it| it == context);
                let ruled = doubts.chain(shows).chain(self.always.mentioning(*context));
                let ruled: BTreeSet<ContextId> = ruled.collect();
                topics.extend(ruled.into_iter().map(Topic::Rules));
                let names = self.conversations.may_name(*context);
                topics.extend(names.then_some(Topic::Conversations));
                // The way down is the selected context's. Whether a chat beside the view went with this one its own read says.
                let beside = self.beside.and_then(|it| it.talk.session());
                topics.extend(beside.and_then(|it| chat(it.session)));
                topics
            }
            Happening::Placed { item, .. } | Happening::ItemDeleted(item) => {
                let shows = matches!(&self.view, View::Item(view) if view.id == *item || view.names_item(*item));
                list(is_list).into_iter().chain(view(shows)).collect()
            }
            Happening::Ingest(sha256) => {
                let lists = list(self.lists_content(*sha256));
                let shows = view(self.shows_content(*sha256));
                lists.into_iter().chain(shows).collect()
            }
            Happening::Turn { context, session }
            | Happening::SessionPut { context, session }
            | Happening::SessionDeleted { context, session } => {
                let lists =
                    matches!(self.listing(), View::Sessions(_)) && self.selected == *context;
                let all = self.topic_of_conversations();
                // It may be the new name that is in doubt.
                let own = Keep::Session(*context, *session);
                let doubts = self.doubts.kept().filter(|it| *it == own);
                list(lists)
                    .into_iter()
                    .chain(chat(*session))
                    .chain(all)
                    .chain(doubts.map(Topic::Kept))
                    .collect()
            }
            Happening::Asks(session) => {
                let all = self.topic_of_conversations();
                chat(*session).into_iter().chain(all).collect()
            }
            Happening::Decided { session, rules } => {
                // No other event tells of the rules it added, nor on which contexts these are.
                let ruled = self.doubts.ruled().chain(self.rules_open());
                let ruled = ruled.chain(self.always.contexts());
                let ruled: BTreeSet<ContextId> = ruled.chain(self.ruled_reads()).collect();
                let ruled = ruled.into_iter().filter(|_| !rules.is_empty());
                let ruled = ruled.map(Topic::Rules);
                let all = self.topic_of_conversations();
                chat(*session).into_iter().chain(ruled).chain(all).collect()
            }
            Happening::Rules(context) => {
                let shown = self.rules_open().filter(|_| self.is_on_path(*context));
                let doubts = self.doubts.ruled().filter(|it| it == context);
                // Whether one of these is below it isn't known of a context that a sub-agent works over.
                let ruled = doubts.chain(shown).chain(self.always.contexts());
                let ruled = ruled.chain(self.ruled_reads());
                let ruled: BTreeSet<ContextId> = ruled.collect();
                ruled.into_iter().map(Topic::Rules).collect()
            }
            // It may be what an answer in doubt was saved as.
            Happening::ItemMade(_) => {
                let kept = self.doubts.kept();
                let answers = kept.filter(|it| matches!(it, Keep::Answer(..)));
                answers.map(Topic::Kept).collect()
            }
            Happening::Reset => self.all(),
            Happening::Unknown(_) => Vec::new(),
        }
    }

    pub(super) fn branches(&self, contexts: impl IntoIterator<Item = ContextId>) -> Vec<Topic> {
        let contexts = contexts.into_iter();
        let both =
            |context| [TreeId::Side, TreeId::Target].map(|tree| Topic::Branch(tree, context));
        contexts.flat_map(both).collect()
    }

    /// The context whose rules the open dialog shows.
    fn rules_open(&self) -> Option<ContextId> {
        match self.dialog()? {
            Dialog::Rules { context, .. } => Some(context.id),
            _ => None,
        }
    }

    /// The context of the open dialog of tool rules, where what happened to `context` alters what that shows: which rules are inherited, where
    /// the context they hold in is moved with or without those above it, or what a context that a rule names is called.
    fn rules_show(&self, context: ContextId, how: Put) -> Option<ContextId> {
        let Some(Dialog::Rules {
            context: on, read, ..
        }) = self.dialog()
        else {
            return None;
        };
        let is_moved = how == Put::Moved && self.is_on_path(context);
        let concerns = is_moved || read.shown().is_some_and(|ruled| ruled.mentions(context));
        concerns.then_some(on.id)
    }

    /// Whether a context is the selected one or above it. While that isn't known it may be, as where the way down is old.
    fn is_on_path(&self, context: ContextId) -> bool {
        let Some(path) = self.path.current() else {
            return true;
        };
        context == self.selected || path.passes(context)
    }

    /// Whether an item shows that came from this context, or from what lies in it.
    fn origin_names(&self, context: ContextId) -> bool {
        matches!(&self.view, View::Item(view) if view.names_context(context))
    }

    /// Whether what shows has this content. While that isn't read it may have: what is old says nothing of what is there now.
    fn shows_content(&self, sha256: Sha256) -> bool {
        match &self.view {
            View::Item(view) => {
                let detail = view.detail.current();
                detail.is_none_or(|detail| detail.item.sha256 == sha256)
            }
            _ => false,
        }
    }

    /// The same of the page of items that shows.
    fn lists_content(&self, sha256: Sha256) -> bool {
        match self.listing() {
            View::Context(view) => {
                let read = view.covered.current();
                read.is_none_or(|covered| {
                    let mut items = covered.page.items.iter().flatten();
                    items.any(|item| item.sha256 == sha256)
                })
            }
            _ => false,
        }
    }
}
