//! Chat: the list of sessions, one session, the calls that wait for a decision, and the composer.

use mikoshi_domain::chat::thread::{Lane, Thread};
use mikoshi_domain::chat::{Allowance, NewMessage, Pending};
use mikoshi_domain::id::{ItemId, SessionId, SubagentId};

use super::{Control, InView, Offer};
use crate::chat::{Chat, Standing};
use crate::command::{Address, Change, Choice, Command, Refusal, Task};
use crate::kit::controls::Kind;
use crate::kit::list::Rest;
use crate::location::Location;
use crate::state::{State, is_savable};
use crate::view::{SessionView, SessionsView, View};

impl State {
    pub(super) fn sessions_controls(&self, view: &SessionsView) -> Vec<InView> {
        let entries = view.sessions().entries().iter().flatten();
        let sessions = entries.map(|session| InView::Session(session.id));
        let composer = [InView::Message, InView::Send, InView::Reload];
        let controls = composer.into_iter().chain(sessions);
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
                let kept = if session.is_saved { ", saved" } else { "" };
                let used = session.active.local(self.zone());
                let label = format!("Session, last used {used}{kept}");
                self.link(label, self.side(*id, None))
            }
            InView::Reload if has_failed && list.entries().is_empty() => {
                self.button("Try again", Command::Reload)
            }
            InView::Older if !list.entries().is_empty() => match list.rest() {
                Rest::More(_) => self.button("More", Command::ReadOlder),
                Rest::Failed(_, error) => {
                    self.button(format!("Try again: {error}"), Command::ReadOlder)
                }
                Rest::Reading(_) | Rest::End => return None,
            },
            _ => self.composer_control(control)?,
        })
    }

    pub(super) fn session_controls(&self, view: &SessionView) -> Vec<InView> {
        let mut controls = vec![InView::Reload, InView::Agent, InView::Keep];
        let Some(chat) = self.shown_chat() else {
            return controls;
        };
        if let Some((thread, lane)) = shown(chat, view) {
            controls.extend([InView::Answers, InView::Citations]);
            for turn in lane.turns().iter().flatten() {
                controls.extend([InView::SaveAnswer(turn.seq), InView::Saved(turn.seq)]);
            }
            controls.extend(cited(lane).into_iter().map(InView::Cited));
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
        controls.extend([
            InView::Undecided,
            InView::Decide,
            InView::Message,
            InView::Send,
            InView::Interrupt,
            InView::Stop,
        ]);
        controls
    }

    pub(super) fn session_control(&self, view: &SessionView, control: &InView) -> Option<Control> {
        let chat = self.shown_chat()?;
        if *control == InView::Reload {
            let side = chat.side().and_then(|side| side.error());
            let has_failed = chat.thread().error().or(chat.stale()).or(side).is_some();
            return has_failed.then(|| self.button("Try again", Command::Reload));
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
            InView::SaveAnswer(seq) if view.agent.is_none() => {
                let mut turns = lane.turns().iter().flatten();
                turns.find(|turn| turn.seq == *seq && is_savable(turn))?;
                let label = format!("Save answer {seq}");
                self.button(label, Command::Begin(Task::SaveAnswer(*seq)))
            }
            InView::Answers if view.agent.is_none() && !self.answers().is_empty() => {
                self.button("Answers", Command::Begin(Task::Answers))
            }
            InView::Citations if !lane.citations().is_empty() => {
                self.button("Citations", Command::Begin(Task::Citations))
            }
            InView::Saved(seq) if view.agent.is_none() => {
                let item = chat.saved_as(*seq)?;
                self.item_link(format!("The analysis of answer {seq}"), item)
            }
            InView::Cited(item) => {
                let cited = lane.citations().into_iter();
                let mut cited = cited.filter(|it| it.occurrences.iter().any(|it| it.item == *item));
                self.item_link(format!("Cited as {}", cited.next()?.handle), *item)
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

    fn decision_control(&self, chat: &Chat, ask: &Pending, control: &InView) -> Option<Control> {
        let chosen = chat.chosen(ask.id);
        let choose = |choice| self.offer(Command::Choose(chat.id(), ask.id, choice));
        let name = &ask.call.name;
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
            InView::Always(_) if chosen.approves == Some(true) => Control {
                label: format!("Always allow {}", self.allowance(ask)),
                kind: Kind::Check {
                    checked: chosen.always,
                    toggle: choose(Choice::Always(!chosen.always)),
                },
            },
            InView::Note(_) if chosen.approves == Some(false) => Control {
                label: format!("Note on {name}"),
                kind: Kind::Field {
                    submit: self.decide_offer(chat),
                },
            },
            _ => return None,
        })
    }

    /// What an approval for always allows, with the context in it by its names when they are known.
    fn allowance(&self, ask: &Pending) -> Allowance {
        match ask.always_allows() {
            Allowance::SubagentsOn(target) => {
                let id = target.parse().ok();
                let named = id.map(|id| self.subject(id).to_string());
                Allowance::SubagentsOn(named.unwrap_or(target))
            }
            tool => tool,
        }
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
            InView::Send => Control {
                label: if is_answering { "Queue" } else { "Send" }.to_owned(),
                kind: Kind::Button(self.say_draft(false)),
            },
            InView::Interrupt if is_answering => Control {
                label: "Interrupt".to_owned(),
                kind: Kind::Button(self.say_draft(true)),
            },
            _ => return None,
        })
    }

    /// Sends what is written where the client is.
    fn say_draft(&self, interrupts: bool) -> Offer {
        let (address, agent) = match self.view() {
            View::Sessions(_) => (Address::New(self.selected()), None),
            View::Session(view) => {
                let address = Address::Session(self.selected(), view.session);
                (address, view.agent)
            }
            _ => return Err(Refusal::NotThere),
        };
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
