//! Tool rules.

use crate::support::{ROOT, SHARE, Service, TOUR, problem};
use mikoshi_domain::id::ContextId;
use mikoshi_domain::operation::Operation;
use mikoshi_domain::rules::{Effect, NewRule, Rules, TARGET};
use mikoshi_fixture::chat::{TOOLS, numbered, rule, rules};
use native_fixture::server::once;

#[test]
fn rules_are_read_with_the_ones_they_inherit() {
    let keyed = rule(&numbered(1), SHARE, "start_subagent", "allow").replace(
        r#""effect""#,
        &format!(r#""argument":"target","values":["{TOUR}","elsewhere"],"effect""#),
    );
    let own = [keyed, r#"{"id":"x"}"#.to_owned()];
    let inherited = [rule(&numbered(2), ROOT, "extract", "haunt")];
    let service = Service::answering([(200, rules(&own, &inherited)), (200, TOOLS.to_owned())]);
    let client = Rules::new(service.client());
    let read = service.wait(client.of(SHARE.parse().unwrap())).unwrap();
    let keyed = read.own[0].as_ref().unwrap();
    let tour: ContextId = TOUR.parse().unwrap();
    assert_eq!(keyed.targets().collect::<Vec<_>>(), [tour]);
    assert!(read.own[1].is_err());
    let inherited = read.inherited[0].as_ref().unwrap();
    assert_eq!(inherited.context, ContextId::ROOT);
    assert_eq!(inherited.effect.as_str(), "haunt");
    assert!(inherited.values.is_empty());
    let tools = service.wait(client.tools()).unwrap();
    let last = tools.last().unwrap().as_ref().unwrap();
    assert_eq!(last.key.as_deref(), Some(TARGET));
    assert_eq!(last.default, Effect::Ask);
}

#[test]
fn a_rule_is_added_in_the_services_words_and_removed_once() {
    let service = Service::answering([
        (201, rule(&numbered(1), SHARE, "extract", "deny")),
        (201, rule(&numbered(1), SHARE, "start_subagent", "allow")),
        (204, String::new()),
        problem(404, "the rule does not exist", ""),
    ]);
    let client = Rules::new(service.client());
    let share = SHARE.parse().unwrap();
    let add = |tool: &str, only, effect| {
        let tool = tool.to_owned();
        let rule = NewRule { tool, only, effect };
        service.wait(client.add(share, &rule, &once())).unwrap()
    };
    let added = add("extract", None, Effect::Deny);
    let only = (TARGET.to_owned(), vec![TOUR.to_owned()]);
    add("start_subagent", Some(only), Effect::Allow);
    service
        .wait(client.remove(share, added.id, &once()))
        .unwrap();
    let again = service
        .wait(client.remove(share, added.id, &once()))
        .unwrap_err();
    assert!(Operation::RemoveRule.was_done(&again));
    let bodies: Vec<String> = service.arrived().into_iter().map(|it| it.body).collect();
    assert_eq!(bodies[0], r#"{"tool":"extract","effect":"deny"}"#);
    assert_eq!(
        bodies[1],
        format!(
            r#"{{"tool":"start_subagent","argument":"target","values":["{TOUR}"],"effect":"allow"}}"#
        )
    );
}
