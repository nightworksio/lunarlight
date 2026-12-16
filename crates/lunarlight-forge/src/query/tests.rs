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
            {"message": "  "},
            {"message": null}
        ]}"#,
    )
    .unwrap();
    assert_eq!(answered.data(), Some(&json!({ "a": 1, "b": null })));
    let [forbidden, coded, blank, unsaid] = answered.errors() else {
        panic!("four errors are listed");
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
    assert_eq!(unsaid.message(), None);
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

/// The page of nodes `nodes` of the connection at `repository.issues`, a
/// next one after `after` where there is one.
fn issues(nodes: &str, after: Option<&str>) -> String {
    let info = after.map_or_else(
        || r#"{"hasNextPage": false, "endCursor": null}"#.to_owned(),
        |cursor| format!(r#"{{"hasNextPage": true, "endCursor": "{cursor}"}}"#),
    );
    format!(
        r#"{{"data": {{"repository": {{"issues": {{"nodes": {nodes}, "pageInfo": {info}, "totalCount": 3}}}}}}}}"#
    )
}

#[test]
fn a_connection_is_read_page_by_page_by_its_cursor() {
    let api = Api::github().limits(crate::Limits::new().page(2));
    let query = "query($first: Int!, $after: String) { repository { issues { nodes { n } } } }";
    let mut list = api
        .connection(query, &json!({ "a": 1 }), &["repository", "issues"])
        .unwrap();
    let first = list.start();
    let body: Value = serde_json::from_slice(&first.body).unwrap();
    assert_eq!(
        body["variables"],
        json!({ "a": 1, "first": 2, "after": null })
    );
    assert!(first.repeatable);
    let Step::Send(second) = list
        .answer(response(
            200,
            &[],
            issues(r#"[{"n": 1}, {"n": 2}]"#, Some("Mg")),
        ))
        .unwrap()
    else {
        panic!("a next page is asked for");
    };
    let body: Value = serde_json::from_slice(&second.body).unwrap();
    assert_eq!(body["variables"]["after"], json!("Mg"));
    let Step::Done(Some(listed)) = list
        .answer(response(200, &[], issues(r#"[{"n": 3}]"#, None)))
        .unwrap()
    else {
        panic!("the listing ends");
    };
    assert_eq!(
        listed.items(),
        [json!({ "n": 1 }), json!({ "n": 2 }), json!({ "n": 3 })]
    );
    assert_eq!((listed.whole(), listed.total()), (true, Some(3)));
}

#[test]
fn a_connection_not_there_is_none_first_and_missing_later() {
    let api = Api::github();
    let at = ["repository", "issues"];
    let mut gone = api.connection("q", &json!({}), &at).unwrap();
    gone.start();
    let none = gone.answer(response(200, &[], r#"{"data": {"repository": null}}"#));
    assert!(matches!(none, Ok(Step::Done(None))));
    let mut later = api.connection("q", &json!({}), &at).unwrap();
    later.start();
    later
        .answer(response(200, &[], issues("[]", Some("x"))))
        .unwrap();
    let missing = later
        .answer(response(200, &[], r#"{"data": {"repository": {}}}"#))
        .unwrap_err();
    assert_eq!(missing.reason(), Kind::Missing);
    let not_found = r#"{"data": {"repository": null}, "errors": [{"type": "NOT_FOUND", "path": ["repository"], "message": "gone"}]}"#;
    let mut hidden = api.connection("q", &json!({}), &at).unwrap();
    hidden.start();
    assert!(matches!(
        hidden.answer(response(200, &[], not_found)),
        Ok(Step::Done(None))
    ));
}

#[test]
fn what_is_no_connection_is_refused() {
    let api = Api::github();
    for (variables, at) in [
        (json!([]), &["a"][..]),
        (json!({}), &[][..]),
        (json!({}), &["a", ""][..]),
    ] {
        let refused = api.connection("q", &variables, at).unwrap_err();
        assert_eq!(refused.reason(), Kind::BadName);
    }
    for body in [
        r#"{"data": {"a": 1}}"#,
        r#"{"data": {"a": {"nodes": []}}}"#,
        r#"{"data": {"a": {"nodes": [], "pageInfo": {"hasNextPage": true, "endCursor": null}}}}"#,
        r#"{"data": {"a": {"nodes": [], "nodes": []}}}"#,
    ] {
        let mut list = api.connection("q", &json!({}), &["a"]).unwrap();
        list.start();
        let refused = list.answer(response(200, &[], body)).unwrap_err();
        assert_eq!(refused.reason(), Kind::Malformed, "{body}");
    }
    let mut declined = api.connection("q", &json!({}), &["a"]).unwrap();
    declined.start();
    let refused = declined
        .answer(response(
            200,
            &[],
            r#"{"data": null, "errors": [{"message": "no"}]}"#,
        ))
        .unwrap_err();
    assert_eq!(refused.reason(), Kind::Declined);
}
