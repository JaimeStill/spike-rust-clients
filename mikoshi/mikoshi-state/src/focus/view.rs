//! The main pane: a page of items, one item, and a search.

use std::num::{NonZeroU16, NonZeroU64};

use mikoshi_domain::signals::Job;

use super::chats::{CHATS, IN_VIEW, NEW_CHAT, OfChats};
use super::{AGAIN, CONTEXT_TASKS, Control, InView, PROCESS_AGAIN, context_label, path_label};
use crate::command::{Change, Command, ListRow, Refusal, Task};
use crate::kit::controls::{Key, Kind, SelectOption, Short, node_id};
use crate::location::Location;
use crate::request::Names;
use crate::signals::{NO_JOB, SignalsView};
use crate::state::{State, begins_chat};
use crate::view::{ContextView, ItemView, Lead, SearchView, View};

impl State {
    /// What can be done with the selected context from here. In a layout with areas that belongs to the files, and not to a new
    /// chat about it; without them its name stands over both, with one set of actions.
    ///
    /// A list of one context's chats would be neither: whoever adds it to a layout with areas decides that for it.
    fn context_tasks(&self, view: &View) -> &'static [Task] {
        match view {
            View::Context(_) => &CONTEXT_TASKS,
            View::Sessions(_) if !self.has_areas() => &CONTEXT_TASKS,
            _ => &[],
        }
    }

    /// The controls of the main pane: all that belong to what it shows, but for those that the list beside it has.
    pub(super) fn view_controls(&self) -> Vec<InView> {
        let mut controls = self.controls_of(self.view());
        controls.retain(|it| !self.went_with_list(it) || self.has_own_heading(it));
        controls
    }

    pub(super) fn list_controls(&self) -> Vec<InView> {
        if !self.has_list() {
            return Vec::new();
        }
        let mut controls = self.controls_of(self.listing());
        controls.retain(|it| !begins_chat(it));
        controls
    }

    fn controls_of(&self, view: &View) -> Vec<InView> {
        let mut controls = vec![InView::Top, InView::Context, InView::Chat];
        if self.has_areas() {
            // The ways to the areas lead there, and the tree beside.
            controls.truncate(1);
        } else if matches!(view, View::Item(_) | View::NewChat | View::Session(_)) {
            // Its name stands with what can be done with it, beneath the tabs.
            controls.rotate_left(1);
        }
        // The line that it is in stands over the view.
        controls.insert(0, InView::Undo);
        controls.extend(self.context_tasks(view).iter().copied().map(InView::Begin));
        match view {
            // They are beside it, with the way to a new one over them.
            View::Chats if self.lists_chats_beside() => {}
            View::Chats => {
                controls.extend(self.chats_controls(IN_VIEW));
            }
            View::NewChat => controls.extend(self.composer_controls()),
            View::Sessions(view) => controls.extend(self.sessions_controls(view)),
            View::Session(view) => controls.extend(self.session_controls(view)),
            View::Context(view) => {
                controls.push(InView::Reload);
                let covered = view.covered().shown();
                let entries = covered.into_iter().flat_map(|covered| &covered.page.items);
                controls.extend(entries.flatten().map(|item| InView::Item(item.id)));
                controls.extend([InView::PageSize, InView::PreviousPage]);
                controls.extend([InView::PageNumber, InView::NextPage]);
            }
            View::Item(view) => {
                // The same ones in the same order, whatever kind of file it is.
                controls.extend([
                    InView::Save,
                    InView::Details,
                    InView::OpenCopy,
                    InView::Delete,
                ]);
                controls.extend([InView::Retry, InView::Reload]);
                controls.extend([InView::Fetch, InView::FetchBelow]);
                let leads = view.leads().into_iter().map(|(lead, _)| lead);
                let (about, from): (Vec<_>, Vec<_>) =
                    leads.partition(|it| !matches!(it, Lead::Continues | Lead::Cited(..)));
                controls.extend(about.into_iter().map(InView::Origin));
                controls.push(InView::Prompt);
                controls.extend(from.into_iter().map(InView::Origin));
                // On the strip beneath the content.
                controls.push(InView::Play);
                if self.pdf().is_some() {
                    controls.push(InView::TryPage);
                }
            }
            View::Search(view) => {
                controls.extend([InView::Filters, InView::Reload]);
                let found = view
                    .found()
                    .into_iter()
                    .flat_map(|found| &found.matches.found);
                controls.extend(found.map(|it| InView::Match(it.text_sha256, it.item)));
            }
            View::Signals(_) => controls.extend([InView::Events, InView::Job, InView::Reload]),
            View::Unknown(_) => controls.push(InView::Home),
        }
        controls
    }

    pub(super) fn view_control(&self, control: &InView) -> Option<Control> {
        if self.has_own_heading(control) {
            return Some(Control {
                label: NEW_CHAT.to_owned(),
                kind: Kind::Inert,
            });
        }
        let is_here = !self.went_with_list(control);
        is_here.then(|| self.control_of(self.view(), control))?
    }

    pub(super) fn list_control(&self, control: &InView) -> Option<Control> {
        let is_here = self.has_list() && !begins_chat(control);
        is_here.then(|| self.control_of(self.listing(), control))?
    }

    /// Whether this is the heading over what begins a chat, beside the list of those there are.
    fn has_own_heading(&self, control: &InView) -> bool {
        let is_new = self.keeps_list() && matches!(self.view(), View::Sessions(_));
        is_new && *control == InView::Top
    }

    /// What a row of a list is. Where the list stays, a click only has it opened beside, and Enter goes into that.
    pub(super) fn list_row(&self, label: String, row: ListRow, leads: Command) -> Control {
        let kind = if self.keeps_list() {
            Kind::Row {
                activate: Some(Ok(Command::Look(row))),
                moves: Vec::new(),
                acts: vec![(Key::Enter, Ok(Command::GoInto(row)))],
            }
        } else {
            Kind::Link(self.offer(leads))
        };
        Control { label, kind }
    }

    fn control_of(&self, view: &View, control: &InView) -> Option<Control> {
        let top = |label: &str| Control {
            label: label.to_owned(),
            kind: Kind::Inert,
        };
        // The way down failing is every view's trouble too, and says why, as a tree's failed row does.
        let reload = || {
            let mut button = self.again(AGAIN, self.tries_again_in(view))?;
            let path = self.path().error();
            // Over the list it is said once.
            if let Some(error) = path.filter(|_| self.list().is_none() || view.is_list()) {
                button.label = format!("{}. {error}", button.label);
            }
            Some(button)
        };
        match (view, control) {
            (_, InView::Begin(task)) if self.context_tasks(view).contains(task) => {
                Some(self.button(context_label(*task)?, Command::Begin(*task)))
            }
            (_, InView::Undo) => self.altered().map(|_| self.button("Undo", Command::Undo)),
            (_, InView::Context | InView::Chat) if self.has_areas() => None,
            (View::Chats | View::Signals(_) | View::Unknown(_), InView::Context | InView::Chat) => {
                None
            }
            (_, InView::Context) => Some(self.link("Context", Location::Context(self.selected()))),
            (_, InView::Chat) => Some(self.link("Chat", Location::Sessions(self.selected()))),
            (View::Chats, InView::Top) => Some(top(CHATS)),
            (View::NewChat, InView::Top) => Some(top(NEW_CHAT)),
            (View::NewChat, InView::Unsent(id, act)) => self.unsent_control(*id, *act),
            (View::NewChat, control) => self.composer_control(control),
            (View::Chats, control) => self.chats_control(OfChats::in_view(control)?),
            (View::Sessions(_), InView::Top) if self.has_areas() => Some(top(NEW_CHAT)),
            (View::Sessions(_), InView::Top) => Some(top("Chat")),
            (View::Session(_), InView::Top) => Some(top(&self.session_called())),
            (View::Sessions(view), control) => self.sessions_control(view, control),
            (View::Session(view), control) => self.session_control(view, control),
            (View::Context(_), InView::Top) => Some(top("Items")),
            (View::Search(_), InView::Top) => Some(top("Search")),
            (View::Signals(_), InView::Top) => Some(top("Signals")),
            (View::Unknown(_), InView::Top) => Some(top("Not found")),
            (View::Item(view), InView::Top) => {
                let detail = view.detail().shown();
                Some(top(detail.map_or("Item", |detail| &detail.item.name)))
            }
            (
                View::Context(_) | View::Item(_) | View::Search(_) | View::Signals(_),
                InView::Reload,
            ) => reload(),
            (View::Unknown(_), InView::Home) => {
                Some(self.link("Go to the root context", Location::HOME))
            }
            (View::Signals(view), control) => self.signals_control(view, control),
            (View::Context(view), control) => self.items_control(view, control),
            (View::Item(view), control) => self.item_control(view, control),
            (View::Search(view), control) => self.search_control(view, control),
            _ => None,
        }
    }

    fn signals_control(&self, view: &SignalsView, control: &InView) -> Option<Control> {
        Some(match control {
            InView::Events => self.button("Events", Command::Begin(Task::Events)),
            InView::Job => {
                let flow = view.flow();
                let Some(shown) = flow.shown().map(|job| job.id) else {
                    // It stands there all the same, so that the first job moves nothing.
                    let none = SelectOption::new(NO_JOB, Err(Refusal::NoJob));
                    return Some(Control {
                        label: "Job".to_owned(),
                        kind: Kind::Select {
                            chosen: Some(0),
                            options: vec![none],
                        },
                    });
                };
                let option = |job: Job<'_>| {
                    let show = Command::ShowJob(job.id.clone());
                    // Where there is little room the day goes, and then the middle of the name, and then the time. Only the one
                    // that shows while the choice is closed needs it, of up to a thousand.
                    let short = (job.id == shown).then(|| Short {
                        name: job.name().into_owned(),
                        after: format!(" \u{b7} {}", job.started_text(self.zone())),
                        yields: true,
                        ..Short::default()
                    });
                    SelectOption {
                        // The name of its file may still be looked for.
                        id: Some(node_id(&job.id)),
                        short,
                        ..SelectOption::new(job.option(self.zone()), self.offer(show))
                    }
                };
                Control {
                    label: "Job".to_owned(),
                    kind: Kind::Select {
                        chosen: flow.jobs().position(|job| job.id == shown),
                        options: flow.jobs().map(option).collect(),
                    },
                }
            }
            _ => return None,
        })
    }

    fn items_control(&self, view: &ContextView, control: &InView) -> Option<Control> {
        let paging = view.paging()?;
        let page = |label, number: Option<NonZeroU64>| {
            let command = number.map(Command::ShowPage);
            let offer = command.map_or(Err(Refusal::NotThere), |command| self.offer(command));
            Control {
                label: String::from(label),
                kind: Kind::Button(offer),
            }
        };
        Some(match control {
            InView::Item(id) => {
                let covered = view.covered().shown()?;
                let item = covered
                    .page
                    .items
                    .iter()
                    .flatten()
                    .find(|item| item.id == *id)?;
                let context = self.selected();
                let to = Location::Item { context, item: *id };
                self.list_row(item.name.clone(), ListRow::Item(*id), Command::Open(to))
            }
            InView::PreviousPage => page("Previous page", paging.previous()),
            InView::PageNumber => Control {
                label: "Page number".to_owned(),
                kind: Kind::Field {
                    submit: self.offer(Command::ShowTypedPage),
                },
            },
            InView::NextPage => page("Next page", paging.number.checked_add(1)),
            InView::PageSize => {
                let mut sizes = vec![10, 20, 50, 100];
                let shown = u16::try_from(paging.size).ok();
                sizes.extend(shown);
                sizes.sort_unstable();
                sizes.dedup();
                let sizes: Vec<NonZeroU16> =
                    sizes.into_iter().filter_map(NonZeroU16::new).collect();
                let option = |size: &NonZeroU16| {
                    (size.to_string(), self.offer(Command::ShowPageSize(*size)))
                };
                let chosen = sizes.iter().position(|size| Some(size.get()) == shown);
                // Sizes have an order, so past the last there is nothing to go round to: that arrow means nothing.
                let ends = [
                    (Some(0), [Key::Left, Key::Up]),
                    (sizes.len().checked_sub(1), [Key::Right, Key::Down]),
                ];
                let ends = ends.into_iter().filter(|(end, _)| *end == chosen);
                let stops = ends.flat_map(|(_, keys)| keys.map(|key| (key, None)));
                Control {
                    label: "Page Size".to_owned(),
                    kind: Kind::Choice {
                        keys: stops.collect(),
                        chosen,
                        options: sizes.iter().map(option).collect(),
                    },
                }
            }
            _ => return None,
        })
    }

    pub(super) fn item_control(&self, view: &ItemView, control: &InView) -> Option<Control> {
        view.detail().shown()?;
        Some(match control {
            InView::Save
            | InView::OpenCopy
            | InView::Details
            | InView::Play
            | InView::TryPage
            | InView::Fetch
            | InView::FetchBelow => self.content_control(view, control)?,
            InView::Retry if view.ingest()?.is_retryable() => self.button(
                PROCESS_AGAIN,
                Command::Change(Change::RetryIngest(view.id())),
            ),
            InView::Delete => self.button("Delete", Command::Begin(Task::DeleteItem)),
            InView::Prompt => {
                view.origin()?.making.system_prompt()?;
                let label = if view.shows_prompt() {
                    "Hide the system prompt"
                } else {
                    "Show the system prompt"
                };
                self.button(label, Command::TogglePrompt)
            }
            InView::Origin(lead) => {
                let (_, link) = view.leads().into_iter().find(|(it, _)| it == lead)?;
                self.link(origin_label(view, &link), link)
            }
            _ => return None,
        })
    }

    pub(super) fn search_control(&self, view: &SearchView, control: &InView) -> Option<Control> {
        Some(match control {
            InView::Filters => self.button("Filters", Command::Begin(Task::FilterSearch)),
            InView::Match(text, item) => {
                let found = view.found()?.matches.found.iter();
                let mut found = found.filter(|it| (it.text_sha256, it.item) == (*text, *item));
                let found = found.next()?;
                let name = found.name.clone().unwrap_or_else(|| item.to_string());
                let leads = Command::OpenMatch(*text, *item);
                self.list_row(name, ListRow::Match(*text, *item), leads)
            }
            _ => return None,
        })
    }
}

