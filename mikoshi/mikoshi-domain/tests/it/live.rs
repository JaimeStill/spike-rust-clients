//! Every operation against this experiment's own Mikoshi, and no other:
//!
//! ```sh
//! mise run live
//! ```
//!
//! The commands act only on what the test makes, which it removes again. It needs the demo tree.

use crate::support;
use native_fixture::server::once;

use std::num::{NonZeroU16, NonZeroU64};
use std::time::Duration;

use crate::support::live::{Cleanup, RECORD, client, create_record};
use crate::support::tree::{keeps_its_rules, lists_keep_their_rules};
use crate::support::{condition, name, runtime, search};
use mikoshi_domain::chat::{Lasts, SessionName, Sessions, Sought};
use mikoshi_domain::contexts::{Contents, Contexts, FILTER_FIELDS, Move, NewContext};
use mikoshi_domain::error::{Error, Lack};
use mikoshi_domain::filter::{FieldKind, Filter};
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::items::{IngestState, Item, ItemType, Items};
use mikoshi_domain::operation::Operation;
use mikoshi_domain::search::{SEARCH_FIELDS, Searches};
use native_core::page::{At, PageRequest};
use native_core::request::Access;

fn sized(at: At, size: u16) -> PageRequest {
    let size = NonZeroU16::new(size);
    PageRequest { at, size }
}

#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn every_query_reads_the_demo_tree() {
    let client = client(Access::ReadOnly);
    let contexts = Contexts::new(client.clone());
    let items = Items::new(client.clone());
    let searches = Searches::new(client);
    runtime().block_on(async {
        let root = contexts.find(ContextId::ROOT).await.unwrap();
        assert_eq!(
            (root.parent(), root.contents()),
            (None, &Contents::Explicit)
        );

        let mut waiting = vec![ContextId::ROOT];
        let (mut seen, mut filtered) = (0, 0);
        while let Some(parent) = waiting.pop() {
            let mut next = Some(sized(At::First, 2));
            while let Some(request) = next {
                let page = contexts.children(parent, &request).await.unwrap();
                next = request.following(&page).unwrap();
                for child in page.items.into_iter().map(Result::unwrap) {
                    assert_eq!(child.parent(), Some(parent));
                    let path = contexts.path(child.id()).await.unwrap();
                    assert!(path.passes(parent));
                    filtered += usize::from(matches!(child.contents(), Contents::Query(Some(_))));
                    assert!(!matches!(
                        child.contents(),
                        Contents::Query(None) | Contents::Unknown(_)
                    ));
                    seen += 1;
                    waiting.push(child.id());
                }
            }
        }
        println!("{seen} contexts, {filtered} of them with a filter");
        assert!(seen > 0 && filtered > 0);

        let first = items.all(&sized(At::First, 1)).await.unwrap();
        let after = At::After(first.next.clone().unwrap());
        let second = items.all(&sized(after, 1)).await.unwrap();
        let number = At::Number(NonZeroU64::new(2).unwrap());
        let by_number = items.all(&sized(number, 1)).await.unwrap();
        assert_eq!(second.items, by_number.items);

        let covered = items
            .covered(ContextId::ROOT, &sized(At::First, 100))
            .await
            .unwrap();
        println!("{} of {:?} items", covered.items.len(), covered.total);
        let covered_items: Vec<Item> = covered
            .items
            .into_iter()
            .map(Result::unwrap)
            .filter(|item| item.name != RECORD)
            .collect();
        for item in &covered_items {
            assert!(!matches!(item.item_type, ItemType::Unknown(_)));
            assert!(!matches!(item.ingest, IngestState::Unknown(_)));
        }
        let some = &covered_items[0];
        let same = items
            .of_content(some.sha256, &PageRequest::default())
            .await
            .unwrap();
        assert!(same.items.contains(&Ok(some.clone())));
        assert!(items.is_placed(some.id, some.placements[0]).await.unwrap());
        assert!(!items.is_placed(some.id, ContextId::ROOT).await.unwrap());
        let ids: Vec<ItemId> = covered_items.iter().map(|item| item.id).collect();
        for ((id, found), listed) in items.find_each(&ids).await.iter().zip(&covered_items) {
            assert_eq!((id, &found.as_ref().unwrap().item), (&listed.id, listed));
        }

        let answer = searches.run(&search("harbor", &[])).await.unwrap();
        println!("{} hits, {:?}", answer.hits.len(), answer.semantic);
        let names = items.names(&answer.items(), Duration::from_secs(20)).await;
        let query = search("harbor", &[]).query;
        let matches = answer.matches(&query, &names).found;
        assert!(!matches.is_empty() && matches.iter().all(|found| found.name.is_some()));
    });
}

