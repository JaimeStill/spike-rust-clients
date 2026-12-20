//! The tree of contexts: what `mikoshi-state` has of it, as the toolkit's controls, and made-up answers for
//! what it asks the service.

use crate::session::{self, Talk};
use mikoshi_domain::contexts::{Contents, Context, ContextParts, Name, NewContext, Path};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::id::ContextId;
use mikoshi_state::command::Change;
use mikoshi_state::focus::Offer;
use mikoshi_state::request::{Answer, Outcome, Request, Trouble};
use mikoshi_state::state::State;
use mikoshi_state::tree::{Rest, RowKey, Shows, Tree, TreeId};
use native_components::{Rows, Tone, Words};
use native_sdk::error::Error as ServiceError;
use native_sdk::page::{At, Page};
use native_toolkit::router::{Key, Place, Role, route};
use native_toolkit::{Branch, Control, Many, node_id};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};

/// How many children the service sends at once.
const PAGE: usize = 50;

/// A page of a context's children, or why it can't be read.
type Children = Result<Page<Entry<Context, ContextId>>, Error>;

/// What the made-up service has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stock {
    /// A tree as a person would have it, with one context that is slow to read and one that fails.
    Some,
    /// The same, opened on a context three pages down.
    Deep,
    /// This many contexts in all, read at once.
    Many(u64),
    /// Nothing but the root.
    Empty,
    /// It never answers.
    Silent,
    /// It can't be reached, the first time.
    Broken,
}

/// The contexts: each one's id, which it's in, and its name. A name that ends in `?` is a query's.
const SOME: [(u64, u64, &str); 17] = [
    (1, 0, "Agreements"),
    (2, 0, "Invoices"),
    (3, 0, "Waiting for a signature?"),
    (4, 0, "Slow to read"),
    (5, 0, "Fails to read"),
    (6, 0, "Nothing in it"),
    (7, 1, "Carriers"),
    (8, 1, "Warehouses"),
    (9, 1, "Customs"),
    (10, 7, "Northern route"),
    (11, 7, "Coast"),
    (
        12,
        8,
        "The agreements with every warehouse between the harbor and the border, with their amendments",
    ),
    (
        13,
        8,
        "Lagervereinbarungen-und-Zusatzvereinbarungen-für-Gefahrgut-im-Nordhafen",
    ),
    (14, 8, "東京倉庫との契約"),
    (15, 13, "2025"),
    (16, 15, "Signed"),
    (17, 16, "Scans"),
];
/// The one with more children than a page.
const LONG: u64 = 2;
const SLOW: u64 = 4;
const FAILS: u64 = 5;
/// The number of the first one that is made here.
const MADE: u64 = 900_000;

/// A made-up service.
pub struct Service {
    stock: Stock,
    talk: Talk,
    has_failed: Cell<bool>,
    /// The contexts that were made since.
    made: RefCell<Vec<Context>>,
}

impl Service {
    pub fn new(stock: Stock) -> Self {
        Self::talking(stock, Talk::default())
    }

    /// One with a session too.
    pub fn talking(stock: Stock, talk: Talk) -> Self {
        Self {
            stock,
            talk,
            has_failed: Cell::new(false),
            made: RefCell::default(),
        }
    }

    /// What it answers, or `None` while it doesn't.
    pub fn answer(&self, request: &Request) -> Option<Answer> {
        match request {
            Request::Children(_, parent, page) => {
                let after = match &page.at {
                    At::After(cursor) => cursor.parse().unwrap_or(0),
                    _ => 0,
                };
                let children = self.children(number(*parent), after)?;
                Some(Answer::Children(children))
            }
            Request::Path(id) => {
                let mut way = vec![number(*id)];
                while let Some(above) = way.last().and_then(|id| self.above(*id)) {
                    way.push(above);
                }
                let contexts = way.iter().rev().filter_map(|id| self.context(*id));
                let path = Path::try_from(contexts.collect::<Vec<_>>());
                Some(Answer::Path(Ok(path.ok()?)))
            }
            Request::Session(..) => Some(Answer::Session(Box::new(session::read(self.talk)?))),
            Request::Change(Change::CreateContext(new), _) => {
                Some(Answer::Change(self.make(new)?.map_err(Trouble::Failed)))
            }
            _ => None,
        }
    }

