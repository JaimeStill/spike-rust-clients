//! The problem document's public behavior.

use native_core::problem::Problem;

#[test]
fn shows_its_detail() {
    let problem: Problem = serde_json::from_str(
        r#"{"type":"about:blank","status":409,"title":"Conflict","detail":"the name is taken"}"#,
    )
    .unwrap();
    assert_eq!(problem.status, 409);
    assert_eq!(problem.to_string(), "the name is taken");
}

#[test]
fn shows_its_title_without_a_detail() {
    let problem: Problem = serde_json::from_str(r#"{"status":404,"title":"Not Found"}"#).unwrap();
    assert_eq!(problem.to_string(), "Not Found");
}

#[test]
fn refuses_a_document_without_a_status() {
    assert!(serde_json::from_str::<Problem>(r#"{"title":"Not Found"}"#).is_err());
}
