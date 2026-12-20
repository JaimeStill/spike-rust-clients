//! What the main pane shows at each place.

use mikoshi_domain::error::Error;
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::items::{ItemDetail, Making, Origin, Provenance};
use mikoshi_domain::search::{Conditions, Query, Search};
use native_sdk::page::PageRequest;

use crate::kit::load::Load;
use crate::location::{Location, Terms, UnknownPath};
use crate::request::{Covered, Found, Names, Request};

/// What the main pane shows. The context it is in is the state's selected one, and isn't repeated here.
#[derive(Debug, Clone, PartialEq)]
pub enum View {
    /// The items a context covers.
    Context(ContextView),
    /// One item.
    Item(ItemView),
    /// A search.
    Search(SearchView),
    /// The signal flow, which a later slice fills.
    Signals,
    /// Nothing lives here.
    Unknown(UnknownPath),
}

/// The items a context covers, a page at a time.
#[derive(Debug, Clone, PartialEq)]
pub struct ContextView {
    pub(crate) page: PageRequest,
    pub(crate) covered: Load<Covered, Error>,
}

/// One item.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemView {
    pub(crate) id: ItemId,
    pub(crate) detail: Load<ItemDetail, Error>,
    pub(crate) names: Option<Names>,
}

/// A search, or the prompt for one.
#[derive(Debug, Clone, PartialEq)]
pub struct SearchView {
    pub(crate) conditions: Conditions,
    pub(crate) asked: Option<Asked>,
}

/// A search that was asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    /// What to find.
    pub query: Query,
    /// What was found.
    pub found: Load<Found, Error>,
}

impl ContextView {
    /// The page that shows or is being read.
    pub fn page(&self) -> &PageRequest {
        &self.page
    }

    /// The items.
    pub fn covered(&self) -> &Load<Covered, Error> {
        &self.covered
    }
}

impl ItemView {
    /// The item's id.
    pub fn id(&self) -> ItemId {
        self.id
    }

    /// The item.
    pub fn detail(&self) -> &Load<ItemDetail, Error> {
        &self.detail
    }

    /// Names for the links of its [`origin`](Self::origin), or `None` until they are read. A link with no
    /// name here shows its id.
    pub fn names(&self) -> Option<&Names> {
        self.names.as_ref()
    }

    /// Where an analysis came from.
    pub fn origin(&self) -> Option<&Origin> {
        match &self.detail.shown()?.origin {
            Provenance::Known(origin) => Some(origin),
            Provenance::None | Provenance::Unreadable => None,
        }
    }

    /// The places its origin leads to, each once: the contexts, then the items it cites or continues. The
    /// items are seen from the context the citations were found in.
    pub fn links(&self) -> Vec<Location> {
        let Some(origin) = self.origin() else {
            return Vec::new();
        };
        let mut contexts = vec![origin.context];
        let mut items = Vec::new();
        if let Making::Bound {
            target, subagent, ..
        } = &origin.making
        {
            contexts.insert(0, *target);
            items.extend(subagent.iter().filter_map(|subagent| subagent.continues));
        }
        let context = contexts[0];
        let cited = origin.citations.iter().flat_map(|cited| &cited.occurrences);
        items.extend(cited.map(|occurrence| occurrence.item));
        let items = items
            .into_iter()
            .map(|item| Location::Item { context, item });
        let mut links = Vec::new();
        for link in contexts.into_iter().map(Location::Context).chain(items) {
            if !links.contains(&link) {
                links.push(link);
            }
        }
        links
    }
}

impl SearchView {
    /// What narrows it.
    pub fn conditions(&self) -> &Conditions {
        &self.conditions
    }

    /// The search, or `None` before anything was asked, when the view prompts for it.
    pub fn asked(&self) -> Option<&Asked> {
        self.asked.as_ref()
    }

    /// The conditions the service refused, by their place.
    pub fn refused(&self) -> &[usize] {
        match self.asked.as_ref().and_then(|asked| asked.found.error()) {
            Some(Error::Conditions { refused, .. }) => refused,
            _ => &[],
        }
    }

    pub(crate) fn terms(&self) -> Terms {
        Terms {
            query: self.asked.as_ref().map(|asked| asked.query.clone()),
            conditions: self.conditions.clone(),
        }
    }
}

impl View {
    /// What shows first at `location`.
    pub(crate) fn at(location: Location) -> Self {
        match location {
            Location::Context(_) => Self::Context(ContextView {
                page: PageRequest::default(),
                covered: Load::Reading(None),
            }),
            Location::Item { item, .. } => Self::Item(ItemView {
                id: item,
                detail: Load::Reading(None),
                names: None,
            }),
            Location::Search { terms, .. } => Self::Search(SearchView {
                conditions: terms.conditions,
                asked: terms.query.map(|query| Asked {
                    query,
                    found: Load::Reading(None),
                }),
            }),
            Location::Signals => Self::Signals,
            Location::Unknown(path) => Self::Unknown(path),
        }
    }

    pub(crate) fn location(&self, context: ContextId) -> Location {
        match self {
            Self::Context(_) => Location::Context(context),
            Self::Item(view) => Location::Item {
                context,
                item: view.id,
            },
            Self::Search(view) => Location::Search {
                context,
                terms: view.terms(),
            },
            Self::Signals => Location::Signals,
            Self::Unknown(path) => Location::Unknown(path.clone()),
        }
    }

    pub(crate) fn read_again(&mut self) {
        match self {
            Self::Context(view) => view.covered.again(),
            Self::Item(view) => view.detail.again(),
            Self::Search(view) => {
                if let Some(asked) = &mut view.asked {
                    asked.found.again();
                }
            }
            Self::Signals | Self::Unknown(_) => {}
        }
    }

    pub(crate) fn waits_for(&self, context: ContextId) -> Option<Request> {
        match self {
            Self::Context(view) => view
                .covered
                .is_reading()
                .then(|| Request::Covered(context, view.page.clone())),
            Self::Item(view) if view.detail.is_reading() => Some(Request::Item(view.id)),
            Self::Item(view) => {
                let (mut contexts, mut items) = (Vec::new(), Vec::new());
                for link in view.links() {
                    match link {
                        Location::Context(context) => contexts.push(context),
                        Location::Item { item, .. } => items.push(item),
                        _ => {}
                    }
                }
                let is_named = view.names.is_some() || (contexts.is_empty() && items.is_empty());
                (!is_named).then_some(Request::Names(view.id, contexts, items))
            }
            Self::Search(view) => {
                let asked = view
                    .asked
                    .as_ref()
                    .filter(|asked| asked.found.is_reading())?;
                Some(Request::Search(Search {
                    context,
                    query: asked.query.clone(),
                    conditions: view.conditions.clone(),
                    size: None,
                }))
            }
            Self::Signals | Self::Unknown(_) => None,
        }
    }
}
