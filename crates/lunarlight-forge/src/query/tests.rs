use lunarlight_testkit::exchange::response;
use serde_json::json;

use super::*;

/// What GitHub's API answers the query `body`, with `headers`.
fn asked(headers: &[(&str, &str)], body: &str) -> Result<Answered, Error> {
    let mut query = Api::github().graphql("{ viewer { login } }", &json!({}));
    query.start();
    match query.answer(response(200, headers, body))? {
        Step::Done(answered) => Ok(answered),
        Step::Send(_) => panic!("a query is answered in one answer"),
    }
}

#[test]
fn a_query_is_a_repeatable_post_and_a_mutation_is_not() {
    let api = Api::github();
    let mut query = api.graphql("query($n: Int) { a }", &json!({ "n": 1 }));
    let request = query.start();
    assert_eq!(
        request.url.expose().as_str(),
        "https://api.github.com/graphql"
    );
    assert!(request.repeatable);
    let body: Value = serde_json::from_slice(&request.body).unwrap();
    assert_eq!(
        body,
        json!({ "query": "query($n: Int) { a }", "variables": { "n": 1 } })
    );
    let mut mutation = api.graphql_mutation("mutation { a }", &json!({}));
    assert!(!mutation.start().repeatable);
}

#[test]
fn data_is_kept_beside_the_errors_it_came_with() {
    let answered = asked(
        &[],
        r#"{"data": {"a": 1, "b": null}, "errors": [
            {"message": "no b", "type": "FORBIDDEN", "path": ["b", 0, "c"]},
            {"message": {"x": 1}, "extensions": {"code": "E"}},
            {"message": "  "}
        ]}"#,
    )
    .unwrap();
    assert_eq!(answered.data(), Some(&json!({ "a": 1, "b": null })));
    let [forbidden, coded, blank] = answered.errors() else {
        panic!("three errors are listed");
    };
    assert_eq!(forbidden.message().map(Quoted::as_str), Some("no b"));
    assert_eq!(forbidden.kind(), Some("FORBIDDEN"));
    assert_eq!(
        forbidden.path(),
        [
            PathPart::Field("b".to_owned()),
            PathPart::Index(0),
            PathPart::Field("c".to_owned())
        ]
    );
    assert_eq!(coded.message().map(Quoted::as_str), Some(r#"{"x":1}"#));
    assert_eq!((coded.kind(), coded.path()), (Some("E"), &[][..]));
    assert_eq!((blank.message(), blank.kind()), (None, None));
    assert_eq!(
        asked(&[], r#"{"data": {"a": 1}}"#).unwrap().into_data(),
        Some(json!({ "a": 1 }))
    );
}

#[test]
fn an_answer_with_no_data_is_refused_by_its_errors() {
    let declined = asked(
        &[],
        r#"{"data": null, "errors": [{"message": "a"}, {"message": "b"}]}"#,
    )
    .unwrap_err();
    assert_eq!(declined.reason(), Kind::Declined);
    assert_eq!(declined.said().map(Quoted::as_str), Some("a; b"));
    let waiting = asked(
        &[("Retry-After", "30")],
        r#"{"errors": [{"message": "slow down"}]}"#,
    )
    .unwrap_err();
    assert_eq!(waiting.reason(), Kind::RateLimited);
    let typed = asked(
        &[],
        r#"{"data": {"a": 1}, "errors": [{"type": "RATE_LIMITED", "message": "out"}]}"#,
    )
    .unwrap_err();
    assert_eq!(typed.reason(), Kind::RateLimited);
    assert_eq!(typed.said().map(Quoted::as_str), Some("out"));
}

#[test]
fn what_is_no_graphql_answer_is_malformed() {
    for body in [
        "{}",
        r#"{"data": null}"#,
        r#"{"data": {"a": 1, "a": 2}}"#,
        r#"{"data": {}, "errors": [1]}"#,
        r#"{"data": {}, "errors": [{"path": "a"}]}"#,
        r#"{"data": {}, "errors": [{"path": [-1]}]}"#,
        r#"{"data": {}, "errors": [{"path": [true]}]}"#,
        r#"{"data": {}, "errors": [{"path": [9007199254740992]}]}"#,
        "[]",
        "\u{fffd}",
    ] {
        assert_eq!(
            asked(&[], body).unwrap_err().reason(),
            Kind::Malformed,
            "{body}"
        );
    }
    let mut cut = Api::github().graphql("{ a }", &json!({}));
    cut.start();
    let too_long = cut.answer(response(200, &[], "{}").within(1)).unwrap_err();
    assert_eq!(too_long.reason(), Kind::TooLong);
    let bytes = lunarlight_http::Response::new(200, lunarlight_http::Headers::new(), vec![0xff]);
    assert_eq!(cut.answer(bytes).unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn a_graphql_api_elsewhere_is_held_to_the_api_s_origin() {
    let api = Api::at(Forge::GitHub, "https://ghes.example/api/v3")
        .unwrap()
        .graphql_at("https://ghes.example/graphql-proxy?x=1")
        .unwrap();
    let mut query = api.graphql("{ a }", &json!({}));
    assert_eq!(
        query.start().url.expose().as_str(),
        "https://ghes.example/graphql-proxy?x=1"
    );
    let elsewhere = Api::github()
        .graphql_at("https://evil.example/graphql")
        .unwrap_err();
    assert_eq!(
        (elsewhere.reason(), elsewhere.origin()),
        (Kind::BadUrl, Some("https://evil.example"))
    );
    let plain = Api::github()
        .graphql_at("http://api.github.com/graphql")
        .unwrap_err();
    assert_eq!(plain.reason(), Kind::BadUrl);
    assert_eq!(
        Api::github().graphql_at("not a url").unwrap_err().reason(),
        Kind::BadUrl
    );
}

#[test]
fn the_rate_limit_is_read_where_the_query_asked_it() {
    let answered = asked(
        &[],
        r#"{"data": {"rateLimit": {"limit": 5000, "remaining": 4990, "used": 10,
            "resetAt": "2026-12-15T10:00:00Z", "cost": 1, "nodeCount": 100}}}"#,
    )
    .unwrap();
    let limit = answered.rate_limit().unwrap();
    assert_eq!((limit.limit(), limit.remaining()), (5000, 4990));
    assert_eq!((limit.used(), limit.cost()), (Some(10), Some(1)));
    assert_eq!(limit.reset(), "2026-12-15T10:00:00Z".parse().unwrap());
    let bare = asked(
        &[],
        r#"{"data": {"rateLimit": {"limit": 1, "remaining": 0, "resetAt": "2026-12-15T10:00:00Z"}}}"#,
    )
    .unwrap()
    .rate_limit()
    .unwrap();
    assert_eq!((bare.used(), bare.cost()), (None, None));
    assert_eq!(
        asked(&[], r#"{"data": {"rateLimit": null}}"#)
            .unwrap()
            .rate_limit(),
        None
    );
    assert_eq!(asked(&[], r#"{"data": [1]}"#).unwrap().rate_limit(), None);
    for limit in [
        "1",
        r#"{"limit": 1, "remaining": 0}"#,
        r#"{"limit": -1, "remaining": 0, "resetAt": "2026-12-15T10:00:00Z"}"#,
        r#"{"limit": 1, "remaining": 0, "resetAt": "soon"}"#,
    ] {
        let body = format!(r#"{{"data": {{"rateLimit": {limit}}}}}"#);
        assert_eq!(
            asked(&[], &body).unwrap_err().reason(),
            Kind::Malformed,
            "{limit}"
        );
    }
}

#[test]
fn a_first_is_held_to_what_github_answers() {
    assert_eq!(
        [0, 1, 50, 100, 101, usize::MAX].map(graphql_first),
        [1, 1, 50, 100, 100, 100]
    );
}
