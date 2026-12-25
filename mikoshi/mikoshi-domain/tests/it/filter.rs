//! Conditions: what each field takes, as typed values, as text, and as parameters.

use crate::support::field;
use mikoshi_domain::contexts::FILTER_FIELDS;
use mikoshi_domain::error::Error;
use mikoshi_domain::filter::{Arity, Condition, FieldKind, Filter, Op, Value};
use mikoshi_domain::search::SEARCH_FIELDS;
use std::collections::HashSet;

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
fn a_number_that_is_none_is_refused_in_the_words_it_was_typed_in() {
    for typed in ["1e999", "-1e999", "long"] {
        let error = Condition::parse(field("duration"), Op::Gt, typed).unwrap_err();
        let said = format!("Duration takes a number, not {typed:?}");
        assert!(error.to_string().contains(&said), "{error}");
    }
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
fn equal_conditions_are_one_in_a_set_and_others_are_not() {
    let fields = || FILTER_FIELDS.iter().chain(SEARCH_FIELDS);
    let number = fields().find(|it| it.kind == FieldKind::Number).unwrap();
    let least = |of: f64, op| Condition::new(number, op, vec![Value::Number(of)]).unwrap();
    assert_eq!(least(0.0, Op::Ge), least(-0.0, Op::Ge));
    let all = [
        least(0.0, Op::Ge),
        least(-0.0, Op::Ge),
        least(1.0, Op::Ge),
        least(1.0, Op::Le),
        least(1.0, Op::Ge),
    ];
    assert_eq!(HashSet::from(all).len(), 3);
}
