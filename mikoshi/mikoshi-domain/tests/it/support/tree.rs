//! What Mikoshi makes of commands on the tree of contexts, asked of the stand-in in the suite, and of this
//! experiment's own Mikoshi among the live tests, so that neither can answer otherwise than the other.

use mikoshi_domain::contexts::{Contexts, FILTER_FIELDS, Move, NewContext};
use mikoshi_domain::error::Error;
use mikoshi_domain::filter::Filter;
use mikoshi_domain::id::ContextId;
use native_core::error::Error as ServiceError;
use native_core::page::{At, PageRequest};
use native_fixture::server::once;

use super::{condition, name};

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
