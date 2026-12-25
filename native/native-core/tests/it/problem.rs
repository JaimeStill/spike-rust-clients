//! The problem document's public behavior.

use native_core::problem::Problem;

#[test]
fn shows_its_title_and_then_its_detail() {
    let problem: Problem = serde_json::from_str(
        r#"{"type":"about:blank","status":409,"title":"Conflict","detail":"the name is taken"}"#,
    )
    .unwrap();
    assert_eq!(problem.status, 409);
    assert_eq!(problem.to_string(), "Conflict: the name is taken");
    assert!(!problem.is_bare());
}

#[test]
fn shows_its_title_without_a_detail() {
    for detail in ["", r#","detail":"""#, r#","detail":null"#] {
        let json = format!(r#"{{"status":404,"title":"Not Found"{detail}}}"#);
        let problem: Problem = serde_json::from_str(&json).unwrap();
        assert_eq!(problem.to_string(), "Not Found", "{detail}");
    }
}

/// What stands before a service answers without a problem document, and then nothing but the status is known.
#[test]
fn is_bare_without_a_document() {
    let page = Problem::from_answer(502, "Bad Gateway", "text/html", b"<html>");
    assert!(page.is_bare());
    let own = br#"{"title":"Bad Gateway","instance":"/api/items"}"#;
    let own = Problem::from_answer(502, "Bad Gateway", "application/problem+json", own);
    assert!(!own.is_bare());
}

#[test]
fn refuses_a_document_without_a_status() {
    assert!(serde_json::from_str::<Problem>(r#"{"title":"Not Found"}"#).is_err());
}
