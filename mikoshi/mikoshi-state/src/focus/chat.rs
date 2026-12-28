//! Chat: the list of sessions, one session, the calls that wait for a decision, and the composer.

use mikoshi_domain::chat::thread::{Lane, Thread};
use mikoshi_domain::chat::{NewMessage, Pending, Session};
use mikoshi_domain::hidden::marked_strictly;
use mikoshi_domain::id::{ItemId, SessionId, SubagentId};

use super::{AGAIN, Act, Control, InView, Offer, SESSION_AGAIN};
use crate::agents::{self, AgentName};
use crate::always::{Allows, Called};
use crate::chat::{Chat, Standing};
use crate::command::{Change, Choice, Command, Refusal, Task};
use crate::drafts::{Unsent, UnsentId};
use crate::kit::controls::{Kind, SelectOption, node_id};
use crate::kit::list::Rest;
use crate::location::Location;
use crate::state::State;
use crate::view::{SessionView, SessionsView, View};
use native_core::page::At;

/// What reads the next page of sessions, and what is said while it is read.
const MORE: &str = "More sessions";
const READING: &str = "More sessions are being read.";
/// What the note on a call that is denied is called.
pub const NOTE: &str = "Reason, for the assistant to read if you deny";
/// What has room made for one.
pub const ADD_NOTE: &str = "Add a reason";
/// What the button that decides a call says more than its word, where that is only kept until the others are decided too.
pub const KEPT: &str = "this one";

/// What it says after its word where its press sends what is chosen on the others too.
pub const SENDS_ALL: &str = "and send all";

impl Unsent {
    /// What can be done with it, and by which words, but for [putting it back](Act::PutBack). A discarded one has them still,
    /// for whoever keeps their room.
    pub fn acts(&self) -> Vec<(Act, String)> {
        // Whoever presses it is to know what it risks, whatever they read of the rest.
        let risk = if self.trouble().may_be_done() {
            ", though it may have arrived"
        } else {
            ""
        };
        let discard = (Act::Discard, "Discard".to_owned());
        let copy = (Act::Copy, "Copy".to_owned());
        if self.is_homeless() {
            // Only the main agent takes what starts a session.
            let to = match self.agent() {
                Some(_) => "Send to the main agent in a new session",
                None => "Send in a new session",
            };
            vec![copy, (Act::Anew, format!("{to}{risk}")), discard]
        } else {
            let again = (Act::Again, format!("Send again{risk}"));
            vec![again, (Act::Edit, "Edit".to_owned()), copy, discard]
        }
    }
}

impl State {
    /// What an approval of a call for always is called: the rule it adds, or the tool alone where that isn't known. A person
    /// ticks it by its name, so that has all that it allows, whatever else of the call is in view. The calls it allows are
    /// set apart, so that a value which is empty, or ends in a space, is seen to be so.
    pub fn always_label(&self, ask: &Pending) -> String {
        let allows = self.shown_chat().map(|chat| self.allows_of(chat, ask));
        match allows {
            Some(Allows::Rule { rule, .. }) => {
                format!("Always allow \u{201c}{}\u{201d}", rule.calls())
            }
            _ => format!("Always allow {}", marked_strictly(&ask.call.name)),
        }
    }

    /// A session that the list shows, and the date it was last used, in words.
    pub fn listed(&self, id: SessionId) -> Option<(&Session, String)> {
        let View::Sessions(view) = self.view() else {
            return None;
        };
        let mut entries = view.sessions().entries().iter().flatten();
        let session = entries.find(|session| session.id == id)?;
        Some((session, session.active.local(self.zone()).date_in_words()))
    }

    pub(super) fn sessions_controls(&self, view: &SessionsView) -> Vec<InView> {
        // Where the layout has areas, those of every context are listed in one.
        let listed = (!self.has_areas()).then(|| view.sessions().entries());
        let entries = listed.into_iter().flatten().flatten();
        let sessions = entries.map(|session| InView::Session(session.id));
        let composer = [InView::Message, InView::Send];
        let controls = self.unsent_controls().chain(composer);
        let controls = controls.chain([InView::Chats, InView::Reload]);
        let controls = controls.chain(sessions);
        controls.chain([InView::Older]).collect()
    }

