//! Chat: the list of sessions, one session, the calls that wait for a decision, and the composer.

use mikoshi_domain::chat::thread::{Lane, Thread};
use mikoshi_domain::chat::{NewMessage, Pending, Session};
use mikoshi_domain::hidden::marked_strictly;
use mikoshi_domain::id::{ItemId, SessionId, SubagentId};

use super::{Act, Control, InView, Offer};
use crate::chat::{Chat, Standing};
use crate::command::{Change, Choice, Command, Refusal, Task};
use crate::drafts::{Unsent, UnsentId};
use crate::kit::controls::Kind;
use crate::kit::list::Rest;
use crate::location::Location;
use crate::state::State;
use crate::view::{SessionView, SessionsView, View};
use native_core::page::At;

/// What reads the next page of sessions, and what is said while it is read.
const MORE: &str = "More sessions";
const READING: &str = "More sessions are being read.";
/// Why Enter does nothing in a note.
const NOTE: &str = "Send decisions sends the note.";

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

/// What an approval for always is called.
pub fn always_label(ask: &Pending) -> String {
    format!("Always allow {}", marked_strictly(&ask.call.name))
}

impl State {
    /// A session that the list shows, and when it was last used, in words.
    pub fn listed(&self, id: SessionId) -> Option<(&Session, String)> {
        let View::Sessions(view) = self.view() else {
            return None;
        };
        let mut entries = view.sessions().entries().iter().flatten();
        let session = entries.find(|session| session.id == id)?;
        Some((session, session.active.local(self.zone()).in_words()))
    }

