//! What Mikoshi makes of commands on the tree of contexts, and of reads of what is in one, asked of the stand-in in the suite, and of this
//! experiment's own Mikoshi among the live tests, so that neither can answer otherwise than the other.

use mikoshi_domain::chat::{Session, Sessions};
use mikoshi_domain::contexts::{Contexts, FILTER_FIELDS, Move, NewContext};
use mikoshi_domain::entry::Entry;
use mikoshi_domain::error::Error;
use mikoshi_domain::filter::Filter;
use mikoshi_domain::id::{ContextId, ItemId, SessionId};
use mikoshi_domain::items::Items;
use mikoshi_domain::search::Searches;
use native_core::error::Error as ServiceError;
use native_core::page::{At, Page, PageRequest};
use native_fixture::server::once;
use native_http::client::Client;

use super::{condition, name, search};

/// The status and the detail of a refusal.
fn refused<T: std::fmt::Debug>(answer: Result<T, Error>) -> (u16, Option<String>) {
    match answer {
        Err(Error::Service(ServiceError::Refused(problem))) => (problem.status, problem.detail),
        other => panic!("{other:?}"),
    }
}

/// Makes a small tree beneath `top`, an explicit context with nothing in it, and has every rule of the tree refuse
/// something. It leaves `top` empty.
pub async fn keeps_its_rules(contexts: &Contexts, top: ContextId) {
    let new = |parent, text: &str| NewContext {
        parent,
        name: name(text),
        filter: None,
    };
    let to = |parent, text: Option<&str>| Move {
        parent,
        name: text.map(name),
    };
    let sized = |at| PageRequest {
        at,
        size: std::num::NonZeroU16::new(2),
    };
    let b = contexts.create(&new(top, "b"), &once()).await.unwrap();
    let c = contexts.create(&new(top, "c"), &once()).await.unwrap();
    let below = contexts.create(&new(b.id(), "c"), &once()).await.unwrap();
    let audio = condition(FILTER_FIELDS, "route[eq]", "audio");
    let query = NewContext {
        filter: Some(Filter::new(vec![audio]).unwrap()),
        ..new(top, "a")
    };
    let query = contexts.create(&query, &once()).await.unwrap();

    // Children come by name, and go on by a cursor.
    let first = contexts.children(top, &sized(At::First)).await.unwrap();
    let ids = |items: &[Result<_, _>]| items.iter().cloned().map(Result::unwrap).collect();
    let here: Vec<_> = ids(&first.items);
    assert_eq!(here, [query.clone(), b.clone()]);
    assert_eq!((first.more, first.total), (true, Some(3)));
    let rest = At::After(first.next.unwrap());
    let rest = contexts.children(top, &sized(rest)).await.unwrap();
    let here: Vec<_> = ids(&rest.items);
    assert_eq!(here.iter().collect::<Vec<_>>(), [&c]);
    assert_eq!((rest.more, rest.next, rest.total), (false, None, Some(3)));
    let path = contexts.path(below.id()).await.unwrap();
    assert!(path.passes(top) && path.passes(b.id()));
    assert_eq!(path.contexts().last(), Some(&below));

    let conflict = |detail: &str| (409, Some(detail.to_owned()));
    let taken = conflict("a sibling context already has that name");
    let leaf = conflict("a query context is a leaf; no context is placed under one");
    let cycle = conflict("a context is not moved into its own subtree");
    let fixed = conflict("the root context is fixed; it is not renamed, moved, or deleted");
    let no_parent = (404, Some("the parent context does not exist".to_owned()));
    let nobody: ContextId = "01a28f0b-ffff-7000-8000-000000000000".parse().unwrap();

    let make = |parent, text| {
        let new = new(parent, text);
        async move { refused(contexts.create(&new, &once()).await) }
    };
    assert_eq!(make(top, "b").await, taken);
    assert_eq!(make(query.id(), "d").await, leaf);
    assert_eq!(make(nobody, "d").await, no_parent);

    let rename = |id, text| async move {
        let name = name(text);
        contexts.rename(id, &name, &once()).await
    };
    assert_eq!(refused(rename(c.id(), "b").await), taken);
    assert_eq!(refused(rename(ContextId::ROOT, "b").await), fixed);
    assert_eq!(refused(rename(nobody, "b").await), (404, None));
    assert_eq!(rename(b.id(), "b").await, Ok(b.clone()), "its own name");

    let relocate = |id, to: Move| async move { contexts.relocate(id, &to, &once()).await };
    assert_eq!(refused(relocate(c.id(), to(b.id(), None)).await), taken);
    assert_eq!(refused(relocate(c.id(), to(query.id(), None)).await), leaf);
    assert_eq!(refused(relocate(b.id(), to(below.id(), None)).await), cycle);
    assert_eq!(refused(relocate(b.id(), to(b.id(), None)).await), cycle);
    assert_eq!(refused(relocate(c.id(), to(nobody, None)).await), no_parent);
    let root = relocate(ContextId::ROOT, to(top, None)).await;
    assert_eq!(refused(root), fixed);
    let moved = relocate(c.id(), to(b.id(), Some("d"))).await.unwrap();
    assert_eq!((moved.parent(), moved.name()), (Some(b.id()), &name("d")));

    let delete = |id, count| async move { contexts.delete(id, count, &once()).await };
    let two = Err(Error::Unconfirmed { descendants: 2 });
    assert_eq!(delete(b.id(), 0).await, two);
    assert_eq!(delete(b.id(), 3).await, two);
    assert_eq!(refused(delete(ContextId::ROOT, 0).await), fixed);
    assert_eq!(delete(b.id(), 2).await, Ok(()));
    assert_eq!(refused(delete(b.id(), 0).await), (404, None));
    assert_eq!(refused(contexts.find(below.id()).await), (404, None));
    assert_eq!(refused(contexts.path(below.id()).await), (404, None));
    assert_eq!(delete(query.id(), 0).await, Ok(()));
}

