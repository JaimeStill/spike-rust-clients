//! Keeping what shows as new as the service: which reads an event makes old, and when they are asked again.
//!
//! An event only says that something changed, so what it concerns is read again. Three rules hold:
//!
//! 1. A read that was asked again after an event is never answered by one sent before it.
//! 2. However many events come, a read is under way at most once, and asked again at most once after that.
//! 3. An event neither closes nor covers anything, whatever is open on top.

use std::collections::BTreeSet;

use mikoshi_domain::contexts::{Context, Path};
use mikoshi_domain::digest::Sha256;
use mikoshi_domain::error::Error;
use mikoshi_domain::events::{Event, Happening, Heard, Put};
use mikoshi_domain::id::{ContextId, SessionId};

use super::State;
use crate::dialog::Dialog;
use crate::doubt::Keep;
use crate::removal::Target;
use crate::request::{Pace, Request, Wait};
use crate::tree::TreeId;
use crate::view::View;

/// Something that shows and was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Topic {
    /// The way down to the selected context.
    Path,
    /// One context's children in a tree.
    Branch(TreeId, ContextId),
    /// What the main pane shows.
    View,
    /// A session.
    Chat(SessionId),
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
    /// What to read again once it has been answered, since something happened while it was under way.
    again: Option<Topic>,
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
        self.pins.clear();
    }

    /// Reads `topics` again, each after a rest. One that is being read already is let go on and is read once more
    /// after its answer, so a burst of events never starts a burst of reads, and never keeps a read from ending.
    pub(super) fn touch(&mut self, topics: &[Topic]) {
        self.drop_pins();
        for request in self.reads() {
            if !self.pins.iter().any(|pin| pin.wait.request == request) {
                let wait = self.wait(request);
                self.pins.push(Pin { wait, again: None });
            }
        }
        self.asked_in = self.next_turn();
        for &topic in topics {
            match self.awaited(topic) {
                Some(request) => {
                    let mut pins = self.pins.iter_mut();
                    let pin = pins.find(|pin| pin.wait.request == request);
                    if let Some(pin) = pin {
                        pin.again = Some(topic);
                    }
                }
                None => self.read_anew(topic),
            }
        }
        self.drop_pins();
    }

    fn read_anew(&mut self, topic: Topic) {
        match topic {
            Topic::Path => self.path.again(),
            Topic::Branch(tree, context) => {
                self.with_tree(tree, |tree| tree.read_branch_again(context));
            }
            Topic::View => self.view.read_again(),
            Topic::Chat(session) => self.read_chat_again(session),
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
        if let Some(request) = self.awaited(topic) {
            let wait = Wait {
                turn: self.asked_in,
                request,
                pace: Pace::Calm,
            };
            self.pins.push(Pin { wait, again: None });
        }
    }

    /// The read of `topic` that is under way.
    fn awaited(&self, topic: Topic) -> Option<Request> {
        match topic {
            Topic::Path => {
                let is_reading = self.path.is_reading();
                is_reading.then_some(Request::Path(self.selected))
            }
            Topic::Branch(tree, context) => {
                let page = self.tree(tree)?.awaited(context)?;
                Some(Request::Children(tree, context, page.clone()))
            }
            Topic::View => self.view.waits_for(self.selected),
            Topic::Chat(session) => self.awaited_chat(session),
            Topic::Rules(context) => {
                let own = self.dialog().and_then(Dialog::waits_for);
                let rules = Request::Rules(context);
                let is_awaited = own.as_ref() == Some(&rules)
                    || self.doubts.rule_looks().any(|it| it == context)
                    || self.always.rule_reads().any(|it| it == context);
                is_awaited.then_some(rules)
            }
            Topic::Kept(keep) => {
                let is_awaited = self.doubts.looks_at_kept().any(|it| it == keep);
                is_awaited.then(|| keep.request())
            }
            Topic::Losers => self.removal()?.waits_for(),
        }
    }

    /// Whether `topic` is old, and is read once another read of it has ended.
    pub(super) fn reads_later(&self, topic: Topic) -> bool {
        self.pins.iter().any(|pin| pin.again == Some(topic))
    }

    /// Lets go of the pin on a read that was answered, and says what to read again when something happened
    /// meanwhile.
    pub(super) fn unpin(&mut self, wait: &Wait) -> Option<Topic> {
        let place = self.pins.iter().position(|pin| pin.wait == *wait)?;
        self.pins.remove(place).again
    }

    pub(super) fn drop_pins(&mut self) {
        if self.pins.is_empty() {
            return;
        }
        let reads = self.reads();
        self.pins.retain(|pin| reads.contains(&pin.wait.request));
    }
}

/// Events.
impl State {
    pub(super) fn hear_event(&mut self, heard: Heard) {
        let topics = match heard {
            Heard::Connected { missed } => {
                let was_lost = matches!(self.live, Live::Lost(_));
                self.live = Live::Connected;
                let go_on = self
                    .uploads
                    .connection_is_back(self.is_read_only, &mut self.turns);
                self.take_upload_events(go_on);
                // After an outage what shows is read again, as after a missed event: the reads that failed meanwhile
                // are among it, and the rest cost one read each, once. What a view has of it that isn't worth reading
                // again, the view itself keeps (`View::read_again`).
                if missed || was_lost {
                    self.forget_ways(None);
                    self.doubts.look_again(|_| true);
                    self.all()
                } else {
                    Vec::new()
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
                    Happening::ContextDeleted(id) => {
                        self.forget_ways(Some(id));
                        _ = self.is_gone_now(Target::Context(id));
                    }
                    Happening::ContextPut { context, .. } => {
                        self.forget_ways(Some(context));
                        self.doubts.look_again(|id| id == context);
                    }
                    Happening::ItemDeleted(id) => _ = self.is_gone_now(Target::Item(id)),
                    _ => {}
                }
                topics
            }
            // It can't say what changed, so anything may have.
            Heard::Event(Err(_)) => {
                self.forget_ways(None);
                self.doubts.look_again(|_| true);
                self.all()
            }
        };
        if !topics.is_empty() {
            self.touch(&topics);
        }
    }

