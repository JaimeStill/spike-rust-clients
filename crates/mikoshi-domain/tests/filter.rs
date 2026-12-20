//! Conditions: what each field takes, as typed values, as text, and as parameters.

#[cfg(test)]
mod support;

use std::time::{Duration, SystemTime};

use mikoshi_domain::contexts::FILTER_FIELDS;
use mikoshi_domain::error::Error;
use mikoshi_domain::filter::{Arity, Condition, FieldKind, Filter, Op, Value};
use mikoshi_domain::search::SEARCH_FIELDS;
use mikoshi_domain::time::Timestamp;
use support::field;

#[test]
fn every_operator_every_field_takes_survives_the_trip_through_a_parameter() {
    let mut tried = 0;
    for fields in [FILTER_FIELDS, SEARCH_FIELDS] {
        for field in fields {
            for &op in field.ops {
                let text = match field.kind {
                    FieldKind::Text => "a b&c=é%",
                    FieldKind::Word(words) => words[0],
                    FieldKind::Number => "12.5",
                    FieldKind::Time => "2026-01-31T09:30:00.5Z",
                };
                let text = if op.arity() == Arity::None { "" } else { text };
                let condition = Condition::parse(field, op, text).unwrap();
                let (name, sent) = condition.to_param();
                assert_eq!(
                    (&*name, &*sent),
                    (&*format!("{}[{}]", field.name, op.as_str()), text)
                );
                assert_eq!(Condition::from_param(fields, &name, &sent), Ok(condition));
                tried += 1;
            }
        }
    }
    assert_eq!(tried, 29 + 29);
}

#[test]
fn text_is_read_as_its_field_means_it() {
    let values = |name, op, text| {
        Condition::parse(field(name), op, text)
            .unwrap()
            .values()
            .to_vec()
    };
    assert_eq!(
        values("duration", Op::In, " 1, 2.5,,"),
        [Value::Number(1.0), Value::Number(2.5)]
    );
    assert_eq!(
        values("route", Op::Eq, " a,b "),
        [Value::Text(" a,b ".into())]
    );
    assert_eq!(values("kind", Op::Null, "ignored"), []);
    let at_one = values("created_at", Op::Ge, "2026-01-31T09:30:00+02:00");
    assert_eq!(at_one[0].to_string(), "2026-01-31T07:30:00Z");
}

#[test]
fn a_condition_that_does_not_fit_its_field_is_not_made() {
    for (name, op, text) in [
        ("duration", Op::Like, "1"),
        ("created_at", Op::Eq, "2026-01-31T09:30:00Z"),
        ("created_at", Op::Ge, "yesterday"),
        ("duration", Op::Gt, "long"),
        ("duration", Op::Gt, "NaN"),
        ("duration", Op::Gt, "inf"),
        ("type", Op::Eq, "mail"),
        ("type", Op::In, "file,mail"),
        ("route", Op::Eq, "  "),
        ("route", Op::In, " , "),
    ] {
        let made = Condition::parse(field(name), op, text);
        assert!(
            matches!(made, Err(Error::Invalid(_))),
            "{name} {op:?} {text:?}: {made:?}"
        );
    }
    let text = |text: &str| Value::Text(text.into());
    for (name, op, values) in [
        ("route", Op::Eq, vec![]),
        ("route", Op::Eq, vec![text("a"), text("b")]),
        ("route", Op::Eq, vec![Value::Number(1.0)]),
        ("route", Op::In, vec![text("a,b")]),
        ("kind", Op::Null, vec![text("a")]),
        ("duration", Op::Eq, vec![text("1")]),
    ] {
        let made = Condition::new(field(name), op, values.clone());
        assert!(
            matches!(made, Err(Error::Invalid(_))),
            "{name} {op:?} {values:?}: {made:?}"
        );
    }
    assert!(matches!(Filter::new(vec![]), Err(Error::Invalid(_))));
}

#[test]
fn a_parameter_that_is_no_filter_is_refused() {
    for name in [
        "q",
        "route",
        "route[]",
        "route[between]",
        "[eq]",
        "size[eq]",
        "route[eq",
        "route[eq]]",
    ] {
        let made = Condition::from_param(SEARCH_FIELDS, name, "a");
        assert!(matches!(made, Err(Error::Invalid(_))), "{name}: {made:?}");
    }
}

#[test]
fn a_time_goes_to_the_systems_own_and_back() {
    let time = SystemTime::UNIX_EPOCH + Duration::from_millis(1_500);
    let moment = Timestamp::try_from(time).unwrap();
    assert_eq!(moment.to_string(), "1970-01-01T00:00:01.5Z");
    assert_eq!(SystemTime::try_from(moment), Ok(time));
}
