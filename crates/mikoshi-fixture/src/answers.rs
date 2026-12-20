//! Mikoshi's answers, as the service at `ce3a365` writes them.

/// A context below the root.
pub const SHARE: &str = "01a28f0b-3d44-7819-b12b-6370056b3a0d";
/// Another.
pub const TOUR: &str = "01a28f0b-3ce0-7d80-9bdd-ba3867b559d0";
/// The root.
pub const ROOT: &str = "00000000-0000-0000-0000-000000000000";
/// An item.
pub const PDF: &str = "01a28f0b-3eec-75b9-aec5-0934197bad57";
/// A digest.
pub const DIGEST: &str = "a642f8ff846b15c795a8c0de284790a8bc7aecf59be0dc20c6785d4d52e41361";

/// A problem as Mikoshi writes one, with `extra` members such as `,"descendants":3`.
pub fn problem(status: u16, detail: &str, extra: &str) -> (u16, String) {
    let detail = serde_json::to_string(detail).unwrap();
    let body = format!(
        r#"{{"detail":{detail},"instance":"/api/x","request_id":"1","status":{status},"title":"T","type":"about:blank"{extra}}}"#
    );
    (status, body)
}

/// A context as the service sends it, in `parent`.
pub fn context(id: &str, parent: &str, name: &str) -> String {
    format!(
        r#"{{"id":"{id}","parent_id":"{parent}","name":"{name}","kind":"explicit","filter":null,"created_at":"2026-12-19T16:03:28.196709Z"}}"#
    )
}

/// The root, as the service sends it.
pub fn root() -> String {
    context(ROOT, "", "root").replace(r#""parent_id":"""#, r#""parent_id":null"#)
}

/// A PDF placed in [`SHARE`], as the service sends it.
pub fn item(id: &str, name: &str) -> String {
    format!(
        r#"{{"id":"{id}","type":"file","name":"{name}","media_type":"application/pdf","sha256":"{DIGEST}","size":745752,"route":"document","kind":"pdf","duration":null,"created_at":"2026-12-19T16:03:28.618877Z","contexts":["{SHARE}"],"ingest":"completed"}}"#
    )
}

/// A whole list on one page.
pub fn page(items: &[String]) -> String {
    let (items, size) = (items.join(","), items.len());
    format!(r#"{{"items":[{items}],"page":1,"size":20,"total":{size},"more":false}}"#)
}

/// A place a text occurs.
pub fn occurrence(item: &str, source: &str) -> String {
    format!(
        r#"{{"item_id":"{item}","source":"{source}","chunk":{{"source_text_sha256":"{DIGEST}","chunker":1,"index":0}},"span":{{"start":0,"end":8}}}}"#
    )
}

/// A text a search found.
pub fn hit(text: &str, occurrences: &[String]) -> String {
    let (text, occurrences) = (serde_json::to_string(text).unwrap(), occurrences.join(","));
    format!(
        r#"{{"text_sha256":"{DIGEST}","text":{text},"score":0.0163,"ranks":{{"lexical":null,"semantic":1}},"occurrences":[{occurrences}]}}"#
    )
}

/// A search's answer, with `semantic` as JSON.
pub fn answer(hits: &[String], semantic: &str) -> String {
    format!(r#"{{"hits":[{}],"semantic":{semantic}}}"#, hits.join(","))
}