    pub(super) fn sessions_control(
        &self,
        view: &SessionsView,
        control: &InView,
    ) -> Option<Control> {
        let list = view.sessions();
        let has_failed = matches!(list.rest(), Rest::Failed(..));
        Some(match control {
            InView::Session(_) | InView::Reload | InView::Chats | InView::Older
                if self.has_areas() =>
            {
                return None;
            }
            InView::Chats => self.link("All chats", Location::Chats),
            InView::Session(id) => {
                let mut entries = list.entries().iter().flatten();
                let session = entries.find(|session| session.id == *id)?;
                self.link(session.called(self.zone()), self.side(*id, None))
            }
            InView::Reload if has_failed && list.entries().is_empty() => {
                self.button(AGAIN, Command::Reload)
            }
            InView::Older if !list.entries().is_empty() => match list.rest() {
                Rest::More(_) => self.button(MORE, Command::ReadOlder),
                Rest::Failed(_, error) => {
                    self.button(format!("Try again. {error}"), Command::ReadOlder)
                }
                // It stays while the next page is read, and so does the focus on it.
                Rest::Reading(page) if page.at != At::First => Control {
                    label: MORE.to_owned(),
                    kind: Kind::Button(Err(Refusal::Unfinished(READING.to_owned()))),
                },
                Rest::Reading(_) | Rest::End => return None,
            },
            InView::Unsent(id, act) => self.unsent_control(*id, *act)?,
            _ => self.composer_control(control)?,
        })
    }

    fn unsent_controls(&self) -> impl Iterator<Item = InView> {
        self.unsent().flat_map(|unsent| {
            let acts = if unsent.is_discarded() {
                vec![Act::PutBack]
            } else {
                unsent.acts().into_iter().map(|(act, _)| act).collect()
            };
            let of = |act| InView::Unsent(unsent.id(), act);
            acts.into_iter().map(of).collect::<Vec<_>>()
        })
    }

    fn unsent_control(&self, id: UnsentId, act: Act) -> Option<Control> {
        let unsent = self.unsent().find(|it| it.id() == id)?;
        if act == Act::PutBack {
            let is_there = unsent.is_discarded();
            return is_there.then(|| self.button("Put back", Command::PutBack(id)));
        }
        let mut acts = unsent.acts().into_iter();
        let (_, label) = acts.find(|(own, _)| *own == act && !unsent.is_discarded())?;
        let command = match act {
            Act::Again => Command::SendAgain(id),
            Act::Anew => Command::SendAnew(id),
            Act::Copy => Command::CopyUnsent(id),
            Act::Edit => Command::EditUnsent(id),
            Act::Discard => Command::Discard(id),
            Act::PutBack => Command::PutBack(id),
        };
        Some(self.button(label, command))
    }

    pub(super) fn session_controls(&self, view: &SessionView) -> Vec<InView> {
        let mut controls = vec![InView::Reload, InView::Agent];
        let Some(chat) = self.shown_chat() else {
            return controls;
        };
        if shown(chat, view).is_some() {
            // What a sub-agent saved is a link, which stands with the choice of agent, before the glyphs at the row's end.
            controls.push(InView::Analysis);
            // Each answer is saved from the dialog of answers, which leads to what it was saved as, and each citation is a
            // link in the text and in the dialog of citations.
            controls.extend([InView::Citations, InView::Answers, InView::Keep]);
            let asks = chat.asks(view.agent).into_iter();
            let asks = asks.filter(|ask| chat.takes_choices(ask));
            for call in asks.filter_map(|ask| chat.number(ask)) {
                // What belongs to a decision comes before it, since that ends the matter.
                controls.extend([
                    InView::Always(call),
                    InView::AddNote(call),
                    InView::Note(call),
                    InView::Approve(call),
                    InView::Deny(call),
                ]);
            }
        }
        controls.push(InView::Undecided);
        controls.extend(self.unsent_controls());
        controls.extend([InView::Message, InView::Send, InView::Stop]);
        controls
    }