    pub(super) fn sessions_controls(&self, view: &SessionsView) -> Vec<InView> {
        let entries = view.sessions().entries().iter().flatten();
        let sessions = entries.map(|session| InView::Session(session.id));
        let composer = [InView::Message, InView::Send, InView::Reload];
        let controls = self.unsent_controls().chain(composer).chain(sessions);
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
            InView::Session(id) => {
                let mut entries = list.entries().iter().flatten();
                let session = entries.find(|session| session.id == *id)?;
                let made = session.created.local(self.zone()).in_words();
                self.link(format!("Session of {made}"), self.side(*id, None))
            }
            InView::Reload if has_failed && list.entries().is_empty() => {
                self.button("Try again", Command::Reload)
            }
            InView::Older if !list.entries().is_empty() => match list.rest() {
                Rest::More(_) => self.button(MORE, Command::ReadOlder),
                Rest::Failed(_, error) => {
                    self.button(format!("Try again: {error}"), Command::ReadOlder)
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
        if let Some((thread, lane)) = shown(chat, view) {
            controls.extend([InView::Citations, InView::Answers, InView::Keep]);
            // Each answer is saved from the dialog of answers, and each citation is a link in the text and in the
            // dialog of citations.
            let turns = lane.turns().iter().flatten();
            controls.extend(turns.map(|turn| InView::Saved(turn.seq)));
            let workers = thread.workers().iter().map(|worker| worker.subagent().id);
            controls
                .extend(workers.flat_map(|agent| [InView::Worker(agent), InView::Analysis(agent)]));
            for ask in chat.asks(view.agent) {
                controls.extend([
                    InView::Verdict(ask.id),
                    InView::Always(ask.id),
                    InView::Note(ask.id),
                ]);
            }
        }
        controls.extend([InView::Undecided, InView::Decide]);
        controls.extend(self.unsent_controls());
        controls.extend([InView::Message, InView::Send, InView::Stop]);
        controls
    }

    pub(super) fn session_control(&self, view: &SessionView, control: &InView) -> Option<Control> {
        let chat = self.shown_chat()?;
        if *control == InView::Reload {
            let side = chat.side().and_then(|side| side.error());
            let has_failed = chat.thread().error().or(chat.stale()).or(side).is_some();
            return has_failed.then(|| self.button("Try again", Command::Reload));
        }
        if let InView::Unsent(id, act) = control {
            return self.unsent_control(*id, *act);
        }
        let (thread, lane) = shown(chat, view)?;
        Some(match control {
            InView::Agent if !thread.workers().is_empty() => self.agents(chat, thread, view),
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
            InView::Citations if !lane.citations().is_empty() => {
                self.button("Citations", Command::Begin(Task::Citations))
            }
            InView::Saved(seq) if view.agent.is_none() => {
                let item = self.saved_answer(*seq)?.item;
                self.item_link(format!("The analysis of answer {seq}"), item)
            }
            InView::Worker(agent) if view.agent.is_none() => {
                let worker = thread.worker(*agent)?.subagent();
                self.link(
                    format!(
                        "{}, {}",
                        self.agent_name(thread, *agent),
                        worker.status.as_str()
                    ),
                    self.side(view.session, Some(*agent)),
                )
            }
            InView::Analysis(agent) => {
                let item = thread.worker(*agent)?.subagent().item?;
                let name = self.agent_name(thread, *agent);
                self.item_link(format!("The analysis of {name}"), item)
            }
            InView::Verdict(id) | InView::Always(id) | InView::Note(id) => {
                let asks = chat.asks(view.agent);
                let ask = asks.into_iter().find(|ask| ask.id == *id)?;
                self.decision_control(chat, ask, control)?
            }
            InView::Undecided => {
                let agent = chat.undecided_beside(view.agent)?;
                let name = agent.map_or("The main agent".to_owned(), |agent| {
                    self.agent_name(thread, agent)
                });
                self.link(
                    format!("{name} still waits for your choices"),
                    self.side(view.session, agent),
                )
            }
            InView::Decide => {
                thread.asks().next()?;
                Control {
                    label: "Send decisions".to_owned(),
                    kind: Kind::Button(self.decide_offer(chat)),
                }
            }
            InView::Stop => Control {
                label: "Stop".to_owned(),
                kind: Kind::Button(self.stop_offer().filter(Result::is_ok)?),
            },
            _ => self.composer_control(control)?,
        })
    }

    fn agents(&self, chat: &Chat, thread: &Thread, view: &SessionView) -> Control {
        let workers = thread
            .workers()
            .iter()
            .map(|worker| Some(worker.subagent().id));
        let agents: Vec<Option<SubagentId>> = [None].into_iter().chain(workers).collect();
        let option = |agent: &Option<SubagentId>| {
            let mut label = match agent.and_then(|agent| thread.worker(agent)) {
                None => "Main agent".to_owned(),
                Some(worker) => {
                    let worker = worker.subagent();
                    let name = self.agent_name(thread, worker.id);
                    format!("{name} \u{b7} {}", worker.status.as_str())
                }
            };
            if !chat.asks(*agent).is_empty() {
                label.push_str(" \u{b7} decision waiting");
            }
            let to = Command::Open(self.side(view.session, *agent));
            (label, self.offer(to))
        };
        Control {
            label: "Agent".to_owned(),
            kind: Kind::Choice {
                keys: Vec::new(),
                chosen: agents.iter().position(|agent| *agent == view.agent),
                options: agents.iter().map(option).collect(),
            },
        }
    }

    /// A sub-agent by its name, and by the context it works over when it has none.
    fn agent_name(&self, thread: &Thread, agent: SubagentId) -> String {
        let worker = thread.worker(agent).map(|worker| worker.subagent());
        let name = worker.and_then(|worker| worker.name.clone());
        let target = || worker.map(|worker| self.subject(worker.target).to_string());
        name.or_else(target).unwrap_or_else(|| agent.to_string())
    }

    /// What a sub-agent of the session that shows is called.
    pub fn agent_named(&self, agent: SubagentId) -> Option<String> {
        let thread = self.shown_chat()?.thread().shown()?;
        Some(marked_strictly(&self.agent_name(thread, agent)))
    }

    /// Whose a call of the session that shows is, in words.
    pub fn whose(&self, ask: &Pending) -> Option<String> {
        let chat = self.shown_chat()?;
        let thread = chat.thread().shown()?;
        Some(chat.whose(ask, |agent| self.agent_name(thread, agent)))
    }

    fn decision_control(&self, chat: &Chat, ask: &Pending, control: &InView) -> Option<Control> {
        let chosen = chat.chosen(ask.id);
        let choose = |choice| self.offer(Command::Choose(chat.id(), ask.clone(), choice));
        let name = marked_strictly(&ask.call.name);
        Some(match control {
            InView::Verdict(_) => Control {
                label: format!("Decision on {name}"),
                kind: Kind::Choice {
                    keys: Vec::new(),
                    chosen: chosen.approves.map(|approves| usize::from(!approves)),
                    options: vec![
                        ("Approve".to_owned(), choose(Choice::Approve)),
                        ("Deny".to_owned(), choose(Choice::Deny)),
                    ],
                },
            },
            // Which rule that is, `State::allows` says.
            InView::Always(_) if chosen.approves == Some(true) => Control {
                label: always_label(ask),
                kind: Kind::Check {
                    checked: chosen.always,
                    toggle: choose(Choice::Always(!chosen.always)),
                },
            },
            InView::Note(_) if chosen.approves == Some(false) => {
                // Enter sends nothing: what is written here is one part of what goes out together.
                let nothing = || Err(Refusal::Unfinished(NOTE.to_owned()));
                Control {
                    label: "Note to the model (optional)".to_owned(),
                    kind: Kind::Area {
                        submit: nothing(),
                        urgent: nothing(),
                    },
                }
            }
            _ => return None,
        })
    }

    fn decide_offer(&self, chat: &Chat) -> Offer {
        let decided = chat.decisions()?;
        self.offer(Command::Decide(chat.id(), decided))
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
                    submit: self.say_draft(false),
                    urgent: self.say_draft(is_answering),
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

    /// Stops the answer that streams into the session that shows, if it shows one.
    pub(super) fn stop_offer(&self) -> Option<Offer> {
        match self.view() {
            View::Session(view) => Some(self.offer(Command::Stop(view.session))),
            _ => None,
        }
    }

    fn item_link(&self, label: String, item: ItemId) -> Control {
        let context = self.selected();
        self.link(label, Location::Item { context, item })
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