const NOBODY: &str = "01a28f0b-ffff-7000-8000-000000000000";

fn two(at: At) -> PageRequest {
    let size = std::num::NonZeroU16::new(2);
    PageRequest { at, size }
}

/// Reads what is in contexts, and has every rule of those reads refuse something. `top` is an explicit context with
/// nothing in it, `covering` covers three items or more, and `item` is one nobody placed, which this deletes. It leaves
/// sessions in `top`.
pub async fn lists_keep_their_rules(
    client: &Client,
    top: ContextId,
    covering: ContextId,
    item: ItemId,
) {
    let contexts = Contexts::new(client.clone());
    let nobody: ContextId = NOBODY.parse().unwrap();
    let new = |text, filter| NewContext {
        parent: top,
        name: name(text),
        filter,
    };
    let below = contexts.create(&new("b", None), &once()).await.unwrap();

    sessions_keep_their_rules(client, top, below.id()).await;
    let sessions = Sessions::new(client.clone());
    let kept = sessions.create(below.id(), &once()).await.unwrap().id;
    contexts.delete(below.id(), 0, &once()).await.unwrap();
    let no_session = (404, Some("the session does not exist".to_owned()));
    let gone = sessions.find(below.id(), kept).await;
    assert_eq!(refused(gone), no_session, "it goes with its context");

    items_keep_their_rules(client, top, covering, item).await;
    let items = Items::new(client.clone());
    let pdfs = condition(FILTER_FIELDS, "kind[eq]", "pdf");
    let pdfs = Some(Filter::new(vec![pdfs]).unwrap());
    let query = contexts.create(&new("q", pdfs), &once()).await.unwrap();
    // It selects from every item there is, and what is above it covers what it does.
    let selected = items.covered(query.id(), &two(At::First)).await.unwrap();
    assert_eq!(selected.items.len(), 2);
    assert_eq!(items.covered(top, &two(At::First)).await, Ok(selected));
    let placed = items.place(item, query.id(), &once()).await;
    let chosen = "a query context's contents are what its filter selects; no item is placed in one";
    assert_eq!(refused(placed), (409, Some(chosen.to_owned())));

    let no_context = (404, Some("the context does not exist".to_owned()));
    let searches = Searches::new(client.clone());
    let ask = async |context, conditions: &[_]| {
        let mut asked = search("ghost", conditions);
        asked.context = context;
        searches.run(&asked).await
    };
    assert_eq!(refused(ask(nobody, &[]).await), no_context);
    assert!(!ask(covering, &[]).await.unwrap().hits.is_empty());
    let none = ask(covering, &[("kind[eq]", "no such kind")]).await;
    assert!(none.unwrap().hits.is_empty());

    for text in ["b", "C"] {
        contexts.create(&new(text, None), &once()).await.unwrap();
    }
    let children = contexts.children(top, &two(At::First)).await.unwrap();
    let names = children.items.iter().map(|it| it.as_ref().unwrap().name());
    assert_eq!(names.collect::<Vec<_>>(), [&name("C"), &name("b")]);
    // It is refused by the lists that aren't of children.
    let foreign = children.next.unwrap();
    for (list, missing) in [
        ("children", None),
        ("items", no_context.1.as_deref()),
        ("sessions", no_context.1.as_deref()),
    ] {
        pages_keep_their_rules(client, (top, list), missing, &foreign).await;
    }
}