    /// Makes a context, where there is none with its name yet.
    fn make(&self, new: &NewContext) -> Option<Result<Outcome, Error>> {
        let here = self.children(number(new.parent), 0)?.ok()?.items;
        let mut here = here.iter().flatten();
        if here.any(|context| context.name() == &new.name) {
            return Some(Err(session::refused(
                409,
                &format!("a context named {:?} is already there", new.name.as_str()),
            )));
        }
        let mut made = self.made.borrow_mut();
        let contents = match &new.filter {
            Some(filter) => Contents::Query(Some(filter.clone())),
            None => Contents::Explicit,
        };
        let context = Context::new(ContextParts {
            id: name_of(MADE + made.len() as u64)?,
            parent: Some(new.parent),
            name: new.name.clone(),
            contents,
            created: "2026-12-20T09:00:00Z".parse().ok()?,
        });
        made.push(context.ok()?.clone());
        made.last().cloned().map(Outcome::Created).map(Ok)
    }

    fn made(&self, id: u64) -> Option<Context> {
        let made = self.made.borrow();
        made.get(usize::try_from(id.checked_sub(MADE)?).ok()?)
            .cloned()
    }

    fn above(&self, id: u64) -> Option<u64> {
        if let Some(made) = self.made(id) {
            return made.parent().map(number);
        }
        match (self.stock, id) {
            (_, 0) => None,
            (Stock::Many(_), _) => Some(0),
            (_, 100..) => Some(LONG),
            _ => SOME.iter().find(|(own, ..)| *own == id).map(|it| it.1),
        }
    }

    fn name(&self, id: u64) -> String {
        match (self.stock, id) {
            (_, 0) => "root".to_owned(),
            (Stock::Many(_), _) => format!("Context {id:04}"),
            (_, 100..) => format!("Invoice {}", id + 1900),
            _ => {
                let own = SOME.iter().find(|(own, ..)| *own == id);
                own.map_or(String::new(), |it| it.2.to_owned())
            }
        }
    }

    fn context(&self, id: u64) -> Option<Context> {
        if let Some(made) = self.made(id) {
            return Some(made);
        }
        let name = self.name(id);
        let contents = if name.ends_with('?') {
            Contents::Query(None)
        } else {
            Contents::Explicit
        };
        let parts = ContextParts {
            id: name_of(id)?,
            parent: self.above(id).and_then(name_of),
            name: Name::new(name.trim_end_matches('?')).ok()?,
            contents,
            created: "2026-12-19T16:03:28Z".parse().ok()?,
        };
        Context::new(parts).ok()
    }

    fn children(&self, parent: u64, after: usize) -> Option<Children> {
        let is_first = !self.has_failed.get();
        let (mut ids, size): (Vec<u64>, usize) = match (self.stock, parent) {
            (Stock::Silent, _) | (_, SLOW) => return None,
            (Stock::Broken, 0) | (Stock::Some, FAILS) if is_first => {
                self.has_failed.set(true);
                let trouble = ServiceError::Network("the service can't be reached".to_owned());
                return Some(Err(Error::Service(trouble)));
            }
            (Stock::Many(count), 0) => ((1..count).collect(), count as usize),
            (Stock::Many(_) | Stock::Empty, _) => (Vec::new(), PAGE),
            (_, LONG) => ((100..230).collect(), PAGE),
            _ => {
                let own = SOME.iter().filter(|(_, above, _)| *above == parent);
                (own.map(|(id, ..)| *id).collect(), PAGE)
            }
        };
        let made = self
            .made
            .borrow()
            .iter()
            .map(|it| (number(it.id()), it.parent()))
            .collect::<Vec<_>>();
        let made = made
            .into_iter()
            .filter(|(_, above)| above.map(number) == Some(parent));
        ids.extend(made.map(|(id, _)| id));
        let end = (after + size).min(ids.len());
        let here = ids.get(after..end).unwrap_or_default();
        let items: Vec<_> = here
            .iter()
            .filter_map(|id| self.context(*id))
            .map(Ok)
            .collect();
        let has_more = end < ids.len();
        Some(Ok(Page {
            items,
            size,
            more: has_more,
            next: has_more.then(|| end.to_string()),
            page: None,
            total: None,
        }))
    }
}

pub fn name_of(id: u64) -> Option<ContextId> {
    format!("00000000-0000-0000-0000-{id:012}").parse().ok()
}

fn number(id: ContextId) -> u64 {
    let id = id.to_string();
    let last = id.rsplit('-').next().unwrap_or_default();
    last.parse().unwrap_or(0)
}

