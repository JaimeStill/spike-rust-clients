//! The main pane: a page of items, one item, and a search.

use std::num::{NonZeroU16, NonZeroU64};

use super::{Control, InView, path_label};
use crate::command::{Change, Command, Refusal, Task};
use crate::kit::controls::{Key, Kind, OwnKey};
use crate::location::Location;
use crate::state::State;
use crate::view::{ItemView, SearchView, View};

impl State {
    pub(super) fn view_controls(&self) -> Vec<InView> {
        let mut controls = vec![InView::Top, InView::Context, InView::Chat];
        match self.view() {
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
                controls.extend([InView::Delete, InView::Retry, InView::Stages]);
                controls.extend([InView::Save, InView::Reload]);
                controls.extend([InView::Fetch, InView::FetchBelow, InView::SaveBelow]);
                controls.extend((0..view.links().len()).map(InView::Origin));
            }
            View::Search(view) => {
                controls.extend([InView::Filters, InView::Reload]);
                let found = view.asked().and_then(|asked| asked.found.shown());
                let found = found.into_iter().flat_map(|found| &found.matches.found);
                controls.extend(found.map(|it| InView::Match(it.text_sha256, it.item)));
            }
            View::Signals => {}
            View::Unknown(_) => controls.push(InView::Home),
        }
        controls
    }

    pub(super) fn view_control(&self, control: &InView) -> Option<Control> {
        let top = |label: &str| Control {
            label: label.to_owned(),
            kind: Kind::Inert,
        };
        // The way down failing is every view's trouble too, and says why, as a tree's failed row does.
        let reload = |has_failed: bool| match self.path().error() {
            Some(error) => Some(self.button(format!("Try again: {error}"), Command::Reload)),
            None => has_failed.then(|| self.button("Try again", Command::Reload)),
        };
        match (self.view(), control) {
            (View::Signals | View::Unknown(_), InView::Context | InView::Chat) => None,
            (_, InView::Context) => Some(self.link("Context", Location::Context(self.selected()))),
            (_, InView::Chat) => Some(self.link("Chat", Location::Sessions(self.selected()))),
            (View::Sessions(_), InView::Top) => Some(top("Chat")),
            (View::Session(_), InView::Top) => Some(top("Chat session")),
            (View::Sessions(view), control) => self.sessions_control(view, control),
            (View::Session(view), control) => self.session_control(view, control),
            (View::Context(_), InView::Top) => Some(top("Items")),
            (View::Search(_), InView::Top) => Some(top("Search")),
            (View::Signals, InView::Top) => Some(top("Signals")),
            (View::Unknown(_), InView::Top) => Some(top("Not found")),
            (View::Item(view), InView::Top) => {
                let detail = view.detail().shown();
                Some(top(detail.map_or("Item", |detail| &detail.item.name)))
            }
            (View::Context(view), InView::Reload) => reload(view.covered().error().is_some()),
            (View::Item(view), InView::Reload) => reload(view.detail().error().is_some()),
            (View::Search(view), InView::Reload) => reload(
                view.asked()
                    .is_some_and(|asked| asked.found.error().is_some()),
            ),
            (View::Unknown(_), InView::Home) => {
                Some(self.link("Go to the root context", Location::HOME))
            }
            (View::Context(_), control) => self.list_control(control),
            (View::Item(view), control) => self.item_control(view, control),
            (View::Search(view), control) => self.search_control(view, control),
            _ => None,
        }
    }

    pub(super) fn list_control(&self, control: &InView) -> Option<Control> {
        let View::Context(view) = self.view() else {
            return None;
        };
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
                self.link(&item.name, Location::Item { context, item: *id })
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
                let stops = ends.flat_map(|(_, keys)| keys.map(|key| (key, OwnKey::Is(key))));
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
            | InView::SaveBelow
            | InView::Stages
            | InView::Fetch
            | InView::FetchBelow => self.content_control(view, control)?,
            InView::Retry if view.ingest()?.is_retryable() => {
                self.button("Retry", Command::Change(Change::RetryIngest(view.id())))
            }
            InView::Delete => self.button("Delete", Command::Begin(Task::DeleteItem)),
            InView::Origin(index) => {
                let link = view.links().into_iter().nth(*index)?;
                self.link(origin_label(view, &link), link)
            }
            _ => return None,
        })
    }

    pub(super) fn search_control(&self, view: &SearchView, control: &InView) -> Option<Control> {
        Some(match control {
            InView::Filters => {
                let label = match view.conditions().as_slice().len() {
                    0 => "Filters".to_owned(),
                    count => format!("Filters, {count} applied"),
                };
                self.button(label, Command::Begin(Task::FilterSearch))
            }
            InView::Match(text, item) => {
                let found = view.asked()?.found.shown()?.matches.found.iter();
                let mut found = found.filter(|it| (it.text_sha256, it.item) == (*text, *item));
                let found = found.next()?;
                let name = found.name.clone().unwrap_or_else(|| item.to_string());
                let context = self.selected();
                self.link(
                    name,
                    Location::Item {
                        context,
                        item: *item,
                    },
                )
            }
            _ => return None,
        })
    }
}

fn origin_label(view: &ItemView, link: &Location) -> String {
    let names = view.names();
    match link {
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
        other => other.to_string(),
    }
}