    pub(super) fn session_control(&self, view: &SessionView, control: &InView) -> Option<Control> {
        let chat = self.shown_chat()?;
        if *control == InView::Reload {
            return self.again(SESSION_AGAIN, self.view_tries_again());
        }
        if let InView::Unsent(id, act) = control {
            return self.unsent_control(*id, *act);
        }
        let Some(thread) = chat.thread().shown() else {
            // What a person was writing as the session came to be refused stays in sight, to copy or to send once it is read.
            let holds = chat.thread().error().is_some() && !self.draft().is_empty();
            let is_theirs = matches!(control, InView::Message | InView::Send);
            return self
                .composer_control(control)
                .filter(|_| holds && is_theirs);
        };
        let lane = thread.lane(view.agent);
        Some(match control {
            // Where the place names a sub-agent that isn't there, this is the way to the main one.
            InView::Agent
                if !thread.workers().is_empty()
                    || !thread.unreadable().is_empty()
                    || view.agent.is_some() =>
            {
                self.agents(chat, thread, view)
            }
            InView::Keep => {
                let is_saved = thread.session().is_saved;
                let change = Change::SaveSession(chat.context(), chat.id(), !is_saved);
                Control {
                    label: "Save session".to_owned(),
                    kind: Kind::Check {
                        checked: is_saved,
                        toggle: self.offer(Command::Change(change)),
                    },
                }
            }
            InView::Answers if view.agent.is_none() && !self.answers().is_empty() => {
                self.button("Answers", Command::Begin(Task::Answers))
            }
            InView::Citations if lane.is_some_and(|it| !it.citations().is_empty()) => {
                self.button("Citations", Command::Begin(Task::Citations))
            }
            InView::Analysis => {
                let worker = thread.worker(view.agent?)?.subagent();
                let (context, item) = (worker.target, worker.item?);
                self.link("Saved analysis", Location::Item { context, item })
            }
            InView::Always(call)
            | InView::AddNote(call)
            | InView::Note(call)
            | InView::Approve(call)
            | InView::Deny(call) => {
                let ask = chat.ask_of(view.agent, *call)?;
                self.decision_control(chat, ask, control)?
            }
            InView::Undecided => {
                let agent = chat.undecided_beside(view.agent)?;
                let name = agent.and_then(|agent| agents::name(thread, agent));
                let name = name.map_or("The main agent".to_owned(), |it| it.to_string());
                self.link(
                    format!("{name} still waits for your choices"),
                    self.side(view.session, agent),
                )
            }
            InView::Stop => Control {
                label: "Stop".to_owned(),
                kind: Kind::Button(self.stop_offer().filter(Result::is_ok)?),
            },
            _ => self.composer_control(control)?,
        })
    }

    fn agents(&self, chat: &Chat, thread: &Thread, view: &SessionView) -> Control {
        let others = agents::names(thread).into_iter().map(|(id, name)| {
            let over = thread.worker(id).map(|it| it.subagent().target);
            let on = match over.map_or(Called::Unread, |over| self.called(over)) {
                Called::Path(path) => Some(path),
                // It joins once it is read, and says nothing where it can't be.
                Called::Reading | Called::Unread | Called::Unasked => None,
            };
            (Some(id), name.to_string(), Some(name.alone()), on)
        });
        let main = (None, agents::MAIN.to_owned(), None, None);
        let agents: Vec<_> = [main].into_iter().chain(others).collect();
        let chosen = agents.iter().position(|(agent, ..)| *agent == view.agent);
        let option = |(agent, name, short, about)| SelectOption {
            // What it is called may be read only later.
            id: Some(node_id(&agent)),
            short,
            state: Some(agents::stands(chat, agent)).filter(|it| !it.is_empty()),
            about,
            ..SelectOption::new(
                name,
                self.offer(Command::Open(self.side(view.session, agent))),
            )
        };
        Control {
            label: "Agent".to_owned(),
            kind: Kind::Select {
                chosen,
                options: agents.into_iter().map(option).collect(),
            },
        }
    }

    /// What a sub-agent of the session that shows is called.
    pub fn agent_named(&self, agent: SubagentId) -> Option<AgentName> {
        agents::name(self.shown_chat()?.thread().shown()?, agent)
    }

    /// Why the agent whose side of a session shows takes no message, where that is so.
    pub fn takes_none(&self) -> Option<Refusal> {
        let View::Session(view) = self.view() else {
            return None;
        };
        self.check_agent(view.session, view.agent).err()
    }

    /// Whose a call of the session that shows is, in words.
    pub fn whose(&self, ask: &Pending) -> Option<String> {
        Some(self.shown_chat()?.whose(ask))
    }

