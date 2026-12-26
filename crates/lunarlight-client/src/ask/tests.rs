use std::collections::BTreeMap;

use super::*;
use crate::Kind;

/// The request `ask` makes to an address of a test's.
fn request<R>(ask: Ask<R>) -> Request {
    ask.request(SecretText::plain("https://notes.example/")).0
}

#[test]
fn each_method_asks_its_path_and_reads_json_or_a_problem() {
    let asked = [
        (Ask::get("/a"), Method::Get),
        (Ask::post("/a"), Method::Post),
        (Ask::put("/a"), Method::Put),
        (Ask::patch("/a"), Method::Patch),
        (Ask::delete("/a"), Method::Delete),
        (Ask::new(Method::Head, "/a"), Method::Head),
    ];
    for (ask, method) in asked {
        assert_eq!(ask.target(), "/a");
        let accept = SecretText::plain("application/json, application/problem+json");
        let expected = Request::new(method, SecretText::plain("https://notes.example/"));
        assert_eq!(request(ask), expected.header("Accept", accept));
    }
}

#[test]
fn a_query_is_encoded_and_comes_after_the_one_there_is() {
    let ask = Ask::get("/a").query("q", "a b&c=d").query("é", "");
    assert_eq!(ask.target(), "/a?q=a%20b%26c%3Dd&%C3%A9=");
    assert_eq!(Ask::get("/a?b").query("c", "d").target(), "/a?b&c=d");
}

#[test]
fn a_body_is_json_and_says_so() {
    let ask = Ask::post("/a").json(&["a"]).unwrap();
    let sent = request(ask);
    assert_eq!(sent.body, br#"["a"]"#);
    let media = sent.headers.get("content-type").unwrap();
    assert_eq!(*media, SecretText::plain("application/json"));
    // JSON names a member by a text, and a list is none.
    let keyed = BTreeMap::from([(vec![1], 2)]);
    let error = Ask::post("/a").json(&keyed).unwrap_err();
    assert_eq!(error.reason(), Kind::Unsendable);
}

#[test]
fn a_question_that_is_printed_says_how_long_its_body_is_and_no_more() {
    let ask = Ask::post("/sign-in").json("s3cret").unwrap();
    let shown = format!("{:?}", ask.reads::<u8>());
    assert!(shown.starts_with("Ask { method: Post, target: \"/sign-in\", headers: {"));
    assert!(
        shown.ends_with("body: 8 bytes, reading: Json, .. }"),
        "{shown}"
    );
    assert!(
        !shown.contains("s3cret") && !shown.contains("115"),
        "{shown}"
    );
}

#[test]
fn what_a_question_says_of_itself_is_kept_as_it_says_how_it_is_read() {
    let key = IdempotencyKey::new("k-1").unwrap();
    let ask = Ask::post("/a")
        .header("X-Tab", SecretText::plain("1"))
        .header("x-tab", SecretText::plain("2"))
        .idempotent(&key)
        .at_most(9)
        .json(&7)
        .unwrap()
        .reads::<u8>()
        .or::<u8>(409);
    let sent = request(ask);
    assert_eq!((sent.reads(), sent.repeats()), (9, true));
    assert_eq!(sent.body, b"7");
    let all = |name: &str| sent.headers.all(name).cloned().collect::<Vec<_>>();
    assert_eq!(all("x-tab"), [SecretText::plain("2")]);
    assert_eq!(all("idempotency-key"), [SecretText::plain("k-1")]);
    assert!(!request(Ask::post("/a")).repeats());
}
