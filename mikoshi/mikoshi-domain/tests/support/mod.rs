//! What the domain's tests build from its types. The service and its answers are `mikoshi-fixture`'s.

#![allow(
    dead_code,
    unused_imports,
    reason = "each test file compiles this module and uses its own part of it"
)]

pub mod chat;
pub mod live;
pub mod uploads;

use mikoshi_domain::contexts::Name;
use mikoshi_domain::filter::{Condition, Field, FieldKind, Op};
use mikoshi_domain::id::{ContextId, ItemId};
use mikoshi_domain::search::{Answer, Conditions, Query, SEARCH_FIELDS, Search, Searches};
pub use mikoshi_fixture::answers::*;
pub use mikoshi_fixture::server::{Received, Service, read, respond, runtime, wait_for_close};

pub fn context_id(text: &str) -> ContextId {
    text.parse().unwrap()
}

pub fn pdf() -> ItemId {
    PDF.parse().unwrap()
}

/// `conditions` and one more, on a field the service has never heard of.
pub fn misplaced(conditions: Conditions) -> Conditions {
    const ELSEWHERE: Field = Field {
        name: "elsewhere",
        kind: FieldKind::Number,
        ops: &[Op::Eq],
    };
    let mut all = conditions.as_slice().to_vec();
    all.push(Condition::parse(&ELSEWHERE, Op::Eq, "1").unwrap());
    Conditions::new(all).unwrap()
}

pub fn name(text: &str) -> Name {
    Name::new(text).unwrap()
}

pub fn condition(fields: &[Field], param: &str, text: &str) -> Condition {
    Condition::from_param(fields, param, text).unwrap()
}

pub fn conditions(params: &[(&str, &str)]) -> Vec<Condition> {
    params
        .iter()
        .map(|(name, text)| condition(SEARCH_FIELDS, name, text))
        .collect()
}

pub fn search(text: &str, params: &[(&str, &str)]) -> Search {
    Search {
        context: ContextId::ROOT,
        query: Query::new(text).unwrap(),
        conditions: Conditions::new(conditions(params)).unwrap(),
        size: None,
    }
}

pub fn found(text: &str) -> Answer {
    let body = answer(
        &[hit(text, &[occurrence(PDF, "output")])],
        r#"{"ran":true}"#,
    );
    let service = Service::answering([(200, body)]);
    service
        .wait(Searches::new(service.client()).run(&search("a", &[])))
        .unwrap()
}

pub fn snippet(text: &str, query: &str) -> String {
    found(text)
        .matches(&Query::new(query).unwrap(), &[])
        .found
        .remove(0)
        .snippet
}

pub fn field(name: &str) -> &'static Field {
    SEARCH_FIELDS
        .iter()
        .find(|field| field.name == name)
        .unwrap()
}