#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn the_service_takes_every_field_and_operator() {
    let searches = Searches::new(client(Access::ReadOnly));
    let runtime = runtime();
    for field in SEARCH_FIELDS {
        for op in field.ops {
            let text = match field.kind {
                FieldKind::Text => "document",
                FieldKind::Word(words) => words[0],
                FieldKind::Number => "12.5",
                FieldKind::Time => "2026-01-31T09:30:00.5Z",
            };
            let param = format!("{}[{}]", field.name, op.as_str());
            let mut search = search("harbor", &[(&param, text)]);
            search.size = NonZeroU16::new(1);
            let answer = runtime.block_on(searches.run(&search));
            assert!(answer.is_ok(), "{param}: {answer:?}");
        }
    }
}

#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn every_command_works_on_what_the_test_makes() {
    let client = client(Access::ReadWrite);
    let contexts = Contexts::new(client.clone());
    let items = Items::new(client.clone());
    let searches = Searches::new(client.clone());
    let runtime = runtime();
    let mut cleanup = Cleanup::new(client);
    let own = format!("mikoshi-domain test {}", std::process::id());
    let make = |parent, text: &str, filter| NewContext {
        parent,
        name: name(text),
        filter,
    };
    runtime.block_on(async {
        let top = contexts
            .create(&make(ContextId::ROOT, &own, None), &once())
            .await
            .unwrap();
        cleanup.context(top.id());
        let a = contexts
            .create(&make(top.id(), "a", None), &once())
            .await
            .unwrap();
        let b = contexts
            .create(&make(top.id(), "b/é", None), &once())
            .await
            .unwrap();

        let filter = |params: &[(&str, &str)]| {
            let conditions = params
                .iter()
                .map(|(p, text)| condition(FILTER_FIELDS, p, text));
            Some(Filter::new(conditions.collect()).unwrap())
        };
        let every: Vec<(String, &str)> = FILTER_FIELDS
            .iter()
            .flat_map(|field| field.ops.iter().map(move |op| (field.name, op.as_str())))
            .map(|(field, op)| (format!("{field}[{op}]"), "12.5"))
            .collect();
        let every: Vec<(&str, &str)> = every.iter().map(|(p, text)| (&**p, *text)).collect();
        let query = make(a.id(), "q", filter(&every));
        let query = contexts.create(&query, &once()).await.unwrap();
        assert_eq!(query.contents(), &Contents::Query(filter(&every)));

        let taken = contexts
            .create(&make(top.id(), "a", None), &once())
            .await
            .unwrap_err();
        assert!(
            taken.to_string().contains("already has that name"),
            "{taken}"
        );
        let leaf = contexts
            .create(&make(query.id(), "c", None), &once())
            .await
            .unwrap_err();
        assert!(leaf.to_string().contains("leaf"), "{leaf}");

        let misplaced = [
            condition(FILTER_FIELDS, "route[eq]", "audio"),
            condition(SEARCH_FIELDS, "type[eq]", "file"),
        ];
        let misplaced = Some(Filter::new(misplaced.to_vec()).unwrap());
        match contexts
            .create(&make(top.id(), "d", misplaced), &once())
            .await
        {
            Err(Error::Conditions { refused, .. }) => assert_eq!(refused, [1]),
            other => panic!("{other:?}"),
        }
        let mut misplaced = search("a", &[("type[eq]", "file"), ("route[eq]", "audio")]);
        misplaced.conditions = support::misplaced(misplaced.conditions);
        match searches.run(&misplaced).await {
            Err(Error::Conditions { refused, .. }) => assert_eq!(refused, [2]),
            other => panic!("{other:?}"),
        }

        contexts.rename(b.id(), &name("b"), &once()).await.unwrap();
        let renamed = contexts.rename(b.id(), &name("b"), &once()).await.unwrap();
        assert_eq!(renamed.name(), &name("b"));
        let to = Move {
            parent: b.id(),
            name: Some(name("a2")),
        };
        contexts.relocate(a.id(), &to, &once()).await.unwrap();
        let moved = contexts.relocate(a.id(), &to, &once()).await.unwrap();
        assert_eq!((moved.parent(), moved.name()), (Some(b.id()), &name("a2")));
        let back = Move {
            parent: a.id(),
            name: None,
        };
        let cycle = contexts.relocate(b.id(), &back, &once()).await.unwrap_err();
        assert!(cycle.to_string().contains("own subtree"), "{cycle}");

        let item = create_record(&own);
        cleanup.item(item);
        items.place(item, a.id(), &once()).await.unwrap();
        items.place(item, a.id(), &once()).await.unwrap();
        assert!(items.is_placed(item, a.id()).await.unwrap());
        let found = items.find(item).await.unwrap().item;
        assert_eq!(
            (found.item_type, found.placements),
            (ItemType::Record, vec![a.id()])
        );
        let refused = items.place(item, query.id(), &once()).await.unwrap_err();
        assert!(refused.to_string().contains("query context"), "{refused}");
        items.withdraw(item, a.id(), &once()).await.unwrap();
        items.withdraw(item, a.id(), &once()).await.unwrap();
        assert!(!items.is_placed(item, a.id()).await.unwrap());
        let retried = items.retry(item, &once()).await.unwrap_err();
        println!("a retry at once: {retried:?}");

        assert_eq!(
            contexts.delete(top.id(), 0, &once()).await,
            Err(Error::Unconfirmed { descendants: 3 })
        );
        contexts.delete(top.id(), 3, &once()).await.unwrap();
        let again = contexts.delete(top.id(), 3, &once()).await.unwrap_err();
        assert!(Operation::DeleteContext.was_done(&again), "{again}");
        assert!(contexts.find(query.id()).await.unwrap_err().is_gone());
        items.delete(item, &once()).await.unwrap();
        let again = items.delete(item, &once()).await.unwrap_err();
        assert!(Operation::DeleteItem.was_done(&again), "{again}");
    });
}

