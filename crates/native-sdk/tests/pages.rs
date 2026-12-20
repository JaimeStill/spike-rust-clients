//! Lists read by cursor.

#[cfg(test)]
mod support;

use native_sdk::error::Error;
use support::{Service, json, problem, runtime};

#[test]
fn reads_each_page_after_the_cursor_before_it() {
    let service = Service::new(&[
        |stream| {
            json(
                stream,
                r#"{"items":[1,2],"page":1,"size":2,"total":3,"more":true,"next":"a b"}"#,
            )
        },
        |stream| json(stream, r#"{"items":[3],"size":2,"more":false}"#),
    ]);
    let mut pages = service
        .client()
        .pages::<u32>(&["contexts"], &[("size", "2")]);
    runtime().block_on(async {
        let first = pages.next().await.unwrap().unwrap();
        assert_eq!(
            (first.items, first.more, first.total),
            (vec![1, 2], true, Some(3))
        );
        let second = pages.next().await.unwrap().unwrap();
        assert_eq!(
            (second.items, second.more, second.page),
            (vec![3], false, None)
        );
        assert_eq!(pages.next().await, Ok(None));
    });
    assert_eq!(service.received().line, "GET /api/contexts?size=2 HTTP/1.1");
    assert_eq!(
        service.received().line,
        "GET /api/contexts?size=2&cursor=a%20b HTTP/1.1"
    );
    assert!(service.is_quiet());
}

#[test]
fn a_page_that_failed_is_the_next_one_read() {
    let service = Service::new(&[
        |stream| json(stream, r#"{"items":[1],"size":1,"more":true,"next":"c"}"#),
        |stream| problem(stream, "503 Service Unavailable", "{}"),
        |stream| json(stream, r#"{"items":[2],"size":1,"more":false}"#),
    ]);
    let mut pages = service.client().pages::<u32>(&["x"], &[]);
    runtime().block_on(async {
        assert_eq!(pages.next().await.unwrap().unwrap().items, [1]);
        assert!(matches!(pages.next().await, Err(Error::Refused(_))));
        assert_eq!(pages.next().await.unwrap().unwrap().items, [2]);
    });
    service.received();
    assert_eq!(service.received().line, service.received().line);
}

#[test]
fn a_list_that_cannot_go_on_is_an_error_and_not_its_end() {
    let service = Service::new(&[
        |stream| json(stream, r#"{"items":[1],"size":1,"more":true,"next":"c"}"#),
        |stream| json(stream, r#"{"items":[1],"size":1,"more":true,"next":"c"}"#),
        |stream| json(stream, r#"{"items":[1],"size":1,"more":true}"#),
    ]);
    let mut pages = service.client().pages::<u32>(&["x"], &[]);
    runtime().block_on(async {
        assert!(pages.next().await.is_ok());
        for reason in ["its own cursor", "no cursor"] {
            match pages.next().await {
                Err(Error::Decode { detail, .. }) => assert!(detail.contains(reason), "{detail}"),
                other => panic!("{other:?}"),
            }
        }
    });
}