async fn sessions_keep_their_rules(client: &Client, top: ContextId, other: ContextId) {
    let sessions = Sessions::new(client.clone());
    let nobody: ContextId = NOBODY.parse().unwrap();
    let no_context = (404, Some("the context does not exist".to_owned()));
    let no_session = (404, Some("the session does not exist".to_owned()));
    assert_eq!(
        refused(sessions.page(nobody, &two(At::First)).await),
        no_context
    );
    assert_eq!(refused(sessions.create(nobody, &once()).await), no_context);

    let mut made: Vec<SessionId> = Vec::new();
    for _ in 0..3 {
        made.push(sessions.create(top, &once()).await.unwrap().id);
    }
    made.sort_unstable_by(|a, b| b.cmp(a));
    let ids = |page: &Page<Entry<Session, SessionId>>| -> Vec<SessionId> {
        let read = page.items.iter();
        read.map(|it| it.as_ref().unwrap().id).collect()
    };
    let first = sessions.page(top, &two(At::First)).await.unwrap();
    assert_eq!(ids(&first), made[..2], "the newest first");
    assert_eq!((first.more, first.total), (true, Some(3)));
    // One made meanwhile comes before them all, and moves nothing of what is left.
    sessions.create(top, &once()).await.unwrap();
    let rest = two(At::After(first.next.unwrap()));
    let rest = sessions.page(top, &rest).await.unwrap();
    assert_eq!(ids(&rest), made[2..]);
    assert_eq!((rest.more, rest.next, rest.total), (false, None, Some(4)));

    let elsewhere = sessions.page(other, &two(At::First)).await.unwrap();
    assert_eq!((ids(&elsewhere), elsewhere.total), (Vec::new(), Some(0)));
    let found = sessions.find(top, made[0]).await.unwrap();
    assert_eq!((found.session.id, found.session.context), (made[0], top));
    for context in [other, nobody] {
        assert_eq!(
            refused(sessions.find(context, made[0]).await),
            no_session,
            "{context}"
        );
    }
}

async fn items_keep_their_rules(
    client: &Client,
    top: ContextId,
    covering: ContextId,
    item: ItemId,
) {
    let items = Items::new(client.clone());
    let nobody: ContextId = NOBODY.parse().unwrap();
    let no_context = (404, Some("the context does not exist".to_owned()));
    assert_eq!(
        refused(items.covered(nobody, &two(At::First)).await),
        no_context
    );

    let first = items.covered(covering, &two(At::First)).await.unwrap();
    let after = two(At::After(first.next.clone().unwrap()));
    let second = items.covered(covering, &after).await.unwrap();
    let number = two(At::Number(std::num::NonZeroU64::new(2).unwrap()));
    let numbered = items.covered(covering, &number).await.unwrap();
    assert_eq!(second.items, numbered.items);
    assert_eq!((first.items.len(), first.more), (2, true));
    let read = first.items.iter().chain(&second.items);
    let read: Vec<ItemId> = read.map(|it| it.as_ref().unwrap().id).collect();
    assert!(
        read.len() > 2 && read.is_sorted_by(|a, b| a < b),
        "{read:?}"
    );

    assert_eq!(
        refused(items.place(item, nobody, &once()).await),
        no_context
    );
    items.place(item, top, &once()).await.unwrap();
    let covered = items.covered(top, &two(At::First)).await.unwrap();
    assert_eq!(covered.items[0].as_ref().unwrap().id, item);
    assert_eq!((covered.more, covered.total), (false, Some(1)));
    items.delete(item, &once()).await.unwrap();
    assert_eq!(refused(items.delete(item, &once()).await), (404, None));
    assert_eq!(refused(items.find(item).await), (404, None));
    let covered = items.covered(top, &two(At::First)).await.unwrap();
    assert_eq!((covered.items, covered.total), (Vec::new(), Some(0)));
}

/// What a page of the list `list` of `top` is refused for. `missing` is the detail of the refusal of a context that
/// isn't there, and `foreign` a cursor of its children.
async fn pages_keep_their_rules(
    client: &Client,
    (top, list): (ContextId, &str),
    missing: Option<&str>,
    foreign: &str,
) {
    let ask = |context: ContextId, params: &'static [(&'static str, &'static str)]| async move {
        let context = context.to_string();
        let path = ["contexts", &context, list];
        let read = client.get::<serde_json::Value>(&path, params).await;
        refused(read.map_err(Error::from))
    };
    let whole = "must be an integer of at least 1";
    for (params, detail) in [
        (&[("size", "0")][..], format!("query size=\"0\": {whole}")),
        (&[("page", "0")], format!("query page=\"0\": {whole}")),
        (
            &[("size", "101")],
            "query size=\"101\": must be at most 100".to_owned(),
        ),
        (
            &[("cursor", "5"), ("page", "1")],
            "query cursor=\"5\": cannot be combined with page".to_owned(),
        ),
        (&[("cursor", "5")], "query: cursor is malformed".to_owned()),
    ] {
        assert_eq!(ask(top, params).await, (400, Some(detail)), "{list}");
    }
    let nobody = NOBODY.parse().unwrap();
    let missing = (404, missing.map(str::to_owned));
    assert_eq!(ask(nobody, &[("cursor", "5")]).await, missing, "{list}");
    assert_eq!(ask(nobody, &[("size", "0")]).await.0, 400, "{list}");

    let context = top.to_string();
    let path = ["contexts", &context, list];
    let cursor = [("cursor", foreign)];
    let read = client.get::<serde_json::Value>(&path, &cursor).await;
    let read = read.map_err(Error::from);
    if list == "children" {
        assert!(read.is_ok(), "{read:?}");
    } else {
        let other = "query: cursor was issued for another base, ordering, or filters";
        assert_eq!(refused(read), (400, Some(other.to_owned())), "{list}");
    }
    let past = client.get::<serde_json::Value>(&path, &[("page", "99")]);
    let past = past.await.unwrap();
    assert_eq!(past["items"], serde_json::json!([]), "{list}");
    assert_eq!(past["more"], false, "{list}");
}