    /// Everything that shows.
    fn all(&self) -> Vec<Topic> {
        let mut topics = vec![Topic::Path, Topic::View, Topic::Losers];
        let ruled = self.doubts.ruled().chain(self.rules_open());
        let ruled = ruled.chain(self.always.contexts());
        let ruled: BTreeSet<ContextId> = ruled.collect();
        topics.extend(ruled.into_iter().map(Topic::Rules));
        topics.extend(self.doubts.kept().map(Topic::Kept));
        for id in [TreeId::Side, TreeId::Target] {
            let open = self.tree(id).map(|tree| tree.read_branches());
            let open = open.into_iter().flatten();
            topics.extend(open.map(|context| Topic::Branch(id, context)));
        }
        let chats = self.chats.iter().filter(|chat| self.concerns_anyone(chat));
        topics.extend(chats.map(|chat| Topic::Chat(chat.id)));
        topics
    }

    fn concerns(&self, what: &Happening) -> Vec<Topic> {
        let is_list = matches!(self.view, View::Context(_));
        let view = |concerns: bool| concerns.then_some(Topic::View);
        let chat = |session| {
            let chat = self.chat(session).filter(|chat| self.concerns_anyone(chat));
            chat.map(|chat| Topic::Chat(chat.id))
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
                topics.extend(view(
                    is_list && *how != Put::Made || self.origin_names(*context),
                ));
                let loses = self.removal().is_some_and(|it| it.names(*context));
                topics.extend(loses.then_some(Topic::Losers));
                let shows = self.rules_show(*context, *how);
                let ruled: BTreeSet<ContextId> = shows
                    .into_iter()
                    .chain(self.always.mentioning(*context))
                    .collect();
                topics.extend(ruled.into_iter().map(Topic::Rules));
                topics
            }
            Happening::ContextDeleted(context) => {
                let was_in = self.trees().filter_map(|tree| tree.parent(*context));
                let was_in: BTreeSet<_> = was_in.collect();
                let mut topics = self.branches(was_in);
                topics.extend(self.is_on_path(*context).then_some(Topic::Path));
                topics.extend(view(is_list || self.origin_names(*context)));
                let shows = self.rules_show(*context, Put::Renamed);
                let doubts = self.doubts.ruled().filter(|it| it == context);
                let ruled = doubts.chain(shows).chain(self.always.mentioning(*context));
                let ruled: BTreeSet<ContextId> = ruled.collect();
                topics.extend(ruled.into_iter().map(Topic::Rules));
                topics
            }
            Happening::Placed { item, .. } | Happening::ItemDeleted(item) => {
                let shows = matches!(&self.view, View::Item(view) if view.id == *item || view.names_item(*item));
                view(is_list || shows).into_iter().collect()
            }
            Happening::Ingest(sha256) => view(self.shows_content(*sha256)).into_iter().collect(),
            Happening::Turn { context, session } => {
                let lists = matches!(self.view, View::Sessions(_)) && self.selected == *context;
                view(lists).into_iter().chain(chat(*session)).collect()
            }
            Happening::Decided { session, rules } => {
                // No other event tells of the rules it added, nor on which contexts these are.
                let ruled = self.doubts.ruled().chain(self.rules_open());
                let ruled: BTreeSet<ContextId> = ruled.chain(self.always.contexts()).collect();
                let ruled = ruled.into_iter().filter(|_| !rules.is_empty());
                let ruled = ruled.map(Topic::Rules);
                chat(*session).into_iter().chain(ruled).collect()
            }
            Happening::Rules(context) => {
                let shown = self.rules_open().filter(|_| self.is_on_path(*context));
                let doubts = self.doubts.ruled().filter(|it| it == context);
                // Whether one of these is below it isn't known of a context that a sub-agent works over.
                let ruled = doubts.chain(shown).chain(self.always.contexts());
                let ruled: BTreeSet<ContextId> = ruled.collect();
                ruled.into_iter().map(Topic::Rules).collect()
            }
            // It may be what an answer in doubt was saved as.
            Happening::ItemMade(_) => {
                let kept = self.doubts.kept();
                let answers = kept.filter(|it| matches!(it, Keep::Answer(..)));
                answers.map(Topic::Kept).collect()
            }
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

    /// Whether a context is the selected one or above it. While that isn't known it may be.
    fn is_on_path(&self, context: ContextId) -> bool {
        let Some(path) = self.path.shown() else {
            return true;
        };
        context == self.selected || is_in(path, context)
    }

    /// Whether an item shows that came from this context, or from what lies in it.
    fn origin_names(&self, context: ContextId) -> bool {
        matches!(&self.view, View::Item(view) if view.names_context(context))
    }

    /// Whether what shows has this content. While that isn't read it may have.
    fn shows_content(&self, sha256: Sha256) -> bool {
        match &self.view {
            View::Item(view) => {
                let detail = view.detail.shown();
                detail.is_none_or(|detail| detail.item.sha256 == sha256)
            }
            View::Context(view) => view.covered.shown().is_none_or(|covered| {
                let mut items = covered.page.items.iter().flatten();
                items.any(|item| item.sha256 == sha256)
            }),
            _ => false,
        }
    }
}

fn is_in(path: &Path, context: ContextId) -> bool {
    path.contexts()
        .iter()
        .map(Context::id)
        .any(|id| id == context)
}