/// What a link of an analysis's origin is called: the name of what it leads to, or its id where that isn't known, and that it
/// was deleted where that is. A session goes with its context. Whether one is there whose context is, is known once it is
/// opened, which says so: reading it is reading all of it.
fn origin_label(view: &ItemView, link: &Location) -> String {
    let names = view.names();
    let is_gone = |it: &Names| match link {
        Location::Context(id) | Location::Session { context: id, .. } => {
            it.gone.contexts.contains(id)
        }
        Location::Item { item, .. } => it.gone.items.contains(item),
        _ => false,
    };
    let label = match link {
        Location::Context(id) => {
            let path = names.and_then(|names| {
                let found = names.contexts.iter().find(|(context, _)| context == id);
                found.map(|(_, path)| path)
            });
            path.map_or(id.to_string(), path_label)
        }
        Location::Item { item, .. } => {
            let name = names.and_then(|names| names.items.iter().find(|(id, _)| id == item));
            name.map_or(item.to_string(), |(_, name)| name.clone())
        }
        Location::Session {
            agent: Some(agent), ..
        } => agent.to_string(),
        Location::Session { session, .. } => session.to_string(),
        other => other.to_string(),
    };
    if names.is_some_and(is_gone) {
        return format!("{label} (deleted)");
    }
    label
}