/// The side pane's tree as controls.
#[derive(Clone, Copy)]
pub struct Contexts<'a, I, C> {
    state: &'a State,
    tree: &'a Tree,
    /// What a row is called on the screen, and which row a name is.
    name: fn(RowKey) -> I,
    key: fn(&I) -> Option<RowKey>,
    wrap: fn(Offer) -> C,
}

const SIDE: TreeId = TreeId::Side;

/// What a row is called on the screen, and which row a name is.
type Names<I> = (fn(RowKey) -> I, fn(&I) -> Option<RowKey>);

impl<'a, I, C> Contexts<'a, I, C> {
    pub fn new(state: &'a State, (name, key): Names<I>, wrap: fn(Offer) -> C) -> Option<Self> {
        let tree = state.tree(SIDE)?;
        Some(Self {
            state,
            tree,
            name,
            key,
            wrap,
        })
    }
}

/// One of the state's controls as the toolkit has it. What can't be used now says why.
fn control<C>(control: mikoshi_state::focus::Control, wrap: fn(Offer) -> C) -> Control<C> {
    let Role::Row {
        activate,
        moves,
        acts,
    } = control.role
    else {
        return Control::inert(control.label, native_toolkit::accesskit::Role::Unknown);
    };
    let refused = match &activate {
        Some(Err(refusal)) => Some(refusal.to_string()),
        _ => None,
    };
    let row = Role::Row {
        activate,
        moves,
        acts,
    };
    Control {
        refused,
        ..Control::new(control.label, row.map(wrap))
    }
}

impl<I, C> Many<I, C> for Contexts<'_, I, C> {
    fn count(&self) -> usize {
        self.tree.count()
    }

    fn id(&self, index: usize) -> I {
        let row = self.tree.row(index);
        (self.name)(row.map_or(self.tree.current(), |row| row.key))
    }

    fn index(&self, id: &I) -> Option<usize> {
        self.tree.index((self.key)(id)?)
    }

    fn control(&self, index: usize) -> Control<C> {
        let mut rows = self.state.row_controls(SIDE, index..index + 1);
        let Some((_, own)) = rows.pop() else {
            return Control::inert("", native_toolkit::accesskit::Role::Unknown);
        };
        Control {
            branch: Some(self.branch(index)),
            ..control(own, self.wrap)
        }
    }

    fn version(&self) -> u64 {
        let chosen = self.state.marked(SIDE);
        node_id(&(self.tree.version(), chosen)).0
    }

    fn stop(&self) -> Option<usize> {
        self.tree.index(self.tree.current())
    }
}

impl<I, C: Clone> Contexts<'_, I, C> {
    /// What a key means on the row with the focus, for a bench.
    pub fn press(&self, key: Key) -> Option<C> {
        let row = self.control(self.stop()?);
        let place = Place {
            role: row.role,
            leave: None,
            hears_shortcuts: false,
        };
        route(&key.into(), &place, &[])
    }
}

impl<I, C> Rows<I, C> for Contexts<'_, I, C> {
    fn words(&self, index: usize) -> Words<'_> {
        let quiet = |name: &'static str, tone| Words {
            name: name.into(),
            note: "",
            tone,
        };
        let Some(row) = self.tree.row(index) else {
            return quiet("", Tone::Note);
        };
        match row.shows {
            Shows::Context { name, contents, .. } => Words {
                name: name.into(),
                note: match contents {
                    Contents::Explicit => "explicit",
                    Contents::Query(_) => "query",
                    Contents::Unknown(word) => word.as_str(),
                },
                tone: Tone::Thing,
            },
            Shows::More(Rest::Reading(_)) => quiet("Reading more", Tone::Note),
            Shows::More(Rest::Failed(_, error)) => Words {
                name: Cow::Owned(format!("Try again: {error}")),
                note: "",
                tone: Tone::Trouble,
            },
            Shows::More(_) => quiet("More", Tone::More),
            Shows::Unreadable(unreadable) => Words {
                name: Cow::Owned(unreadable.to_string()),
                note: "",
                tone: Tone::Note,
            },
        }
    }

    fn branch(&self, index: usize) -> Branch {
        let row = self.tree.row(index);
        row.map_or_else(Branch::default, |row| {
            let chosen = self.state.marked(SIDE).map(RowKey::Context);
            Branch {
                level: row.level,
                position: row.position,
                siblings: row.siblings,
                is_open: match row.shows {
                    Shows::Context { is_open, .. } => is_open,
                    _ => None,
                },
                is_chosen: chosen == Some(row.key),
            }
        })
    }
}