#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn the_service_keeps_the_rules_of_the_tree() {
    let client = client(Access::ReadWrite);
    let contexts = Contexts::new(client.clone());
    let mut cleanup = Cleanup::new(client);
    let top = NewContext {
        parent: ContextId::ROOT,
        name: name(&format!("mikoshi-domain rules {}", std::process::id())),
        filter: None,
    };
    runtime().block_on(async {
        let top = contexts.create(&top, &once()).await.unwrap().id();
        cleanup.context(top);
        keeps_its_rules(&contexts, top).await;
    });
}

#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn the_service_keeps_the_rules_of_its_lists() {
    let client = client(Access::ReadWrite);
    let contexts = Contexts::new(client.clone());
    let mut cleanup = Cleanup::new(client.clone());
    let own = format!("mikoshi-domain lists {}", std::process::id());
    let top = NewContext {
        parent: ContextId::ROOT,
        name: name(&own),
        filter: None,
    };
    runtime().block_on(async {
        let top = contexts.create(&top, &once()).await.unwrap().id();
        cleanup.context(top);
        let item = create_record(&own);
        cleanup.item(item);
        lists_keep_their_rules(&client, top, ContextId::ROOT, item).await;
    });
}

/// What is read of a session is gone then, and not merely refused.
#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn a_session_that_went_with_its_context_is_gone() {
    let client = client(Access::ReadWrite);
    let mut cleanup = Cleanup::new(client.clone());
    let contexts = Contexts::new(client.clone());
    let sessions = Sessions::new(client);
    runtime().block_on(async {
        let new = |called: &str| NewContext {
            parent: ContextId::ROOT,
            name: name(&format!("mikoshi-domain {called} {}", std::process::id())),
            filter: None,
        };
        let first = contexts.create(&new("a session goes"), &once()).await;
        let first = first.unwrap().id();
        cleanup.context(first);
        let other = contexts
            .create(&new("a session is not here"), &once())
            .await;
        let other = other.unwrap().id();
        cleanup.context(other);
        let session = sessions.create(first, &once()).await.unwrap().id;
        assert!(sessions.find(first, session).await.is_ok());
        // To a context that is there, it is the session that doesn't exist, as one that was deleted.
        let error = sessions.find(other, session).await.unwrap_err();
        assert!(error.is_gone(), "{error:?}");
        assert_eq!(error.to_string(), "Not Found: the session does not exist.");
        contexts.delete(first, 0, &once()).await.unwrap();
        let error = sessions.find(first, session).await.unwrap_err();
        assert!(error.is_gone(), "{error:?}");
    });
}