    fn decision_control(&self, chat: &Chat, ask: &Pending, control: &InView) -> Option<Control> {
        let call = chat.number(ask)?;
        let chosen = chat.chosen(call);
        Some(match control {
            InView::Approve(_) | InView::Deny(_) => {
                let approves = matches!(control, InView::Approve(_));
                let word = if approves { "Approve" } else { "Deny" };
                Control {
                    label: match chat.sends_all(ask) {
                        false => format!("{word} {KEPT}"),
                        true if chat.count_waiting() > 1 => format!("{word} {SENDS_ALL}"),
                        true => word.to_owned(),
                    },
                    kind: Kind::Button(self.decides(chat.id(), ask, approves)),
                }
            }
            // Where that rule goes, and whether it decides there, `State::allows` says.
            InView::Always(_) => Control {
                label: self.always_label(ask),
                kind: Kind::Check {
                    checked: chosen.always,
                    toggle: self.offer(Command::Choose(
                        chat.id(),
                        ask.clone(),
                        Choice::Always(!chosen.always),
                    )),
                },
            },
            InView::AddNote(_) if !chosen.has_note => self.button(ADD_NOTE, Command::AddNote(call)),
            // Nothing is sent from it: what is written here goes with a denial.
            InView::Note(_) if chosen.has_note => Control {
                label: NOTE.to_owned(),
                kind: Kind::Lines,
            },
            _ => return None,
        })
    }

    /// What deciding on a call does: it sends that with what was chosen on the others, or keeps it until they are decided.
    pub fn decides(&self, session: SessionId, ask: &Pending, approves: bool) -> Offer {
        let chat = self.chat(session).ok_or(Refusal::NotThere)?;
        let choice = if approves {
            Choice::Approve
        } else {
            Choice::Deny
        };
        let command = if chat.sends_all(ask) {
            let all = chat.decisions_with(Some((ask, approves)))?;
            Command::Decide(chat.id(), ask.clone(), approves, all)
        } else {
            Command::Choose(chat.id(), ask.clone(), choice)
        };
        self.offer(command)
    }

    fn composer_control(&self, control: &InView) -> Option<Control> {
        let is_answering = match self.view() {
            View::Session(view) => self.standing(view.session) == Standing::Answering,
            _ => false,
        };
        Some(match control {
            InView::Message => Control {
                label: "Message".to_owned(),
                kind: Kind::Area {
                    submit: self.say_by_key(false),
                    urgent: self.say_by_key(is_answering),
                },
            },
            // While an answer streams, Stop stands in its place, and the keys of the message queue it or interrupt.
            InView::Send if !is_answering => Control {
                label: "Send".to_owned(),
                kind: Kind::Button(self.say_draft(false)),
            },
            _ => return None,
        })
    }

    /// What the empty message says: what it is for, or while an answer streams, what its keys do.
    pub fn message_prompt(&self) -> &'static str {
        match self.view() {
            View::Session(view) if self.standing(view.session) == Standing::Answering => {
                if cfg!(target_os = "macos") {
                    "Enter queues \u{b7} \u{2318}+Enter interrupts"
                } else {
                    "Enter queues \u{b7} Ctrl+Enter interrupts"
                }
            }
            View::Session(_) => "Ask a follow-up",
            _ => "Ask about this context",
        }
    }

    /// Sends what is written where the client is.
    fn say_draft(&self, interrupts: bool) -> Offer {
        let (address, agent) = self.here().ok_or(Refusal::NotThere)?;
        let message = NewMessage::new(self.draft());
        let message = message.map_err(|error| Refusal::Unfinished(error.to_string()))?;
        let message = message.to(agent);
        let message = if interrupts {
            message.interrupting()
        } else {
            message
        };
        self.offer(Command::Say(address, message))
    }

    /// Sends it by a key of the field, to which the focus may have fallen just now.
    fn say_by_key(&self, interrupts: bool) -> Offer {
        self.check_keys()?;
        self.say_draft(interrupts)
    }

    /// Stops the answer that streams into the session that shows, if it shows one.
    pub(super) fn stop_offer(&self) -> Option<Offer> {
        match self.view() {
            View::Session(view) => Some(self.offer(Command::Stop(view.session))),
            _ => None,
        }
    }

    fn side(&self, session: SessionId, agent: Option<SubagentId>) -> Location {
        Location::Session {
            context: self.selected(),
            session,
            agent,
        }
    }
}

fn shown<'a>(chat: &'a Chat, view: &SessionView) -> Option<(&'a Thread, &'a Lane)> {
    let thread = chat.thread().shown()?;
    Some((thread, thread.lane(view.agent)?))
}

/// The items a side cites, each once, in the order they are first cited.
pub(crate) fn cited(lane: &Lane) -> Vec<ItemId> {
    let mut items = Vec::new();
    for occurrence in lane.citations().into_iter().flat_map(|it| &it.occurrences) {
        if !items.contains(&occurrence.item) {
            items.push(occurrence.item);
        }
    }
    items
}