#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn chats_are_found_by_a_word_or_the_service_is_known_to_be_older() {
    let sessions = Sessions::new(client(Access::ReadOnly));
    let sought = Sought::new("a", None).unwrap();
    let first = PageRequest::default();
    let read = sessions.all(&sought, &first);
    // An older one is known by the shape of its refusal alone, by which all chats show and a person is told why.
    match runtime().block_on(read) {
        Ok(found) => println!("it finds: {:?} chats", found.total),
        Err(Error::Lacks(Lack::FindConversations)) => println!("it is older, and finds none"),
        Err(other) => panic!("{other:?}"),
    }
}

/// It says nothing of what was found, which may be a person's own.
#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn what_was_said_is_found_or_the_service_is_known_to_be_older() {
    let sessions = Sessions::new(client(Access::ReadOnly));
    let sought = Sought::new("the", None).unwrap();
    let first = PageRequest::default();
    match runtime().block_on(sessions.said(&sought, &first)) {
        Ok(found) => {
            let unread = found.items.iter().filter(|it| it.is_err()).count();
            let marked = found.items.iter().flatten();
            let marked = marked.filter(|it| !sought.places_in(&it.passage).is_empty());
            let marked = marked.count();
            println!(
                "it finds {} turns, {marked} with their words",
                found.items.len()
            );
            assert_eq!(unread, 0);
        }
        Err(Error::Lacks(Lack::FindSaid)) => println!("it is older, and finds none"),
        Err(other) => panic!("{other:?}"),
    }
}

#[test]
#[ignore = "mise run live runs it, on this experiment's own Mikoshi"]
fn a_session_is_listed_among_all_renamed_and_deleted() {
    let client = client(Access::ReadWrite);
    let mut cleanup = Cleanup::new(client.clone());
    let contexts = Contexts::new(client.clone());
    let sessions = Sessions::new(client);
    runtime().block_on(async {
        let called = format!("mikoshi-domain all sessions {}", std::process::id());
        let new = NewContext {
            parent: ContextId::ROOT,
            name: name(&called),
            filter: None,
        };
        let context = contexts.create(&new, &once()).await.unwrap().id();
        cleanup.context(context);
        let made = sessions.create(context, &once()).await.unwrap();
        assert_eq!((&made.name, made.lasts), (&None, Lasts::UntilDeleted));
        let title = SessionName::new(" Of  ghosts ").unwrap();
        let renamed = sessions.rename(context, made.id, &title, &once()).await;
        assert_eq!(renamed.unwrap().name.as_deref(), Some("Of ghosts"));
        // It is the latest, but for what others do here meanwhile.
        let all = sessions
            .all(&Sought::default(), &sized(At::First, 100))
            .await
            .unwrap();
        let mut all = all.items.into_iter().map(Result::unwrap);
        let found = all.find(|it| it.session.id == made.id).unwrap();
        assert_eq!(found.session.name.as_deref(), Some("Of ghosts"));
        let path: Vec<_> = found.path.iter().map(|it| it.name.as_str()).collect();
        assert_eq!((path, found.needs_decision), (vec!["root", &called], false));
        let deleted = sessions.delete(context, made.id, &once()).await;
        assert_eq!(deleted, Ok(()));
        let again = sessions.delete(context, made.id, &once()).await;
        let again = again.unwrap_err();
        assert!(Operation::DeleteSession.was_done(&again), "{again}");
    });
}
